//! Skipping what opaque rects hide: a long run of plain rects that covers
//! its canvas several times over (`Instances` particles) is drawn in a pass
//! of its own with a depth buffer. Its cores go first, last instance first,
//! writing depth; its quads follow in painter's order and are shaded only
//! where no later core covers them. The pixels are the ones drawing every
//! quad in order leaves (see `vs_plain_rect_core` in `layer.wgsl`), but a
//! GPU shades each pixel about once instead of once per rect over it.
//! Measurements: docs/performance/opaque-occlusion.md.

use crate::pipeline::{OCCLUSION_DEPTH_FORMAT, PipelineKind};
use std::collections::HashMap;

/// The fewest instances of a run drawn this way: below it the second pass
/// costs more than the fragments it saves.
pub(crate) const OCCLUDED_RUN: u32 = 1024;

/// How many times over the cores of a run's opaque instances must cover
/// their canvas for the run to be drawn this way, by the estimate of
/// `Particle::core_area`, which counts a circle's core about 1.4 times.
pub(crate) const OCCLUDED_COVER: f64 = 4.0;

/// The frame's instances a run drawn this way must end within:
/// `instance_depth` in `layer.wgsl` is `(index + 1) / 2^24`, and below a
/// quarter two instances' depths are four steps of a 32-bit float apart.
/// The run must also lie within the instances `instance_values` binds,
/// which the cores read (`prepare_draws` checks that).
pub(crate) const OCCLUDED_INSTANCE_LIMIT: u32 = 1 << 22;

/// Whether the adapter of `info` draws occluded runs: every one but Apple
/// GPUs, where the two passes were not measured.
pub(crate) fn draws_occluded_runs(info: &wgpu::AdapterInfo) -> bool {
    !(info.backend == wgpu::Backend::Metal && info.name.starts_with("Apple"))
}

/// Vertices `vs_plain_rect_core` draws per instance.
const CORE_VERTICES: u32 = 18;

/// Whether a run of `count` plain rects ending at instance `end`, whose
/// opaque instances' cores cover `covered` pixels of a canvas of
/// `canvas_area` pixels, is drawn through the depth buffer.
pub(crate) fn occludes(count: u32, end: u32, covered: f64, canvas_area: f64) -> bool {
    count >= OCCLUDED_RUN
        && end <= OCCLUDED_INSTANCE_LIMIT
        && covered >= OCCLUDED_COVER * canvas_area
}

/// The depth buffers of the frame's occluded runs, one per canvas size,
/// kept while frames keep using them.
#[derive(Default)]
pub(crate) struct DepthTargets {
    views: HashMap<(u32, u32), DepthTarget>,
}

struct DepthTarget {
    view: wgpu::TextureView,
    /// Frames encoded since one last used it.
    idle: u32,
}

/// Frames a depth buffer outlives its last use, so a run that qualifies
/// in one frame and not the next does not allocate one each time.
const DEPTH_IDLE_FRAMES: u32 = 2;

impl DepthTargets {
    /// A depth buffer for a color target of `width` by `height` pixels.
    pub(crate) fn view(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> wgpu::TextureView {
        let target = self.views.entry((width, height)).or_insert_with(|| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Celesta occlusion depth"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: OCCLUSION_DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            DepthTarget {
                view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
                idle: 0,
            }
        });
        target.idle = 0;
        target.view.clone()
    }

    /// Drops the buffers no frame used for `DEPTH_IDLE_FRAMES` frames.
    pub(crate) fn end_frame(&mut self) {
        self.views
            .retain(|_, target| target.idle < DEPTH_IDLE_FRAMES);
        for target in self.views.values_mut() {
            target.idle += 1;
        }
    }
}

/// The two pipelines of an occluded run, for one target format.
#[derive(Clone, Copy)]
pub(crate) struct OccludedPipelines<'a> {
    pub(crate) cores: &'a wgpu::RenderPipeline,
    pub(crate) quads: &'a wgpu::RenderPipeline,
}

