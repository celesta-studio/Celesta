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
    /// Paths shaded from their edges.
    Path,
    /// A projective canvas (a plane's): the only content whose quad holds
    /// fragments it discards.
    Plane,
}

impl DrawContent {
    pub(crate) const ALL: [Self; 5] = [
        Self::Texture,
        Self::Rect,
        Self::PlainRect,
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
}

/// How a pipeline writes its fragments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PipelineKind {
    /// Source-over onto the target.
    Layer(DrawContent),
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
    let apple = is_apple_gpu(info);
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

/// Whether the adapter is an Apple GPU, where a fragment pays for every
/// per-instance value it reads: most for a `flat` varying, about a third
/// less for an interpolated one, less again for values read from a buffer
/// (see docs/performance/flat-varyings.md). There, `layer.wgsl`'s
/// per-instance floats are interpolated rather than `flat` (interpolating a
/// value that is equal at every vertex returns that value exactly), and
/// `fs_plain_rect` reads the values the vertex shader only passes on from
/// the instance buffer. Neither is known to gain on other GPUs, which keep
/// `flat` varyings.
fn is_apple_gpu(info: &wgpu::AdapterInfo) -> bool {
    info.backend == wgpu::Backend::Metal && info.name.starts_with("Apple")
}

/// `source` with every `@interpolate(flat)` float varying left to the
/// default, perspective-correct interpolation. Integers stay `flat`, as
/// WGSL requires. Not `@interpolate(linear)`: on Apple GPUs that does not
/// return a constant value exactly.
fn with_interpolated_instance_values(source: &str) -> String {
    const FLAT: &str = "@interpolate(flat) ";
    source
        .lines()
        .map(|line| {
            if line.contains(FLAT) && !line.contains("u32") {
                line.replace(FLAT, "")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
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
                DrawContent::Path => "fs_path",
                DrawContent::Plane => "fs_plane",
            },
            Some(wgpu::BlendState::ALPHA_BLENDING),
        ),
        // The root canvas, drawn flat.
        PipelineKind::Blit => ("fs_texture", None),
        PipelineKind::Blend => ("fs_blend", None),
        PipelineKind::BlendPlane => ("fs_blend_plane", None),
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Celesta layer pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: LAYER_INSTANCE_SIZE,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &LAYER_INSTANCE_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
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
}
