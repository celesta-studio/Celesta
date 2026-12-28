use crate::draw::{LAYER_INSTANCE_ATTRIBUTES, LAYER_INSTANCE_SIZE};

/// What the instances of a draw hold, which picks the fragment entry point
/// of `layer.wgsl` that shades them, so each draw runs the least its
/// instances need: on an Apple M4, a fragment of the entry point that
/// shaded every kind and could discard cost about twice a rect's own
/// shading (docs/performance/instances-overdraw.md). Every entry point
/// computes its kind from the same expressions; see `layer.wgsl` for how
/// far their pixels can still differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum DrawContent {
    /// Textures drawn flat: images, text, video, image particles, canvases.
    Texture,
    /// Rects with any paint, stroke, and clip.
    Rect,
    /// Rects without a stroke or a clip.
    PlainRect,
    /// `PlainRect` for instances past the ones `instance_values` binds:
    /// their values reach the fragments as varyings on every adapter. No
    /// layer is this kind; see `within_instance_values`.
    PlainRectVaryings,
    /// Paths shaded from their edges.
    Path,
    /// A projective canvas (a plane's): the only content whose quad holds
    /// fragments it discards.
    Plane,
}

impl DrawContent {
    pub(crate) const ALL: [Self; 6] = [
        Self::Texture,
        Self::Rect,
        Self::PlainRect,
        Self::PlainRectVaryings,
        Self::Path,
        Self::Plane,
    ];

    /// The kind that shades the instances of `self` and `other` in one
    /// draw, when one does: equal kinds, or a rect of either kind (`Rect`
    /// shades a plain one too).
    pub(crate) fn joined(self, other: Self) -> Option<Self> {
        match (self, other) {
            _ if self == other => Some(self),
            (Self::Rect, Self::PlainRect) | (Self::PlainRect, Self::Rect) => Some(Self::Rect),
            _ => None,
        }
    }

    /// The kind that shades a draw of `self` whose instances end at
    /// `instances_end`, where `fs_plain_rect` reads the first `values`
    /// bytes of the instance buffer (`instance_values_size`): plain rects
    /// past them take the entry point that reads varyings, which draws the
    /// same pixels, so a frame can hold as many instances as the buffer
    /// does and not only as many as a storage binding.
    pub(crate) fn within_instance_values(self, instances_end: u32, values: u64) -> Self {
        if self == Self::PlainRect && u64::from(instances_end) * LAYER_INSTANCE_SIZE > values {
            Self::PlainRectVaryings
        } else {
            self
        }
    }
}

/// How a pipeline writes its fragments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PipelineKind {
    /// Source-over onto the target.
    Layer(DrawContent),
    /// The cores of a run of plain rects (`vs_plain_rect_core`), source-over
    /// onto the target with depth writes: the first of the two draws that
    /// skip what opaque rects hide (see `occlusion.rs`).
    PlainRectCores,
    /// The quads of that run, source-over where the depth test passes.
    PlainRectOccluded,
    /// Replaces the target: copies a finished canvas onto it.
    Blit,
    /// Blends a layer drawn flat with a backdrop copy of the target
    /// (`fs_blend`), replacing it.
    Blend,
    /// `Blend` for a projective canvas (`fs_blend_plane`).
    BlendPlane,
}

impl PipelineKind {
    /// The pipeline that blends a draw of `content` through a blend mode.
    pub(crate) fn blend(content: DrawContent) -> Self {
        match content {
            DrawContent::Plane => Self::BlendPlane,
            _ => Self::Blend,
        }
    }

    /// Whether the pipeline reads the backdrop (its layout has group 1).
    pub(crate) const fn reads_backdrop(self) -> bool {
        matches!(self, Self::Blend | Self::BlendPlane)
    }
}

/// `blend.wgsl` and `layer.wgsl` as the adapter of `info` compiles them.
pub(crate) fn layer_shader_source(info: &wgpu::AdapterInfo) -> String {
    let apple = reads_instance_values(info);
    let layer = include_str!("layer.wgsl");
    let layer = if apple {
        with_interpolated_instance_values(layer)
    } else {
        layer.to_owned()
    };
    format!(
        "const INSTANCE_VALUES_FROM_BUFFER: bool = {apple};\n{}{layer}",
        include_str!("blend.wgsl"),
    )
}

/// Whether the adapter is an Apple GPU (any Metal adapter Apple names as
/// its own), where a fragment pays for every per-instance value it reads:
/// most for a `flat` varying, about a third less for an interpolated one,
/// less again for values read from a buffer (see
/// docs/performance/flat-varyings.md). There, `layer.wgsl`'s per-instance
/// floats are interpolated rather than `flat`, and `fs_plain_rect` reads the
/// values the vertex shader only passes on from the instance buffer.
/// Neither is known to gain on other GPUs, which keep `flat` varyings.
///
/// The shader compares and truncates these values, so the interpolation has
/// to return a value that is equal at every vertex bit for bit. Nothing in
/// the arithmetic promises that: it is what perspective-correct
/// interpolation was observed to do, on an M4 over every bench workload
/// and on an M5, and what the GPU tests check on the adapter they run on.
pub(crate) fn reads_instance_values(info: &wgpu::AdapterInfo) -> bool {
    info.backend == wgpu::Backend::Metal && info.name.starts_with("Apple")
}