impl OccludedPipelines<'_> {
    pub(crate) const KINDS: [PipelineKind; 2] = [
        PipelineKind::PlainRectCores,
        PipelineKind::PlainRectOccluded,
    ];
}

/// What an occluded run draws with, besides its pipelines.
pub(crate) struct OccludedDraw<'a> {
    pub(crate) target: &'a wgpu::TextureView,
    pub(crate) load: wgpu::LoadOp<wgpu::Color>,
    pub(crate) depth: &'a wgpu::TextureView,
    /// `[x, y, width, height]` when the scene is fitted into its target.
    pub(crate) viewport: Option<[f32; 4]>,
    /// The frame's instances, as a vertex buffer and (in `clips`) as
    /// `instance_values`.
    pub(crate) instances: &'a wgpu::Buffer,
    pub(crate) clips: &'a wgpu::BindGroup,
    pub(crate) texture: &'a wgpu::BindGroup,
    pub(crate) range: std::ops::Range<u32>,
}

#[cfg(test)]
thread_local! {
    /// Leaves an occluded run's quads out of the frames this thread
    /// encodes, so a test sees what the cores alone draw.
    pub(crate) static CORES_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Draws the run `draw.range` of plain rects onto `draw.target` in a pass
/// of its own: the cores, then the quads no later core hides.
pub(crate) fn draw_occluded(
    encoder: &mut wgpu::CommandEncoder,
    pipelines: OccludedPipelines<'_>,
    draw: &OccludedDraw<'_>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Celesta occluded rects pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: draw.target,
            resolve_target: None,
            ops: wgpu::Operations {
                load: draw.load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: draw.depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some([x, y, width, height]) = draw.viewport {
        pass.set_viewport(x, y, width, height, 0.0, 1.0);
    }
    pass.set_bind_group(0, draw.texture, &[]);
    pass.set_bind_group(2, draw.clips, &[]);
    let last = draw.range.end - 1;
    let count = draw.range.end - draw.range.start;
    pass.set_pipeline(pipelines.cores);
    pass.draw(0..count * CORE_VERTICES, last..last + 1);
    #[cfg(test)]
    if CORES_ONLY.get() {
        return;
    }
    pass.set_pipeline(pipelines.quads);
    pass.set_vertex_buffer(0, draw.instances.slice(..));
    pass.draw(0..6, draw.range.clone());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(backend: wgpu::Backend, name: &str) -> wgpu::AdapterInfo {
        wgpu::AdapterInfo {
            name: name.to_owned(),
            ..wgpu::AdapterInfo::new(wgpu::DeviceType::IntegratedGpu, backend)
        }
    }

    #[test]
    fn every_adapter_but_an_apple_gpu_draws_occluded_runs() {
        assert!(!draws_occluded_runs(&info(
            wgpu::Backend::Metal,
            "Apple M4"
        )));
        assert!(!draws_occluded_runs(&info(
            wgpu::Backend::Metal,
            "Apple Paravirtual device"
        )));
        assert!(draws_occluded_runs(&info(
            wgpu::Backend::Vulkan,
            "llvmpipe"
        )));
        assert!(draws_occluded_runs(&info(
            wgpu::Backend::Dx12,
            "NVIDIA GeForce RTX 4070"
        )));
        assert!(draws_occluded_runs(&info(
            wgpu::Backend::Metal,
            "AMD Radeon Pro 5500M"
        )));
    }

    #[test]
    fn a_run_is_occluded_from_its_thresholds_on() {
        let area = 100.0;
        assert!(occludes(OCCLUDED_RUN, OCCLUDED_RUN, 400.0, area));
        assert!(!occludes(OCCLUDED_RUN - 1, OCCLUDED_RUN, 400.0, area));
        assert!(!occludes(OCCLUDED_RUN, OCCLUDED_RUN, 399.9, area));
        assert!(occludes(OCCLUDED_RUN, OCCLUDED_INSTANCE_LIMIT, 400.0, area));
        assert!(!occludes(
            OCCLUDED_RUN,
            OCCLUDED_INSTANCE_LIMIT + 1,
            400.0,
            area
        ));
    }
}
