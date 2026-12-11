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
    fn fragment(self) -> &'static str {
        match self {
            Self::Texture => "fs_texture",
            Self::Rect => "fs_rect",
            Self::PlainRect => "fs_plain_rect",
            Self::Path => "fs_path",
            Self::Plane => "fs_plane",
        }
    }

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
    LayerWithDepth(DrawContent),
    OpaqueCore,
    OpaqueEdges,
    /// Replaces the target: copies a finished canvas onto it.
    Blit,
    /// Blends a layer drawn flat with a backdrop copy of the target
    /// (`fs_blend`), replacing it.
    Blend,
    /// `Blend` for a projective canvas (`fs_blend_plane`).
    BlendPlane,
}

pub(crate) const CORE_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub(crate) const CORE_VERTICES: u32 = 18;
pub(crate) const MAX_CORE_INSTANCES: usize = 1 << 24;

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

pub(crate) fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    kind: PipelineKind,
) -> wgpu::RenderPipeline {
    let (entry_point, blend) = match kind {
        PipelineKind::Layer(content) | PipelineKind::LayerWithDepth(content) => {
            (content.fragment(), Some(wgpu::BlendState::ALPHA_BLENDING))
        }
        PipelineKind::OpaqueCore | PipelineKind::OpaqueEdges => (
            DrawContent::PlainRect.fragment(),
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
            entry_point: Some(match kind {
                PipelineKind::OpaqueCore => "vs_opaque_core",
                PipelineKind::OpaqueEdges => "vs_opaque_edges",
                _ => "vs_main",
            }),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: if kind == PipelineKind::OpaqueCore {
                &[]
            } else {
                &[Some(wgpu::VertexBufferLayout {
                    array_stride: LAYER_INSTANCE_SIZE,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &LAYER_INSTANCE_ATTRIBUTES,
                })]
            },
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: match kind {
            PipelineKind::LayerWithDepth(_)
            | PipelineKind::OpaqueCore
            | PipelineKind::OpaqueEdges => Some(wgpu::DepthStencilState {
                format: CORE_DEPTH_FORMAT,
                depth_write_enabled: Some(kind == PipelineKind::OpaqueCore),
                depth_compare: Some(if matches!(kind, PipelineKind::LayerWithDepth(_)) {
                    wgpu::CompareFunction::Always
                } else {
                    wgpu::CompareFunction::Greater
                }),
                stencil: Default::default(),
                bias: Default::default(),
            }),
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