/// `source` with every `@interpolate(flat)` float varying left to the
/// default, perspective-correct interpolation. Integers stay `flat`, as
/// WGSL requires. Not `@interpolate(linear)`: on an M4 that does not
/// return a constant value exactly.
fn with_interpolated_instance_values(source: &str) -> String {
    const FLAT: &str = "@interpolate(flat) ";
    source
        .lines()
        .map(|line| {
            if line.contains(FLAT) && line.contains("f32") {
                line.replace(FLAT, "")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The depth buffer of the passes that skip what opaque rects hide.
pub(crate) const OCCLUSION_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// A later instance is nearer (`instance_depth` in `layer.wgsl`): a
/// fragment passes over the cores of earlier instances only. The cores
/// write their depth; the quads only test against it.
fn occlusion_depth(write: bool) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: OCCLUSION_DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(wgpu::CompareFunction::Greater),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

pub(crate) fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    kind: PipelineKind,
) -> wgpu::RenderPipeline {
    let (entry_point, blend) = match kind {
        PipelineKind::Layer(content) => (
            match content {
                DrawContent::Texture => "fs_texture",
                DrawContent::Rect => "fs_rect",
                DrawContent::PlainRect => "fs_plain_rect",
                DrawContent::PlainRectVaryings => "fs_plain_rect_varyings",
                DrawContent::Path => "fs_path",
                DrawContent::Plane => "fs_plane",
            },
            Some(wgpu::BlendState::ALPHA_BLENDING),
        ),
        // The entry point and blend of `Layer(PlainRect)`, so a fragment
        // they shade is the one that pipeline would write.
        PipelineKind::PlainRectCores | PipelineKind::PlainRectOccluded => {
            ("fs_plain_rect", Some(wgpu::BlendState::ALPHA_BLENDING))
        }
        // The root canvas, drawn flat.
        PipelineKind::Blit => ("fs_texture", None),
        PipelineKind::Blend => ("fs_blend", None),
        PipelineKind::BlendPlane => ("fs_blend_plane", None),
    };
    let instances = [Some(wgpu::VertexBufferLayout {
        array_stride: LAYER_INSTANCE_SIZE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &LAYER_INSTANCE_ATTRIBUTES,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Celesta layer pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(match kind {
                PipelineKind::PlainRectCores => "vs_plain_rect_core",
                PipelineKind::PlainRectOccluded => "vs_plain_rect_occluded",
                _ => "vs_main",
            }),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            // The cores read their instances from `instance_values`.
            buffers: match kind {
                PipelineKind::PlainRectCores => &[],
                _ => &instances,
            },
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: match kind {
            PipelineKind::PlainRectCores => Some(occlusion_depth(true)),
            PipelineKind::PlainRectOccluded => Some(occlusion_depth(false)),
            _ => None,
        },
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry_point),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// A pipeline that draws the triangle of `fullscreen.wgsl`, which `shader`
/// starts with, over the whole of `targets` through `entry_point`.
pub(crate) fn create_fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    entry_point: &str,
    targets: &[Option<wgpu::ColorTargetState>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vertex"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry_point),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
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

    fn flat_varyings(source: &str) -> Vec<&str> {
        source
            .lines()
            .filter(|line| line.contains("@interpolate(flat)"))
            .map(str::trim)
            .collect()
    }

    #[test]
    fn apple_gpus_interpolate_the_float_instance_values() {
        let source = layer_shader_source(&info(wgpu::Backend::Metal, "Apple M4"));
        assert_eq!(
            flat_varyings(&source),
            [
                "@location(9) @interpolate(flat) path_tile: u32,",
                "@location(13) @interpolate(flat) instance: u32,",
            ],
        );
        assert!(source.starts_with("const INSTANCE_VALUES_FROM_BUFFER: bool = true;"));
        // Still a module naga accepts: an integer varying must be flat.
        let module = naga::front::wgsl::parse_str(&source).expect("layer.wgsl parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("layer.wgsl validates");
    }

    #[test]
    fn other_gpus_keep_the_instance_values_flat() {
        for info in [
            info(wgpu::Backend::Metal, "AMD Radeon Pro 5500M"),
            info(wgpu::Backend::Vulkan, "Apple M4"),
            info(wgpu::Backend::Vulkan, "llvmpipe"),
        ] {
            let source = layer_shader_source(&info);
            assert_eq!(flat_varyings(&source).len(), 12, "{}", info.name);
            assert!(source.starts_with("const INSTANCE_VALUES_FROM_BUFFER: bool = false;"));
        }
    }

    #[test]
    fn plain_rects_past_the_bound_instance_values_read_varyings() {
        let values = 10 * LAYER_INSTANCE_SIZE;
        let plain = DrawContent::PlainRect;
        assert_eq!(plain.within_instance_values(10, values), plain);
        assert_eq!(
            plain.within_instance_values(11, values),
            DrawContent::PlainRectVaryings
        );
        for content in DrawContent::ALL {
            if content != plain {
                assert_eq!(content.within_instance_values(11, values), content);
            }
        }
    }

    /// `fs_plain_rect` reads these by their place in the instance.
    #[test]
    fn the_instance_values_fs_plain_rect_reads_are_where_it_reads_them() {
        let layer = include_str!("layer.wgsl");
        for (location, field) in [(2, "anchor_opacity_kind"), (4, "rect"), (5, "fill")] {
            let attribute = format!("@location({location}) {field}: vec4<f32>,");
            assert!(layer.contains(&attribute), "{attribute}");
            let read = format!("instance_values[first + {location}u]");
            assert!(layer.contains(&read), "{read}");
        }
        assert!(layer.contains("let first = input.instance * 9u;"));
        assert_eq!(LAYER_INSTANCE_ATTRIBUTES.len(), 9);
    }
}
