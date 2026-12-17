//! `LayerContent::Plugin`: a content provider (a plugin) supplies textured
//! meshes, and they are drawn here onto a canvas of their own,
//! premultiplied, which then composites as the layer's texture. A mesh can
//! be clipped by other meshes, tinted with multiply and screen colors,
//! culled when it faces away, and blended normally, additively, or
//! multiplicatively. A provider can supply a 3D scene instead; `scene.rs`
//! draws those onto the same kind of canvas.

use crate::error::GpuRenderError;
use crate::renderer::GpuRenderer;
use crate::scene::{
    IDENTITY, LoadedScene, MemberDraws, SCENE_BUFFER_BUDGET, SceneFrameResources, ScenePipelines,
    frame_canvas, invalid_camera, invalid_frame_canvas, invalid_lights, invalid_shadow,
    non_finite_vertex, scene_buffer_bytes, scene_canvas_size, skinned_bytes, space_buffer_bytes,
};
use crate::space::{
    Source, blend_space, bounds_to_space, camera_of, camera_to_member, camera_to_space,
    default_lights, fit_shadow, lights_of, lights_to_member, lights_to_space, placement,
    shadow_source, shadow_to_space, sources,
};
use crate::texture::{LayerTexture, TextureData};
use celesta_composition::{
    BlendSpace, MAX_SPACE_MEMBERS, ResolvedAsset, SpaceCamera, SpaceLights, SpaceMember,
    SpaceMemberContent, SpaceShadows,
};
use celesta_plugin::scene::DEFAULT_SHADOW_MAP_SIZE;
use celesta_plugin::{
    Bounds, ColorOutput, ContentFrame, ContentModel, ContentProvider, GroupState, MaskMode,
    MaskTarget, MeshAlphaBlend, MeshBlend, MeshColorBlend, MeshInfo, MeshMask, MeshModel, ModelId,
    Notice, NoticeLevel, PluginError, SceneFrame, ShadowProjection, SpaceInputs, TextureOutside,
    TextureSource,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io::Seek;
use std::path::PathBuf;
use wgpu::util::DeviceExt;

pub(crate) const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// What a `Plugin` layer is drawn from.
pub(crate) struct PluginContent<'a> {
    pub(crate) plugin: &'a str,
    pub(crate) assets: &'a BTreeMap<String, ResolvedAsset>,
    pub(crate) time: f64,
    pub(crate) data: &'a Value,
}

/// Something the plugin of a `Plugin` layer wants the user to know about the
/// model it opened for the layer, such as the model's terms of use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginNotice {
    pub layer: String,
    pub plugin: String,
    /// Every notice the model reported, in order: what tells two models with
    /// the same terms apart. Not its files, which can name more than the
    /// notices come from (a VRM avatar's motions): the same avatar with
    /// other motions reports the same notices, and another avatar names
    /// itself in its heading.
    pub model_notices: Vec<String>,
    pub level: NoticeLevel,
    pub message: String,
}

impl fmt::Display for PluginNotice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.level == NoticeLevel::Info {
            formatter.write_str("note: ")?;
        }
        write!(
            formatter,
            "{} (layer {}): {}",
            self.plugin, self.layer, self.message
        )
    }
}

/// The provider plugin content comes from, the models it opened, and the
/// pipelines that draw them (created by the first `Plugin` layer).
#[derive(Default)]
pub(crate) struct MeshState {
    pub(crate) provider: Option<Box<dyn ContentProvider>>,
    pipelines: Option<Pipelines>,
    /// What draws scenes, created by the first scene opened.
    pub(crate) scene_pipelines: Option<ScenePipelines>,
    /// The canvases and buffers scene frames draw with, kept between
    /// frames.
    pub(crate) scene_frames: SceneFrameResources,
    /// By plugin and asset paths.
    models: HashMap<ModelKey, OpenModel>,
    /// The renders begun, which date when each model was last drawn.
    renders: u64,
    /// Why the models that could not be opened or loaded could not be, by
    /// plugin and asset paths, until the provider is replaced or one of
    /// the asset files changes. A preview draws every frame, and asking
    /// for the model again would cost the plugin's start and load again
    /// for the same answer, as the `refused` pipelines of `scene.rs` do.
    failed: HashMap<ModelKey, FailedModel>,
    /// The frames the provider answered in this render, so that a render
    /// asks for a model's frame at one time and data once: measuring a 3D
    /// plane and drawing each of its bands draw the same answer. Cleared
    /// as a render begins and ends.
    pub(crate) asked: Vec<AskedFrame>,
    /// The canvases meshes frames draw with besides their output, kept
    /// between frames.
    canvases: MeshCanvases,
}

/// The canvases a meshes frame draws with besides its output, kept between
/// frames and grown when a frame needs larger ones.
#[derive(Default)]
struct MeshCanvases {
    /// What formula-blended meshes read the canvas under them from.
    backdrop: Option<KeptTexture>,
    /// Group canvases not in use; their bind groups read them as a mesh
    /// texture (group 0).
    groups: Vec<KeptTexture>,
}

/// A group canvas of at least `width` x `height` from the pool, the
/// smallest that fits, or a new one. A new one replaces the largest in the
/// pool and covers it too, so the pool never holds more canvases than a
/// frame has groups open at once, however their bounds change.
fn take_group_canvas(
    device: &wgpu::Device,
    pipelines: &Pipelines,
    canvases: &mut MeshCanvases,
    width: u32,
    height: u32,
) -> KeptTexture {
    let area = |kept: &KeptTexture| u64::from(kept.width) * u64::from(kept.height);
    let fitting = canvases
        .groups
        .iter()
        .enumerate()
        .filter(|(_, kept)| kept.width >= width && kept.height >= height)
        .min_by_key(|(_, kept)| area(kept))
        .map(|(index, _)| index);
    let kept = match fitting {
        Some(index) => canvases.groups.swap_remove(index),
        None => {
            let largest =
                (0..canvases.groups.len()).max_by_key(|&index| area(&canvases.groups[index]));
            let (width, height) = match largest.map(|index| canvases.groups.swap_remove(index)) {
                Some(replaced) => (width.max(replaced.width), height.max(replaced.height)),
                None => (width, height),
            };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Celesta mesh group canvas"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: OUTPUT_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Celesta mesh group canvas"),
                layout: &pipelines.texture_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            &texture.create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&pipelines.sampler),
                    },
                ],
            });
            #[cfg(test)]
            CANVAS_ALLOCATIONS.with(|count| count.set(count.get() + 1));
            KeptTexture {
                width,
                height,
                texture,
                bind_group,
            }
        }
    };
    #[cfg(test)]
    LARGEST_GROUP_CANVAS.with(|largest| {
        largest.set(
            largest
                .get()
                .max(u64::from(kept.width) * u64::from(kept.height)),
        );
    });
    kept
}

/// A texture kept for reuse, with the bind group that reads it.
struct KeptTexture {
    width: u32,
    height: u32,
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

#[cfg(test)]
thread_local! {
    /// Draws every `Blend` mesh through the formula path, so tests can
    /// compare it with the fixed-function one.
    pub(crate) static FORCE_FORMULA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Counts the kept canvases allocated on this thread.
    pub(crate) static CANVAS_ALLOCATIONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The most texels a group canvas used on this thread had.
    pub(crate) static LARGEST_GROUP_CANVAS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// How many group canvases the last frame drawn left in the pool.
    pub(crate) static POOLED_GROUP_CANVASES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A model's key: its plugin and asset paths.
type ModelKey = (String, BTreeMap<String, PathBuf>);

/// A frame the provider answered, and what it was asked for.
pub(crate) struct AskedFrame {
    model: ModelKey,
    /// The time's bits, so that only the same time matches.
    time: u64,
    data: Value,
    /// What a member of a space was told, which its answer may follow.
    space: Option<SpaceInputs>,
    frame: ContentFrame,
}

impl MeshState {
    /// Installs `provider`. The models the previous provider opened are its
    /// own, by ids `provider` never gave: they are closed and forgotten, so
    /// `provider` opens its own.
    pub(crate) fn replace_provider(&mut self, provider: Box<dyn ContentProvider>) {
        if let Some(previous) = self.provider.as_mut() {
            for (_, open) in self.models.drain() {
                previous.close(open.loaded.id());
            }
        }
        self.models.clear();
        self.failed.clear();
        self.provider = Some(provider);
    }

    /// Starts a render.
    pub(crate) fn begin_render(&mut self) {
        self.renders += 1;
    }

    /// Closes the models no layer drew in the last [`MODEL_IDLE_RENDERS`]
    /// renders and drops what Celesta held for them, and the instances of
    /// buffers the open ones hold that this render did not draw (see
    /// `LoadedScene::trim_instances`), as a render ends, also
    /// one that failed part way: their textures and buffers, and the draw
    /// pipelines no model still loaded uses. Compiled shaders stay in
    /// `ScenePipelines`' cache, so a model opened again is not compiled
    /// again; that cache drops the shaders no loaded model holds once it
    /// reaches `MAX_CACHED_SHADERS`, a soft threshold. A model is opened
    /// again when a layer draws it later.
    /// How many instances of its buffers each open scene model holds, in
    /// no particular order.
    #[cfg(test)]
    pub(crate) fn instance_counts(&self) -> Vec<usize> {
        self.models
            .values()
            .filter_map(|open| match &open.loaded {
                LoadedModel::Scene(scene) => Some(scene.instances.len()),
                LoadedModel::Meshes(_) => None,
            })
            .collect()
    }

    pub(crate) fn close_idle_models(&mut self) {
        // The models kept hold only the instances this render drew.
        for open in self.models.values_mut() {
            if let LoadedModel::Scene(scene) = &mut open.loaded {
                scene.trim_instances();
            }
        }
        let renders = self.renders;
        let provider = &mut self.provider;
        let mut closed_scene = false;
        self.models.retain(|_, open| {
            let idle = renders - open.last_used >= MODEL_IDLE_RENDERS;
            if idle {
                if let Some(provider) = provider.as_mut() {
                    provider.close(open.loaded.id());
                }
                closed_scene |= matches!(open.loaded, LoadedModel::Scene(_));
            }
            !idle
        });
        // The models are dropped, so the pipelines only they held are held
        // by the cache alone.
        if closed_scene && let Some(pipelines) = self.scene_pipelines.as_mut() {
            pipelines.drop_unused_pipelines();
        }
    }
}

/// How many renders in a row a plugin model may go undrawn before it is
/// closed: about five seconds of playback or export at 60 fps. Scrubbing
/// or cutting back to a model within that keeps it, rather than have the
/// plugin read and parse it again; a model the composition has moved on
/// from does not stay open, in Celesta and in the plugin's process, until
/// the project is reopened.
pub(crate) const MODEL_IDLE_RENDERS: u64 = 300;

/// A model the provider could not open, or that could not be loaded.
struct FailedModel {
    /// The files it was made of: its asset files, and for a model that
    /// failed to load, the texture files it lists.
    files: Vec<PathBuf>,
    /// Each file's length and modification time when it failed, so that a
    /// file replaced since is tried again.
    stamps: Vec<FileStamp>,
    reason: FailedReason,
}

type FileStamp = Option<(u64, std::time::SystemTime)>;

/// Why a model failed, kept as each frame it is drawn for reports it, with
/// that frame's layer.
enum FailedReason {
    Open(PluginError),
    /// A texture file it lists could not be decoded.
    ImageDecode {
        asset: String,
        message: String,
    },
    /// Content that cannot be drawn, as `InvalidPluginContent`'s message.
    Content(String),
}

/// Each file's length and modification time, `None` for one that cannot
/// be read.
fn file_stamps<'a>(paths: impl IntoIterator<Item = &'a PathBuf>) -> Vec<FileStamp> {
    paths
        .into_iter()
        .map(|path| {
            let metadata = std::fs::metadata(path).ok()?;
            Some((metadata.len(), metadata.modified().ok()?))
        })
        .collect()
}

/// The files `model`'s textures are read from.
fn texture_files(model: &ContentModel) -> Vec<PathBuf> {
    let sources: Vec<&TextureSource> = match model {
        ContentModel::Meshes(model) => model
            .textures
            .iter()
            .map(|texture| &texture.source)
            .collect(),
        ContentModel::Scene(model) => model
            .textures
            .iter()
            .map(|texture| &texture.source)
            .collect(),
    };
    sources
        .into_iter()
        .filter_map(|source| match source {
            TextureSource::Path(path) => Some(path.clone()),
            TextureSource::Rgba { .. } => None,
        })
        .collect()
}

impl FailedReason {
    fn new(error: &GpuRenderError) -> Self {
        match error {
            GpuRenderError::Plugin { source, .. } => Self::Open(source.clone()),
            GpuRenderError::ImageDecode { asset, source } => Self::ImageDecode {
                asset: asset.clone(),
                message: source.to_string(),
            },
            GpuRenderError::InvalidPluginContent { message, .. } => Self::Content(message.clone()),
            other => Self::Content(other.to_string()),
        }
    }

    /// The error `layer` fails with, as it first failed.
    fn error(&self, layer: &str) -> GpuRenderError {
        match self {
            Self::Open(source) => GpuRenderError::Plugin {
                layer: layer.to_owned(),
                source: source.clone(),
            },
            Self::ImageDecode { asset, message } => GpuRenderError::ImageDecode {
                asset: asset.clone(),
                source: image::ImageError::IoError(std::io::Error::other(message.clone())),
            },
            Self::Content(message) => GpuRenderError::InvalidPluginContent {
                layer: layer.to_owned(),
                message: message.clone(),
            },
        }
    }
}

/// A model the provider opened, and what it said about the model then.
struct OpenModel {
    loaded: LoadedModel,
    notices: Vec<Notice>,
    /// The render that last drew it (see `MeshState::renders`).
    last_used: u64,
}

/// A model opened as 2D meshes or as a 3D scene.
enum LoadedModel {
    Meshes(LoadedMeshes),
    Scene(LoadedScene),
}

impl LoadedModel {
    fn id(&self) -> ModelId {
        match self {
            Self::Meshes(meshes) => meshes.id,
            Self::Scene(scene) => scene.id,
        }
    }

    fn canvas(&self) -> [f32; 2] {
        match self {
            Self::Meshes(meshes) => meshes.model.canvas,
            Self::Scene(scene) => scene.model.canvas,
        }
    }

    /// The size in texels of `canvas` drawn at `density` texels a layer
    /// unit, no side longer than `max_dimension`.
    fn texels(&self, canvas: [f32; 2], density: f64, max_dimension: u32) -> (u32, u32) {
        match self {
            // A scene's canvas costs many times a mesh canvas's texels.
            Self::Scene(_) => scene_canvas_size(canvas, density, max_dimension),
            Self::Meshes(_) => {
                let largest = canvas[0].max(canvas[1]).max(1.0);
                let scale = density.min(f64::from(max_dimension) / f64::from(largest));
                let width = ((f64::from(canvas[0]) * scale).ceil() as u32).max(1);
                let height = ((f64::from(canvas[1]) * scale).ceil() as u32).max(1);
                (width, height)
            }
        }
    }
}

struct LoadedMeshes {
    id: ModelId,
    model: MeshModel,
    /// Each model texture, bound as group 0.
    textures: Vec<wgpu::BindGroup>,
    /// Each texture's UV scale and offset (`[su, sv, ou, ov]`): a clear
    /// texture is uploaded with a clear ring, which its UVs move inside.
    uv_transforms: Vec<[f32; 4]>,
}

struct Pipelines {
    texture_layout: wgpu::BindGroupLayout,
    mask_layout: wgpu::BindGroupLayout,
    meshes_layout: wgpu::BindGroupLayout,
    /// By fixed-function blend and whether back faces are culled.
    draw: HashMap<(FixedBlend, bool), wgpu::RenderPipeline>,
    /// By mode (masking, dodging) and whether back faces are culled.
    mask: [[wgpu::RenderPipeline; 2]; 2],
    /// Binds the backdrop a formula-blended mesh reads, as group 3.
    backdrop_layout: wgpu::BindGroupLayout,
    /// Formula blends, by whether back faces are culled.
    formula: [wgpu::RenderPipeline; 2],
    /// Groups composited by a fixed-function blend.
    group_draw: HashMap<FixedBlend, wgpu::RenderPipeline>,
    /// Groups composited by a formula blend.
    group_formula: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    /// Bound as the mask of meshes without one.
    no_mask: wgpu::BindGroup,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 2],
    uv: [f32; 2],
    mesh: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MeshUniform {
    multiply: [f32; 4],
    screen: [f32; 4],
    opacity_mask: [f32; 4],
    /// Color blend index, alpha blend index, whether a group's canvas is
    /// taken as the formula takes a source, unused.
    blend: [f32; 4],
}

impl Pipelines {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Celesta mesh shader"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("blend.wgsl"), include_str!("mesh.wgsl")).into(),
            ),
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Celesta mesh texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let mask_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Celesta mesh mask layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let meshes_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Celesta mesh uniforms layout"),
            // The meshes' and groups' uniforms, mask sources' thresholds,
            // and the view of the canvas drawn on.
            entries: &[
                storage(0),
                storage(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Celesta mesh pipeline layout"),
            bind_group_layouts: &[
                Some(&texture_layout),
                Some(&mask_layout),
                Some(&meshes_layout),
            ],
            immediate_size: 0,
        });
        let backdrop_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Celesta mesh backdrop layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let formula_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Celesta mesh formula pipeline layout"),
            bind_group_layouts: &[
                Some(&texture_layout),
                Some(&mask_layout),
                Some(&meshes_layout),
                Some(&backdrop_layout),
            ],
            immediate_size: 0,
        });
        let vertex_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32],
        })];
        let pipeline_in = |layout: &wgpu::PipelineLayout,
                           label: &str,
                           entry: &str,
                           format,
                           blend: Option<wgpu::BlendState>,
                           cull: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &vertex_buffers,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: cull.then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = |label: &str, entry: &str, format, blend: wgpu::BlendState, cull: bool| {
            pipeline_in(&layout, label, entry, format, Some(blend), cull)
        };
        let formula = [false, true].map(|cull| {
            pipeline_in(
                &formula_layout,
                "Celesta mesh formula",
                "fs_formula",
                OUTPUT_FORMAT,
                None,
                cull,
            )
        });
        // Blend states for premultiplied color. Additive and multiplicative
        // blends leave the canvas's alpha as it is.
        let component = |src_factor, dst_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        use wgpu::BlendFactor::{
            Dst, DstAlpha, One, OneMinusDst, OneMinusSrc, OneMinusSrcAlpha, Zero,
        };
        let keep_alpha = component(Zero, One);
        let over_alpha = component(One, OneMinusSrcAlpha);
        let state = |color, alpha| wgpu::BlendState { color, alpha };
        let blends = [
            (FixedBlend::NormalOver, state(over_alpha, over_alpha)),
            (
                FixedBlend::ScreenOver,
                state(component(One, OneMinusSrc), over_alpha),
            ),
            (
                FixedBlend::ExclusionOver,
                state(component(OneMinusDst, OneMinusSrc), over_alpha),
            ),
            (
                FixedBlend::NormalAtop,
                state(component(DstAlpha, OneMinusSrcAlpha), keep_alpha),
            ),
            (
                FixedBlend::ScreenAtop,
                state(component(DstAlpha, OneMinusSrc), keep_alpha),
            ),
            (
                FixedBlend::Out,
                state(
                    component(Zero, OneMinusSrcAlpha),
                    component(Zero, OneMinusSrcAlpha),
                ),
            ),
            (
                FixedBlend::AddGlowOver,
                state(component(One, One), over_alpha),
            ),
            (FixedBlend::Additive, state(component(One, One), keep_alpha)),
            (
                FixedBlend::Multiplicative,
                state(component(Dst, OneMinusSrcAlpha), keep_alpha),
            ),
        ];
        let mut draw = HashMap::new();
        let mut group_draw = HashMap::new();
        for (blend, state) in blends {
            for cull in [false, true] {
                draw.insert(
                    (blend, cull),
                    pipeline("Celesta mesh draw", "fs_main", OUTPUT_FORMAT, state, cull),
                );
            }
            group_draw.insert(
                blend,
                pipeline(
                    "Celesta mesh group",
                    "fs_group",
                    OUTPUT_FORMAT,
                    state,
                    false,
                ),
            );
        }
        let group_formula = pipeline_in(
            &formula_layout,
            "Celesta mesh group formula",
            "fs_group_formula",
            OUTPUT_FORMAT,
            None,
            false,
        );
        // Coverage: a masking source raises it, `c + a·(1 - c)`; a dodging
        // one lowers it, `c·(1 - a)`.
        let mask_blends = [component(One, OneMinusSrc), component(Zero, OneMinusSrc)];
        let mask = mask_blends.map(|blend| {
            [false, true].map(|cull| {
                pipeline(
                    "Celesta mesh mask",
                    "fs_mask",
                    MASK_FORMAT,
                    wgpu::BlendState {
                        color: blend,
                        alpha: blend,
                    },
                    cull,
                )
            })
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Celesta mesh sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        // Fully white: `1 - mask` covers nothing, but unmasked meshes never read it.
        let blank = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Celesta mesh no mask"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: MASK_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &[255],
        );
        let no_mask = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Celesta mesh no mask"),
            layout: &mask_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &blank.create_view(&Default::default()),
                ),
            }],
        });
        Self {
            texture_layout,
            mask_layout,
            meshes_layout,
            draw,
            mask,
            backdrop_layout,
            formula,
            group_draw,
            group_formula,
            sampler,
            no_mask,
        }
    }
}

/// A straight-alpha RGBA image premultiplied, with every mip level down to
/// 1x1, each the box average of the one above.
fn premultiplied_mips(width: u32, height: u32, pixels: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut level: Vec<u8> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|texel| {
            let alpha = u32::from(texel[3]);
            let scale = |channel: u8| ((u32::from(channel) * alpha + 127) / 255) as u8;
            [scale(texel[0]), scale(texel[1]), scale(texel[2]), texel[3]]
        })
        .collect();
    let (mut width, mut height) = (width, height);
    let mut levels = Vec::new();
    loop {
        let next_width = (width / 2).max(1);
        let next_height = (height / 2).max(1);
        let done = width == 1 && height == 1;
        if done {
            levels.push((width, height, level));
            break;
        }
        let mut next = vec![0_u8; (next_width * next_height * 4) as usize];
        for y in 0..next_height {
            for x in 0..next_width {
                for channel in 0..4 {
                    let mut sum = 0_u32;
                    let mut count = 0_u32;
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let sx = (x * 2 + dx).min(width - 1);
                            let sy = (y * 2 + dy).min(height - 1);
                            sum += u32::from(level[((sy * width + sx) * 4 + channel) as usize]);
                            count += 1;
                        }
                    }
                    next[((y * next_width + x) * 4 + channel) as usize] =
                        ((sum + count / 2) / count) as u8;
                }
            }
        }
        levels.push((width, height, level));
        level = next;
        width = next_width;
        height = next_height;
    }
    levels
}

/// A texture's mip levels: each one's width, height, and RGBA texels.
type MipLevels = Vec<(u32, u32, Vec<u8>)>;

/// A straight-alpha RGBA image as a texture that reads clear outside
/// [0, 1] under clamp-to-edge sampling: a one-texel clear ring around it,
/// premultiplied mips of that, and every level's outermost ring cleared
/// (the base's already is). Exact against clamp-to-border bilinear sampling
/// at full size; minified, content fades within one texel of the level.
/// Returns the levels and the UV transform `[su, sv, ou, ov]` that moves
/// the image's [0, 1] onto the padded texture.
fn clear_padded_mips(width: u32, height: u32, pixels: &[u8]) -> (MipLevels, [f32; 4]) {
    let (padded_width, padded_height) = (width + 2, height + 2);
    let mut padded = vec![0_u8; (padded_width * padded_height * 4) as usize];
    for row in 0..height {
        let from = (row * width * 4) as usize;
        let to = (((row + 1) * padded_width + 1) * 4) as usize;
        padded[to..to + (width * 4) as usize]
            .copy_from_slice(&pixels[from..from + (width * 4) as usize]);
    }
    let mut levels = premultiplied_mips(padded_width, padded_height, &padded);
    // A level under 3 texels a side would be all ring, so a thin texture
    // minified onto it would vanish: the chain stops before one, and stronger
    // minification samples the last level kept.
    let kept = levels
        .iter()
        .skip(1)
        .take_while(|(w, h, _)| (*w).min(*h) >= 3)
        .count();
    levels.truncate(1 + kept);
    for (level_width, level_height, texels) in levels.iter_mut().skip(1) {
        let (w, h) = (*level_width as usize, *level_height as usize);
        for y in 0..h {
            for x in 0..w {
                if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                    texels[(y * w + x) * 4..(y * w + x) * 4 + 4].fill(0);
                }
            }
        }
    }
    let scale = |size: u32| size as f32 / (size + 2) as f32;
    let offset = |size: u32| 1.0 / (size + 2) as f32;
    (
        levels,
        [scale(width), scale(height), offset(width), offset(height)],
    )
}

/// UVs as they are: an edge texture's transform.
const NO_UV_TRANSFORM: [f32; 4] = [1.0, 1.0, 0.0, 0.0];

/// One mask source as the coverage pass draws it: the mesh, whether it
/// masks or dodges, and its threshold's bits (so steps compare exactly).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MaskStep {
    mesh: usize,
    mode: MaskMode,
    threshold: Option<u32>,
}

/// `mask`'s mesh sources, in order. Group sources are refused before
/// drawing.
fn mask_steps(mask: &MeshMask) -> Vec<MaskStep> {
    mask.sources
        .iter()
        .filter_map(|source| match source.target {
            MaskTarget::Mesh(mesh) => Some(MaskStep {
                mesh,
                mode: source.mode,
                threshold: source.threshold.map(f32::to_bits),
            }),
            MaskTarget::Group(_) => None,
        })
        .collect()
}

/// The meshes `mask`'s sources name, in order.
fn mask_meshes(mask: &MeshMask) -> impl Iterator<Item = usize> + '_ {
    mask.sources
        .iter()
        .filter_map(|source| match source.target {
            MaskTarget::Mesh(mesh) => Some(mesh),
            MaskTarget::Group(_) => None,
        })
}

/// Whether one of `mask`'s sources is a group, which is not drawn yet.
fn has_group_source(mask: &MeshMask) -> bool {
    mask.sources
        .iter()
        .any(|source| matches!(source.target, MaskTarget::Group(_)))
}

/// The buffers every draw of a frame binds as group 2, beside its view.
#[derive(Clone, Copy)]
struct MeshStorage<'a> {
    uniforms: &'a wgpu::Buffer,
    thresholds: &'a wgpu::Buffer,
}

impl MeshStorage<'_> {
    /// Group 2 for drawing on a canvas of `texture_size` texels whose
    /// origin is `origin` on a layer canvas of `layer_size`: positions in
    /// the layer canvas's clip space land on it.
    fn bind_group(
        &self,
        device: &wgpu::Device,
        pipelines: &Pipelines,
        layer_size: [u32; 2],
        texture_size: [u32; 2],
        origin: [u32; 2],
    ) -> wgpu::BindGroup {
        let [layer_width, layer_height] = layer_size.map(|side| side as f32);
        let [width, height] = texture_size.map(|side| side as f32);
        let [x, y] = origin.map(|side| side as f32);
        let view: [f32; 8] = [
            layer_width / width,
            layer_height / height,
            (layer_width - 2.0 * x) / width - 1.0,
            1.0 - (layer_height - 2.0 * y) / height,
            x,
            y,
            0.0,
            0.0,
        ];
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Celesta mesh view"),
            contents: bytemuck::cast_slice(&view),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Celesta mesh uniforms"),
            layout: &pipelines.meshes_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.thresholds.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: buffer.as_entire_binding(),
                },
            ],
        })
    }
}

/// A canvas a frame draws on: the layer's, or a group's.
struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// Its top-left on the layer's canvas, in texels.
    origin: [u32; 2],
    /// Its texture's size.
    size: [u32; 2],
    /// Whether a pass has cleared it this frame.
    cleared: bool,
    /// Group 2 for drawing on it.
    group: wgpu::BindGroup,
}

/// A group open around the meshes being drawn: its canvas, or none when it
/// draws nothing (hidden, transparent, or inside such a group).
struct OpenGroup {
    group: usize,
    target: Option<Target>,
    /// The pooled canvas `target` draws on, given back when it closes.
    kept: Option<KeptTexture>,
}

/// What a frame knows of its groups: the model's, their quads' index
/// ranges, and their mask sets.
struct GroupTables<'a> {
    groups: &'a [celesta_plugin::MeshGroup],
    ranges: &'a [std::ops::Range<u32>],
    mask_of: &'a HashMap<usize, usize>,
}

/// A frame's buffers and bind groups, shared by every pass that draws it.
struct FrameDraw<'a> {
    device: &'a wgpu::Device,
    pipelines: &'a Pipelines,
    vertex_buffer: &'a wgpu::Buffer,
    index_buffer: &'a wgpu::Buffer,
    storage: MeshStorage<'a>,
    /// Coverage canvases, by mask set.
    mask_groups: &'a [wgpu::BindGroup],
    layer_size: [u32; 2],
}

impl FrameDraw<'_> {
    /// `kept`, a group's canvas, as a target whose origin is `origin`.
    fn target(&self, kept: &KeptTexture, origin: [u32; 2]) -> Target {
        let size = [kept.width, kept.height];
        Target {
            texture: kept.texture.clone(),
            view: kept.texture.create_view(&Default::default()),
            origin,
            size,
            cleared: false,
            group: self.storage.bind_group(
                self.device,
                self.pipelines,
                self.layer_size,
                size,
                origin,
            ),
        }
    }

    /// A pass drawing on `target`, clearing it the first time.
    fn begin(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &mut Target,
    ) -> wgpu::RenderPass<'static> {
        let load = if std::mem::replace(&mut target.cleared, true) {
            wgpu::LoadOp::Load
        } else {
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
        };
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Celesta mesh draw"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.set_bind_group(2, &target.group, &[]);
        pass
    }

    /// The coverage canvas of mask set `set`, or the blank one.
    fn mask(&self, set: Option<usize>) -> &wgpu::BindGroup {
        set.map_or(&self.pipelines.no_mask, |set| &self.mask_groups[set])
    }

    /// Draws `range` (a mesh, or a group's quad, `bounds` texels of the
    /// layer's canvas) on `target` through the formula `pipeline`: copies
    /// what is under it into the backdrop first. Draws nothing where it
    /// leaves the target.
    #[expect(
        clippy::too_many_arguments,
        reason = "one draw's own state; the frame's is in self"
    )]
    fn formula(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &mut Target,
        canvases: &mut MeshCanvases,
        bounds: (u32, u32, u32, u32),
        pipeline: &wgpu::RenderPipeline,
        source: &wgpu::BindGroup,
        mask: Option<usize>,
        range: std::ops::Range<u32>,
    ) -> Result<(), GpuRenderError> {
        let (x, y, w, h) = bounds;
        let [ox, oy] = target.origin;
        let left = x.max(ox) - ox;
        let top = y.max(oy) - oy;
        let right = (x + w).min(ox + target.size[0]).saturating_sub(ox);
        let bottom = (y + h).min(oy + target.size[1]).saturating_sub(oy);
        if right <= left || bottom <= top {
            return Ok(());
        }
        if !target.cleared {
            drop(self.begin(encoder, target));
        }
        let backdrop = kept_backdrop(
            self.device,
            &self.pipelines.backdrop_layout,
            canvases,
            target.size[0],
            target.size[1],
        )?;
        // Whole columns, as the compositor's backdrop copies are
        // (`aligned_copy_columns`: a Metal fault).
        let limit = target.size[0].min(backdrop.width);
        let (copy_x, copy_width) =
            crate::compositor::aligned_copy_columns(left, right - left, limit);
        let at = wgpu::Origin3d {
            x: copy_x,
            y: top,
            z: 0,
        };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: at,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &backdrop.texture,
                mip_level: 0,
                origin: at,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: copy_width,
                height: bottom - top,
                depth_or_array_layers: 1,
            },
        );
        let mut pass = self.begin(encoder, target);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, source, &[]);
        pass.set_bind_group(1, self.mask(mask), &[]);
        pass.set_bind_group(3, &backdrop.bind_group, &[]);
        pass.set_scissor_rect(left, top, right - left, bottom - top);
        pass.draw_indexed(range, 0, 0..1);
        Ok(())
    }

    /// Composites `open`'s canvas onto `parent` through its blend, colors,
    /// opacity, and mask, and gives the canvas back to the pool.
    fn close(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        parent: &mut Target,
        open: OpenGroup,
        tables: &GroupTables<'_>,
        canvases: &mut MeshCanvases,
    ) -> Result<(), GpuRenderError> {
        let (Some(target), Some(kept)) = (open.target, open.kept) else {
            return Ok(());
        };
        // Nothing drew on it this frame: it still holds what it held last
        // in the pool.
        if !target.cleared {
            canvases.groups.push(kept);
            return Ok(());
        }
        let group = open.group;
        let range = tables.ranges[group].clone();
        let mask = tables.mask_of.get(&group).copied();
        let blend = tables.groups[group].blend;
        let result = match fixed_blend(blend).filter(|_| !reads_backdrop(blend)) {
            Some(fixed) => {
                if !range.is_empty() {
                    let mut pass = self.begin(encoder, parent);
                    pass.set_pipeline(&self.pipelines.group_draw[&fixed]);
                    pass.set_bind_group(0, &kept.bind_group, &[]);
                    pass.set_bind_group(1, self.mask(mask), &[]);
                    pass.draw_indexed(range, 0, 0..1);
                }
                Ok(())
            }
            None => {
                let [x, y] = target.origin;
                let bounds = (x, y, target.size[0], target.size[1]);
                self.formula(
                    encoder,
                    parent,
                    canvases,
                    bounds,
                    &self.pipelines.group_formula,
                    &kept.bind_group,
                    mask,
                    range,
                )
            }
        };
        canvases.groups.push(kept);
        result
    }
}

/// Composites `open`, just taken off `stack`, onto the group below it on
/// `stack` or onto `layer`. A group without a canvas (hidden, transparent,
/// off the canvas, or in such a group) has nothing to composite, and only a
/// group with a canvas opens groups with canvases inside it.
fn close_group(
    draw: &FrameDraw<'_>,
    encoder: &mut wgpu::CommandEncoder,
    stack: &mut [OpenGroup],
    layer: &mut Target,
    open: OpenGroup,
    tables: &GroupTables<'_>,
    canvases: &mut MeshCanvases,
) -> Result<(), GpuRenderError> {
    if open.target.is_none() {
        return Ok(());
    }
    let parent = match stack.last_mut() {
        Some(parent) => parent
            .target
            .as_mut()
            .expect("a group with a canvas is in one"),
        None => layer,
    };
    draw.close(encoder, parent, open, tables, canvases)
}

/// `mesh.wgsl`'s mask mode: 0 none, 1 inside the mask, 2 outside it.
fn mask_mode(mask: Option<&MeshMask>) -> f32 {
    match mask {
        None => 0.0,
        Some(mask) if mask.inverted => 2.0,
        Some(_) => 1.0,
    }
}

/// `mesh.wgsl`'s blend indices for `blend`: color, alpha, whether a group's
/// canvas is taken as the formula takes a source (1), and 0. Additive and
/// multiplicative blends only draw by fixed function, with the canvas as
/// it is.
fn blend_indices(blend: MeshBlend) -> [f32; 4] {
    match blend {
        MeshBlend::Blend { color, alpha } => [
            color_blend_index(color) as f32,
            alpha_blend_index(alpha) as f32,
            1.0,
            0.0,
        ],
        MeshBlend::Additive | MeshBlend::Multiplicative => [0.0; 4],
    }
}

/// The smallest texel rectangle `(x, y, w, h)` holding both.
fn union_bounds(a: (u32, u32, u32, u32), b: (u32, u32, u32, u32)) -> (u32, u32, u32, u32) {
    let (x, y) = (a.0.min(b.0), a.1.min(b.1));
    let (right, bottom) = ((a.0 + a.2).max(b.0 + b.2), (a.1 + a.3).max(b.1 + b.3));
    (x, y, right - x, bottom - y)
}

/// Whether a mesh with `blend` draws through the formula path, reading the
/// canvas under it.
fn reads_backdrop(blend: MeshBlend) -> bool {
    #[cfg(test)]
    if FORCE_FORMULA.with(std::cell::Cell::get) && matches!(blend, MeshBlend::Blend { .. }) {
        return true;
    }
    fixed_blend(blend).is_none()
}

/// The texels of a `width` x `height` canvas of `canvas` units that
/// `positions` cover, rounded out and cut to the canvas: `(x, y, w, h)`, or
/// none when that is empty.
pub(crate) fn texel_bounds(
    positions: &[[f32; 2]],
    canvas: [f32; 2],
    width: u32,
    height: u32,
) -> Option<(u32, u32, u32, u32)> {
    let scale = [width as f32 / canvas[0], height as f32 / canvas[1]];
    let (low, high) = positions.iter().fold(
        ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]),
        |(low, high), position| {
            (
                [0, 1].map(|axis| low[axis].min(position[axis] * scale[axis])),
                [0, 1].map(|axis| high[axis].max(position[axis] * scale[axis])),
            )
        },
    );
    let limit = [width as f32, height as f32];
    let start = [0, 1].map(|axis| low[axis].floor().clamp(0.0, limit[axis]) as u32);
    let end = [0, 1].map(|axis| high[axis].ceil().clamp(0.0, limit[axis]) as u32);
    let (w, h) = (
        end[0].saturating_sub(start[0]),
        end[1].saturating_sub(start[1]),
    );
    (w > 0 && h > 0).then_some((start[0], start[1], w, h))
}

/// The kept backdrop texture, at least `width` x `height`, allocated or
/// grown when it is smaller.
fn kept_backdrop<'a>(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    canvases: &'a mut MeshCanvases,
    width: u32,
    height: u32,
) -> Result<&'a KeptTexture, GpuRenderError> {
    let fits = canvases
        .backdrop
        .as_ref()
        .is_some_and(|kept| kept.width >= width && kept.height >= height);
    if !fits {
        let (width, height) = canvases.backdrop.as_ref().map_or((width, height), |kept| {
            (kept.width.max(width), kept.height.max(height))
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Celesta mesh backdrop"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTPUT_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Celesta mesh backdrop"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&Default::default()),
                ),
            }],
        });
        #[cfg(test)]
        CANVAS_ALLOCATIONS.with(|count| count.set(count.get() + 1));
        canvases.backdrop = Some(KeptTexture {
            width,
            height,
            texture,
            bind_group,
        });
    }
    Ok(canvases.backdrop.as_ref().expect("allocated above"))
}

/// A blend whose formula a GPU blend state gives exactly on premultiplied
/// color, so it draws in a batch without reading the backdrop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum FixedBlend {
    NormalOver,
    ScreenOver,
    ExclusionOver,
    NormalAtop,
    ScreenAtop,
    /// Destination-out, whatever the color blend.
    Out,
    AddGlowOver,
    Additive,
    /// Also `multiply` with `atop`.
    Multiplicative,
}

/// `blend`'s fixed-function equivalent, if it has one.
pub(crate) fn fixed_blend(blend: MeshBlend) -> Option<FixedBlend> {
    use MeshAlphaBlend as A;
    use MeshColorBlend as C;
    Some(match blend {
        MeshBlend::Additive => FixedBlend::Additive,
        MeshBlend::Multiplicative => FixedBlend::Multiplicative,
        MeshBlend::Blend { alpha: A::Out, .. } => FixedBlend::Out,
        MeshBlend::Blend { color, alpha } => match (color, alpha) {
            (C::Normal, A::Over) => FixedBlend::NormalOver,
            (C::Screen, A::Over) => FixedBlend::ScreenOver,
            (C::Exclusion, A::Over) => FixedBlend::ExclusionOver,
            (C::Normal, A::Atop) => FixedBlend::NormalAtop,
            (C::Screen, A::Atop) => FixedBlend::ScreenAtop,
            (C::AddGlow, A::Over) => FixedBlend::AddGlowOver,
            (C::Multiply, A::Atop) => FixedBlend::Multiplicative,
            _ => return None,
        },
    })
}

/// Why `model` cannot be drawn: it refers to a texture or mesh it lacks,
/// a mesh's texture coordinates are not finite, or it uses what is not
/// drawn yet.
fn invalid_model(model: &MeshModel) -> Option<String> {
    let meshes = model.meshes.len();
    for (index, mesh) in model.meshes.iter().enumerate() {
        if mesh.texture >= model.textures.len() {
            return Some(format!(
                "mesh {index} uses texture {}, of {}",
                mesh.texture,
                model.textures.len()
            ));
        }
        if mesh.indices.len() % 3 != 0
            || mesh
                .indices
                .iter()
                .any(|vertex| *vertex as usize >= mesh.uvs.len())
        {
            return Some(format!(
                "mesh {index} has triangles outside its {} vertices",
                mesh.uvs.len()
            ));
        }
        if let Some(vertex) = non_finite_vertex(&mesh.uvs) {
            return Some(format!(
                "mesh {index}'s uvs are not finite at vertex {vertex}"
            ));
        }
        if let Some(mask) = &mesh.mask
            && let Some(by) = mask_meshes(mask).find(|by| *by >= meshes)
        {
            return Some(format!("mesh {index} is masked by mesh {by}, of {meshes}"));
        }
        if let Some(group) = mesh.group
            && group >= model.groups.len()
        {
            return Some(format!(
                "mesh {index} is in group {group}, of {}",
                model.groups.len()
            ));
        }
    }
    let mut depths = Vec::with_capacity(model.groups.len());
    for (index, group) in model.groups.iter().enumerate() {
        let depth = match group.parent {
            None => 1,
            Some(parent) if parent < index => depths[parent] + 1,
            Some(parent) => {
                return Some(format!(
                    "group {index}'s parent {parent} is not an earlier group"
                ));
            }
        };
        if depth > MAX_GROUP_DEPTH {
            return Some(format!(
                "group {index} is nested more than {MAX_GROUP_DEPTH} deep"
            ));
        }
        depths.push(depth);
    }
    let masks = model
        .meshes
        .iter()
        .filter_map(|mesh| mesh.mask.as_ref())
        .chain(model.groups.iter().filter_map(|group| group.mask.as_ref()));
    for source in masks.flat_map(|mask| &mask.sources) {
        match source.target {
            MaskTarget::Mesh(mesh) if mesh >= meshes => {
                return Some(format!("a mask source names mesh {mesh}, of {meshes}"));
            }
            MaskTarget::Group(group) if group >= model.groups.len() => {
                return Some(format!(
                    "a mask source names group {group}, of {}",
                    model.groups.len()
                ));
            }
            _ => {}
        }
        if let Some(threshold) = source.threshold
            && !(0.0..=1.0).contains(&threshold)
        {
            return Some(format!("mask threshold {threshold} is not between 0 and 1"));
        }
    }
    if !(model.canvas[0] > 0.0 && model.canvas[1] > 0.0) {
        return Some(format!("the canvas is {:?}", model.canvas));
    }
    None
}

/// What of `model` the renderer does not draw yet.
fn not_drawn_yet_in(model: &MeshModel) -> Option<String> {
    let group_masks = model.groups.iter().filter_map(|group| group.mask.as_ref());
    let mesh_masks = model.meshes.iter().filter_map(|mesh| mesh.mask.as_ref());
    mesh_masks
        .chain(group_masks)
        .any(has_group_source)
        .then(|| "masks by groups are not drawn yet".to_owned())
}

/// `blend.wgsl`'s `blend` index for `color`: layers' numbers
/// (`layer::blend_mode_index`) for the modes they share, then the three
/// meshes have besides.
pub(crate) fn color_blend_index(color: MeshColorBlend) -> u32 {
    match color {
        MeshColorBlend::Normal => 0,
        MeshColorBlend::Multiply => 1,
        MeshColorBlend::Screen => 2,
        MeshColorBlend::Overlay => 3,
        MeshColorBlend::Add => 4,
        MeshColorBlend::Difference => 5,
        MeshColorBlend::Darken => 6,
        MeshColorBlend::Lighten => 7,
        MeshColorBlend::ColorDodge => 8,
        MeshColorBlend::ColorBurn => 9,
        MeshColorBlend::HardLight => 10,
        MeshColorBlend::SoftLight => 11,
        MeshColorBlend::Exclusion => 12,
        MeshColorBlend::Hue => 13,
        MeshColorBlend::Saturation => 14,
        MeshColorBlend::Color => 15,
        MeshColorBlend::Luminosity => 16,
        MeshColorBlend::AddGlow => 17,
        MeshColorBlend::LinearBurn => 18,
        MeshColorBlend::LinearLight => 19,
    }
}

/// `mesh.wgsl`'s index for `alpha`.
pub(crate) fn alpha_blend_index(alpha: MeshAlphaBlend) -> u32 {
    match alpha {
        MeshAlphaBlend::Over => 0,
        MeshAlphaBlend::Atop => 1,
        MeshAlphaBlend::Out => 2,
        MeshAlphaBlend::Conjoint => 3,
        MeshAlphaBlend::Disjoint => 4,
    }
}

/// How deep groups nest at most.
const MAX_GROUP_DEPTH: usize = 8;

/// Whether a mesh is drawn this frame: visible, not fully transparent, and
/// with triangles. A mesh that is not drawn may still mask others.
pub(crate) fn is_drawn(info: &MeshInfo, state: &celesta_plugin::MeshState) -> bool {
    state.visible && state.opacity > 0.0 && !info.indices.is_empty()
}

/// The groups `mesh` is drawn in, innermost first.
pub(crate) fn group_chain(model: &MeshModel, mesh: usize) -> Vec<usize> {
    let mut chain = Vec::new();
    let mut group = model.meshes[mesh].group;
    while let Some(index) = group {
        chain.push(index);
        group = model.groups[index].parent;
    }
    chain
}

/// Why `frame` does not fit `model`'s groups and order. Its meshes' indices
/// are in range (checked before).
fn invalid_frame(model: &MeshModel, frame: &celesta_plugin::MeshFrame) -> Option<String> {
    let mut listed = vec![false; model.meshes.len()];
    for state in &frame.meshes {
        if std::mem::replace(&mut listed[state.index], true) {
            return Some(format!("frame lists mesh {} twice", state.index));
        }
    }
    let mut stated = vec![false; model.groups.len()];
    for group in &frame.groups {
        if group.index >= model.groups.len() {
            return Some(format!(
                "frame lists group {}, of {}",
                group.index,
                model.groups.len()
            ));
        }
        if std::mem::replace(&mut stated[group.index], true) {
            return Some(format!("frame lists group {} twice", group.index));
        }
        let numbers = [group.opacity]
            .into_iter()
            .chain(group.multiply)
            .chain(group.screen);
        if !numbers.into_iter().all(f32::is_finite) {
            return Some(format!("group {}'s state is not finite", group.index));
        }
    }
    // Each group's drawn members, by their position among the drawn meshes.
    let mut spans: Vec<Option<(usize, usize, usize)>> = vec![None; model.groups.len()];
    let drawn = frame
        .meshes
        .iter()
        .filter(|state| is_drawn(&model.meshes[state.index], state));
    for (position, state) in drawn.enumerate() {
        for group in group_chain(model, state.index) {
            let span = spans[group].get_or_insert((position, position, 0));
            span.1 = position;
            span.2 += 1;
        }
    }
    for (group, span) in spans.iter().enumerate() {
        if let Some((first, last, count)) = span
            && last - first + 1 != *count
        {
            return Some(format!(
                "group {group}'s drawn meshes are not drawn together"
            ));
        }
    }
    None
}

/// Why a texture `width` by `height` texels cannot be uploaded: it has no
/// texel, or a side longer than `max` texels, the GPU's limit.
fn check_texture_size(index: usize, width: u32, height: u32, max: u32) -> Result<(), String> {
    if width == 0 || height == 0 || width.max(height) > max {
        return Err(format!(
            "texture {index} is {width}x{height}, outside 1 to {max} texels a side"
        ));
    }
    Ok(())
}

/// Texture `index`'s pixels, read from its file or taken as sent, once its
/// size is within 1 to `max_texture_dimension` texels a side. A file's size
/// is read from its header, so an oversized one is refused undecoded.
pub(crate) fn texture_image(
    source: &TextureSource,
    index: usize,
    max_texture_dimension: u32,
    layer: &str,
) -> Result<image::RgbaImage, GpuRenderError> {
    let invalid = |message| GpuRenderError::InvalidPluginContent {
        layer: layer.to_owned(),
        message,
    };
    let check = |width, height| {
        check_texture_size(index, width, height, max_texture_dimension).map_err(invalid)
    };
    match source {
        TextureSource::Path(path) => {
            let decode_error = |source| GpuRenderError::ImageDecode {
                asset: path.display().to_string(),
                source,
            };
            let io_error = |error| decode_error(image::ImageError::IoError(error));
            // One handle for the header and the pixels, so both read the same
            // file even if another replaces it at `path` in between.
            let file = std::fs::File::open(path).map_err(io_error)?;
            let reader = |file| {
                image::ImageReader::new(std::io::BufReader::new(file))
                    .with_guessed_format()
                    .map_err(io_error)
            };
            let (width, height) = reader(&file)?.into_dimensions().map_err(decode_error)?;
            check(width, height)?;
            (&file)
                .seek(std::io::SeekFrom::Start(0))
                .map_err(io_error)?;
            // Contents rewritten in place since the header was read are
            // still held to the size, while decoding and after.
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(max_texture_dimension);
            limits.max_image_height = Some(max_texture_dimension);
            let mut reader = reader(&file)?;
            reader.limits(limits);
            let image = reader.decode().map_err(decode_error)?.to_rgba8();
            check(image.width(), image.height())?;
            Ok(image)
        }
        TextureSource::Rgba {
            width,
            height,
            pixels,
        } => {
            check(*width, *height)?;
            image::RgbaImage::from_raw(*width, *height, pixels.as_ref().clone()).ok_or_else(|| {
                invalid(format!(
                    "a {width}x{height} texture of {} bytes",
                    pixels.len()
                ))
            })
        }
    }
}

impl LoadedMeshes {
    fn load(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipelines: &Pipelines,
        max_texture_dimension: u32,
        id: ModelId,
        model: MeshModel,
        layer: &str,
    ) -> Result<Self, GpuRenderError> {
        if let Some(message) = invalid_model(&model).or_else(|| not_drawn_yet_in(&model)) {
            return Err(GpuRenderError::InvalidPluginContent {
                layer: layer.to_owned(),
                message,
            });
        }
        let mut textures = Vec::new();
        let mut uv_transforms = Vec::new();
        for (index, texture) in model.textures.iter().enumerate() {
            let clear = texture.outside == TextureOutside::Clear;
            // A clear texture gains a ring, so its image has two texels less.
            let room = if clear { 2 } else { 0 };
            let image = texture_image(
                &texture.source,
                index,
                max_texture_dimension.saturating_sub(room),
                layer,
            )?;
            let (levels, uv_transform) = if clear {
                clear_padded_mips(image.width(), image.height(), image.as_raw())
            } else {
                (
                    premultiplied_mips(image.width(), image.height(), image.as_raw()),
                    NO_UV_TRANSFORM,
                )
            };
            uv_transforms.push(uv_transform);
            let data: Vec<u8> = levels
                .iter()
                .flat_map(|(_, _, pixels)| pixels.iter().copied())
                .collect();
            let texture = device.create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("Celesta mesh model texture"),
                    size: wgpu::Extent3d {
                        width: levels[0].0,
                        height: levels[0].1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: levels.len() as u32,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &data,
            );
            textures.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Celesta mesh model texture"),
                layout: &pipelines.texture_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            &texture.create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&pipelines.sampler),
                    },
                ],
            }));
        }
        Ok(Self {
            id,
            model,
            textures,
            uv_transforms,
        })
    }
}

impl GpuRenderer {
    /// The model's canvas, drawn at `density` texels per layer unit, and the
    /// canvas's size in layer units.
    /// Opens the model `content` names, unless it is open already, marks it
    /// drawn in this render, and reports its notices under `layer`. The key
    /// it is kept by.
    fn open_model(
        &mut self,
        layer: &str,
        content: &PluginContent<'_>,
    ) -> Result<ModelKey, GpuRenderError> {
        let mut paths = BTreeMap::new();
        for (name, asset) in content.assets {
            paths.insert(name.clone(), self.local_asset_path(asset)?);
        }
        let key = (content.plugin.to_owned(), paths);
        let plugin_error = |source| GpuRenderError::Plugin {
            layer: layer.to_owned(),
            source,
        };
        if self.meshes.pipelines.is_none() {
            self.meshes.pipelines = Some(Pipelines::new(&self.device, &self.queue));
        }
        if !self.meshes.models.contains_key(&key) {
            if let Some(failed) = self.meshes.failed.get(&key) {
                if file_stamps(&failed.files) == failed.stamps {
                    return Err(failed.reason.error(layer));
                }
                self.meshes.failed.remove(&key);
            }
            // Before it is opened: a file replaced while it opens is tried
            // again.
            let stamps = file_stamps(key.1.values());
            let provider = self
                .meshes
                .provider
                .as_mut()
                .ok_or_else(|| GpuRenderError::MissingContentProvider(layer.to_owned()))?;
            let fail = |meshes: &mut MeshState, error: GpuRenderError, textures: Vec<PathBuf>| {
                let mut stamps = stamps;
                stamps.extend(file_stamps(&textures));
                let files = key.1.values().cloned().chain(textures).collect();
                let reason = FailedReason::new(&error);
                meshes.failed.insert(
                    key.clone(),
                    FailedModel {
                        files,
                        stamps,
                        reason,
                    },
                );
                error
            };
            let opened = match provider.open(content.plugin, &key.1) {
                Ok(opened) => opened,
                Err(error) => {
                    return Err(fail(&mut self.meshes, plugin_error(error), Vec::new()));
                }
            };
            let id = opened.model;
            let notices = opened.notices;
            let textures = texture_files(&opened.content);
            let scene = matches!(opened.content, ContentModel::Scene(_));
            let loaded = match opened.content {
                ContentModel::Meshes(model) => LoadedMeshes::load(
                    &self.device,
                    &self.queue,
                    pipelines_ref(&self.meshes),
                    self.max_texture_dimension,
                    id,
                    model,
                    layer,
                )
                .map(LoadedModel::Meshes),
                ContentModel::Scene(model) => match self.scene_target {
                    Some(target) => {
                        // Loading makes the pipelines the model's materials
                        // use.
                        let pipelines = self.meshes.scene_pipelines.get_or_insert_with(|| {
                            ScenePipelines::new(&self.device, &self.queue, target)
                        });
                        LoadedScene::load(
                            &self.device,
                            &self.queue,
                            pipelines,
                            self.max_texture_dimension,
                            id,
                            model,
                            layer,
                        )
                        .map(LoadedModel::Scene)
                    }
                    None => Err(GpuRenderError::InvalidPluginContent {
                        layer: layer.to_owned(),
                        message: "this GPU cannot render to, blend, and sample Rgba16Float or Rgba8Unorm, which a scene is drawn on".to_owned(),
                    }),
                },
            };
            let loaded = match loaded {
                Ok(loaded) => loaded,
                Err(error) => {
                    // Nothing draws a model that failed to load.
                    if let Some(provider) = self.meshes.provider.as_mut() {
                        provider.close(id);
                    }
                    // Out of memory, another load may not be.
                    let ran_out_of_memory = scene
                        && self
                            .meshes
                            .scene_pipelines
                            .as_ref()
                            .is_some_and(|pipelines| pipelines.ran_out_of_memory);
                    if ran_out_of_memory {
                        return Err(error);
                    }
                    return Err(fail(&mut self.meshes, error, textures));
                }
            };
            self.meshes.models.insert(
                key.clone(),
                OpenModel {
                    loaded,
                    notices,
                    last_used: 0,
                },
            );
        }
        // Drawn in this render, before anything about its frame can fail.
        let renders = self.meshes.renders;
        self.meshes
            .models
            .get_mut(&key)
            .expect("opened above")
            .last_used = renders;
        let open = &self.meshes.models[&key];
        // Once per model, as its notices tell it: two layers drawing it, with
        // the same or other motions, list its notices once, and two models
        // with the same terms list them for each.
        let model_notices: Vec<String> = open
            .notices
            .iter()
            .map(|notice| notice.message.clone())
            .collect();
        for notice in &open.notices {
            if !self.plugin_notices.iter().any(|reported| {
                reported.plugin == content.plugin
                    && reported.model_notices == model_notices
                    && reported.message == notice.message
            }) {
                self.plugin_notices.push(PluginNotice {
                    layer: layer.to_owned(),
                    plugin: content.plugin.to_owned(),
                    model_notices: model_notices.clone(),
                    level: notice.level,
                    message: notice.message.clone(),
                });
            }
        }
        Ok(key)
    }

    /// The frame of the open model `key` that `content` asks for, told
    /// `space` when it is a member of one. A frame this render already
    /// asked for, with the same space, is not asked for again.
    fn ask_frame(
        &mut self,
        layer: &str,
        key: &ModelKey,
        content: &PluginContent<'_>,
        space: Option<&SpaceInputs>,
    ) -> Result<ContentFrame, GpuRenderError> {
        let time = content.time.to_bits();
        let asked = self.meshes.asked.iter().find(|asked| {
            asked.model == *key
                && asked.time == time
                && asked.data == *content.data
                && asked.space.as_ref() == space
        });
        if let Some(asked) = asked {
            return Ok(asked.frame.clone());
        }
        let id = self.meshes.models[key].loaded.id();
        let provider = self
            .meshes
            .provider
            .as_mut()
            .ok_or_else(|| GpuRenderError::MissingContentProvider(layer.to_owned()))?;
        let frame = provider
            .frame(id, content.time, content.data, space)
            .map_err(|source| GpuRenderError::Plugin {
                layer: layer.to_owned(),
                source,
            })?;
        self.meshes.asked.push(AskedFrame {
            model: key.clone(),
            time,
            data: content.data.clone(),
            space: space.cloned(),
            frame: frame.clone(),
        });
        Ok(frame)
    }

    pub(crate) fn plugin_texture(
        &mut self,
        layer: &str,
        content: &PluginContent<'_>,
        density: f64,
    ) -> Result<(LayerTexture, [f32; 2]), GpuRenderError> {
        let key = self.open_model(layer, content)?;
        let open = &self.meshes.models[&key];
        let max_dimension = self.max_texture_dimension;
        let last_canvas = match &open.loaded {
            LoadedModel::Scene(scene) => Some(scene.last_canvas),
            LoadedModel::Meshes(_) => None,
        };
        match last_canvas {
            // A meshes frame keeps the model's canvas, so measuring one
            // asks for no frame.
            None if self.measuring_plane => {
                let canvas = open.loaded.canvas();
                let (width, height) = open.loaded.texels(canvas, density, max_dimension);
                return Ok((self.stand_in_texture(width, height), canvas));
            }
            // Before the plugin's frame and its checks, any of which can
            // fail: one bad frame does not cost the next its canvas. A
            // frame that sets another canvas marks that one too.
            Some(last) if !self.measuring_plane => {
                let size = scene_canvas_size(last, density, max_dimension);
                self.meshes.scene_frames.mark_used(size);
            }
            _ => {}
        }

        // A scene frame can set its own canvas, so it is asked for before
        // the canvas is sized, when only measuring too. A scene drawn alone
        // is asked as it always was, without a space.
        let frame = self.ask_frame(layer, &key, content, None)?;
        let invalid = |message: String| GpuRenderError::InvalidPluginContent {
            layer: layer.to_owned(),
            message,
        };
        let mismatch = |message: &str| invalid(message.to_owned());
        let open = self.meshes.models.get_mut(&key).expect("opened above");
        let canvas = match (&frame, &mut open.loaded) {
            (ContentFrame::Scene(frame), LoadedModel::Scene(scene)) => {
                if let Some(message) = invalid_frame_canvas(frame) {
                    return Err(invalid(message));
                }
                let canvas = frame_canvas(&scene.model, frame);
                if !self.measuring_plane {
                    scene.last_canvas = canvas;
                }
                canvas
            }
            (_, loaded) => loaded.canvas(),
        };
        let (width, height) = open.loaded.texels(canvas, density, max_dimension);
        if self.measuring_plane {
            return Ok((self.stand_in_texture(width, height), canvas));
        }
        if matches!(open.loaded, LoadedModel::Scene(_)) {
            self.meshes.scene_frames.mark_used((width, height));
        }

        let (frame, loaded) = match (frame, &self.meshes.models[&key].loaded) {
            (ContentFrame::Meshes(frame), LoadedModel::Meshes(loaded)) => (frame, loaded),
            (ContentFrame::Scene(frame), LoadedModel::Scene(scene)) => {
                // A scene drawn alone is the one member of its own space,
                // seen through its own camera, and lit by nothing when it
                // names no lights.
                let Some(camera) = frame.camera else {
                    return Err(mismatch("a scene used alone needs a camera"));
                };
                let lights = frame.lights.clone().unwrap_or_default();
                let alone = [MemberDraws {
                    layer,
                    scene,
                    frame: &frame,
                    placement: IDENTITY,
                    draw_order: 0,
                    instance: 0,
                }];
                let mut resources = std::mem::take(&mut self.meshes.scene_frames);
                let texture = self.space_texture(
                    layer,
                    &alone,
                    &camera,
                    &lights,
                    canvas,
                    // In its own colour space.
                    blend_space(None, &[scene.model.color_output]),
                    frame.shadow.as_ref(),
                    width,
                    height,
                    &mut resources,
                );
                self.meshes.scene_frames = resources;
                return Ok((texture?, canvas));
            }
            (ContentFrame::Scene(_), LoadedModel::Meshes(_)) => {
                return Err(mismatch("the plugin sent a scene frame for meshes"));
            }
            (ContentFrame::Meshes(_), LoadedModel::Scene(_)) => {
                return Err(mismatch("the plugin sent a meshes frame for a scene"));
            }
        };
        // The field alone, so the kept canvases can be borrowed beside it.
        let pipelines = self
            .meshes
            .pipelines
            .as_ref()
            .expect("created before drawing");
        let infos = &loaded.model.meshes;
        for state in &frame.meshes {
            let Some(info) = infos.get(state.index) else {
                return Err(GpuRenderError::InvalidPluginContent {
                    layer: layer.to_owned(),
                    message: format!("frame lists mesh {}, of {}", state.index, infos.len()),
                });
            };
            if state.positions.len() != info.uvs.len() {
                return Err(GpuRenderError::InvalidPluginContent {
                    layer: layer.to_owned(),
                    message: format!(
                        "mesh {} has {} positions for {} vertices",
                        state.index,
                        state.positions.len(),
                        info.uvs.len()
                    ),
                });
            }
        }
        if let Some(message) = invalid_frame(&loaded.model, &frame) {
            return Err(GpuRenderError::InvalidPluginContent {
                layer: layer.to_owned(),
                message,
            });
        }

        // Every mesh's vertices and triangles, wherever it draws.
        let mut vertices = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut ranges = vec![0..0; infos.len()];
        let mut uniforms = vec![<MeshUniform as bytemuck::Zeroable>::zeroed(); infos.len()];
        for mesh in &frame.meshes {
            let info = &infos[mesh.index];
            let base = vertices.len() as u32;
            let [su, sv, ou, ov] = loaded.uv_transforms[info.texture];
            for (position, uv) in mesh.positions.iter().zip(&info.uvs) {
                vertices.push(Vertex {
                    position: [
                        position[0] / canvas[0] * 2.0 - 1.0,
                        1.0 - position[1] / canvas[1] * 2.0,
                    ],
                    uv: [uv[0] * su + ou, uv[1] * sv + ov],
                    mesh: mesh.index as u32,
                });
            }
            let start = indices.len() as u32;
            indices.extend(info.indices.iter().map(|index| base + *index));
            ranges[mesh.index] = start..indices.len() as u32;
            uniforms[mesh.index] = MeshUniform {
                multiply: [mesh.multiply[0], mesh.multiply[1], mesh.multiply[2], 1.0],
                screen: [mesh.screen[0], mesh.screen[1], mesh.screen[2], 1.0],
                opacity_mask: [mesh.opacity, mask_mode(info.mask.as_ref()), 0.0, 0.0],
                blend: blend_indices(info.blend),
            };
        }
        let output = self.plugin_canvas(width, height);
        let drawn: Vec<_> = frame
            .meshes
            .iter()
            .filter(|mesh| is_drawn(&infos[mesh.index], mesh))
            .collect();

        // Groups: each one's state, the texels its drawn meshes cover (on
        // the layer's canvas), its uniforms after the meshes', and a quad
        // over those texels that composites it.
        let model = &loaded.model;
        let group_states: Vec<GroupState> = (0..model.groups.len())
            .map(|index| {
                frame
                    .groups
                    .iter()
                    .find(|state| state.index == index)
                    .cloned()
                    .unwrap_or(GroupState {
                        index,
                        ..GroupState::default()
                    })
            })
            .collect();
        let mut group_bounds: Vec<Option<(u32, u32, u32, u32)>> = vec![None; model.groups.len()];
        for mesh in &drawn {
            let Some(bounds) = texel_bounds(&mesh.positions, canvas, width, height) else {
                continue;
            };
            for group in group_chain(model, mesh.index) {
                group_bounds[group] = Some(match group_bounds[group] {
                    None => bounds,
                    Some(other) => union_bounds(other, bounds),
                });
            }
        }
        let mut group_ranges = vec![0..0; model.groups.len()];
        for (index, group) in model.groups.iter().enumerate() {
            let state = &group_states[index];
            let origin = group_bounds[index].map_or([0, 0], |(x, y, w, _)| {
                [crate::compositor::aligned_copy_columns(x, w, width).0, y]
            });
            uniforms.push(MeshUniform {
                multiply: [state.multiply[0], state.multiply[1], state.multiply[2], 1.0],
                screen: [state.screen[0], state.screen[1], state.screen[2], 1.0],
                opacity_mask: [
                    state.opacity,
                    mask_mode(group.mask.as_ref()),
                    origin[0] as f32,
                    origin[1] as f32,
                ],
                blend: blend_indices(group.blend),
            });
            let Some((x, y, w, h)) = group_bounds[index] else {
                continue;
            };
            let base = vertices.len() as u32;
            let clip = |tx: u32, ty: u32| {
                [
                    tx as f32 / width as f32 * 2.0 - 1.0,
                    1.0 - ty as f32 / height as f32 * 2.0,
                ]
            };
            for position in [
                clip(x, y),
                clip(x + w, y),
                clip(x + w, y + h),
                clip(x, y + h),
            ] {
                vertices.push(Vertex {
                    position,
                    uv: [0.0, 0.0],
                    mesh: (infos.len() + index) as u32,
                });
            }
            let start = indices.len() as u32;
            indices.extend([0, 2, 1, 0, 3, 2].map(|corner| base + corner));
            group_ranges[index] = start..indices.len() as u32;
        }
        if !indices.is_empty() {
            let vertex_buffer = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Celesta mesh vertices"),
                    contents: bytemuck::cast_slice(&vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
            let index_buffer = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Celesta mesh indices"),
                    contents: bytemuck::cast_slice(&indices),
                    usage: wgpu::BufferUsages::INDEX,
                });
            let uniform_buffer =
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Celesta mesh uniforms"),
                        contents: bytemuck::cast_slice(&uniforms),
                        usage: wgpu::BufferUsages::STORAGE,
                    });
            // One coverage canvas per distinct list of mask sources; each
            // source drawn as its own instance, whose threshold the shader
            // reads by instance.
            let mut mask_sets: Vec<Vec<MaskStep>> = Vec::new();
            let mut set_of = |mask: &MeshMask| {
                let steps = mask_steps(mask);
                match mask_sets.iter().position(|set| *set == steps) {
                    Some(set) => set,
                    None => {
                        mask_sets.push(steps);
                        mask_sets.len() - 1
                    }
                }
            };
            // By mesh index, and by group index.
            let mut mask_of = HashMap::new();
            let mut group_mask_of = HashMap::new();
            for mesh in &drawn {
                if let Some(mask) = &infos[mesh.index].mask {
                    mask_of.insert(mesh.index, set_of(mask));
                }
            }
            for (index, group) in model.groups.iter().enumerate() {
                if let Some(mask) = &group.mask
                    && group_bounds[index].is_some()
                {
                    group_mask_of.insert(index, set_of(mask));
                }
            }
            let mut thresholds: Vec<f32> = mask_sets
                .iter()
                .flatten()
                .map(|step| step.threshold.map_or(-1.0, f32::from_bits))
                .collect();
            if thresholds.is_empty() {
                thresholds.push(-1.0);
            }
            let threshold_buffer =
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Celesta mesh mask thresholds"),
                        contents: bytemuck::cast_slice(&thresholds),
                        usage: wgpu::BufferUsages::STORAGE,
                    });
            let storage = MeshStorage {
                uniforms: &uniform_buffer,
                thresholds: &threshold_buffer,
            };
            // The layer's canvas: masks draw on canvases its size.
            let layer_group = storage.bind_group(
                &self.device,
                pipelines,
                [width, height],
                [width, height],
                [0, 0],
            );
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Celesta mesh layer"),
                });
            let mut mask_groups = Vec::new();
            let mut slot = 0_u32;
            for set in &mask_sets {
                // An empty mask covers nothing, as the union of no meshes
                // did before mask sources.
                let start = if set.is_empty() || set.iter().any(|step| step.mode == MaskMode::Mask)
                {
                    wgpu::Color::TRANSPARENT
                } else {
                    wgpu::Color::WHITE
                };
                let mask = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("Celesta mesh mask"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: MASK_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = mask.create_view(&Default::default());
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Celesta mesh mask"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(start),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                    pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.set_bind_group(1, &pipelines.no_mask, &[]);
                    pass.set_bind_group(2, &layer_group, &[]);
                    // A mask's own visibility and opacity do not matter:
                    // a hidden mesh still clips the meshes it masks.
                    for step in set {
                        let range = ranges[step.mesh].clone();
                        let instance = slot;
                        slot += 1;
                        if range.is_empty() {
                            continue;
                        }
                        let info = &infos[step.mesh];
                        let mode = usize::from(step.mode == MaskMode::Dodge);
                        pass.set_pipeline(&pipelines.mask[mode][usize::from(!info.double_sided)]);
                        pass.set_bind_group(0, &loaded.textures[info.texture], &[]);
                        pass.draw_indexed(range, 0, instance..instance + 1);
                    }
                }
                mask_groups.push(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Celesta mesh mask"),
                    layout: &pipelines.mask_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    }],
                }));
            }
            let draw = FrameDraw {
                device: &self.device,
                pipelines,
                vertex_buffer: &vertex_buffer,
                index_buffer: &index_buffer,
                storage,
                mask_groups: &mask_groups,
                layer_size: [width, height],
            };
            let mut layer = Target {
                texture: output.clone(),
                view: output.create_view(&Default::default()),
                origin: [0, 0],
                size: [width, height],
                cleared: false,
                group: layer_group,
            };
            let canvases = &mut self.meshes.canvases;
            let tables = GroupTables {
                groups: &model.groups,
                ranges: &group_ranges,
                mask_of: &group_mask_of,
            };
            // The groups open around the mesh being drawn, outermost first;
            // a group without a canvas is hidden (or draws nothing), and so
            // is everything in it.
            let mut stack: Vec<OpenGroup> = Vec::new();
            let mut index = 0;
            while index < drawn.len() {
                let mesh = drawn[index];
                let chain: Vec<usize> = group_chain(model, mesh.index).into_iter().rev().collect();
                while stack.len() > chain.len()
                    || stack
                        .last()
                        .is_some_and(|open| chain[stack.len() - 1] != open.group)
                {
                    let open = stack.pop().expect("not empty");
                    close_group(
                        &draw,
                        &mut encoder,
                        &mut stack,
                        &mut layer,
                        open,
                        &tables,
                        canvases,
                    )?;
                }
                for &group in &chain[stack.len()..] {
                    let hidden = stack.last().is_some_and(|open| open.target.is_none())
                        || !group_states[group].visible
                        || group_states[group].opacity <= 0.0;
                    let open = match (hidden, group_bounds[group]) {
                        (false, Some((x, y, w, h))) => {
                            let (x, w) = crate::compositor::aligned_copy_columns(x, w, width);
                            let kept = take_group_canvas(&self.device, pipelines, canvases, w, h);
                            OpenGroup {
                                group,
                                target: Some(draw.target(&kept, [x, y])),
                                kept: Some(kept),
                            }
                        }
                        _ => OpenGroup {
                            group,
                            target: None,
                            kept: None,
                        },
                    };
                    stack.push(open);
                }
                let target = match stack.last_mut() {
                    None => &mut layer,
                    Some(OpenGroup {
                        target: Some(target),
                        ..
                    }) => target,
                    Some(OpenGroup { target: None, .. }) => {
                        index += 1;
                        continue;
                    }
                };
                let info = &infos[mesh.index];
                let mask = mask_of.get(&mesh.index).copied();
                if reads_backdrop(info.blend) {
                    index += 1;
                    let Some(bounds) = texel_bounds(&mesh.positions, canvas, width, height) else {
                        continue;
                    };
                    let pipeline = &pipelines.formula[usize::from(!info.double_sided)];
                    let source = &loaded.textures[info.texture];
                    let range = ranges[mesh.index].clone();
                    draw.formula(
                        &mut encoder,
                        target,
                        canvases,
                        bounds,
                        pipeline,
                        source,
                        mask,
                        range,
                    )?;
                    continue;
                }
                // A run of fixed-function meshes in the same groups, in one
                // pass.
                let end = drawn[index..]
                    .iter()
                    .position(|other| {
                        reads_backdrop(infos[other.index].blend)
                            || infos[other.index].group != info.group
                    })
                    .map_or(drawn.len(), |offset| index + offset);
                let mut pass = draw.begin(&mut encoder, target);
                for mesh in &drawn[index..end] {
                    let info = &infos[mesh.index];
                    let fixed = fixed_blend(info.blend).expect("a fixed-function blend");
                    pass.set_pipeline(&pipelines.draw[&(fixed, !info.double_sided)]);
                    pass.set_bind_group(0, &loaded.textures[info.texture], &[]);
                    pass.set_bind_group(1, draw.mask(mask_of.get(&mesh.index).copied()), &[]);
                    pass.draw_indexed(ranges[mesh.index].clone(), 0, 0..1);
                }
                index = end;
            }
            while let Some(open) = stack.pop() {
                close_group(
                    &draw,
                    &mut encoder,
                    &mut stack,
                    &mut layer,
                    open,
                    &tables,
                    canvases,
                )?;
            }
            if !layer.cleared {
                drop(draw.begin(&mut encoder, &mut layer));
            }
            #[cfg(test)]
            POOLED_GROUP_CANVASES.with(|pooled| pooled.set(canvases.groups.len()));
            self.queue.submit([encoder.finish()]);
        }
        Ok((self.plugin_layer_texture(output, width, height), canvas))
    }

    /// A shared 3D space as a texture, and its canvas: every member's scene
    /// drawn together on `canvas`, each where it stands, through the
    /// space's `camera` and under its `lights`, or else those of the first
    /// member that declares the offer (the lights else the default ones).
    /// Each member is asked for its frame once, told the canvas and what is
    /// settled by then, in its own coordinates: the camera's supplier is
    /// asked first, then the lights'. An error about a member names the
    /// member's own id.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn space_layer_texture(
        &mut self,
        layer: &str,
        canvas: [f32; 2],
        camera: Option<&SpaceCamera>,
        lights: Option<&SpaceLights>,
        blend: Option<BlendSpace>,
        shadows: Option<&SpaceShadows>,
        members: &[SpaceMember],
        density: f64,
    ) -> Result<(LayerTexture, [f32; 2]), GpuRenderError> {
        let invalid_space = |message: String| GpuRenderError::InvalidSpace {
            layer: layer.to_owned(),
            message,
        };
        let (width, height) = scene_canvas_size(canvas, density, self.max_texture_dimension);
        // The canvas is the space's own, so measuring it asks no plugin.
        if self.measuring_plane {
            return Ok((self.stand_in_texture(width, height), canvas));
        }
        if members.is_empty() {
            let output = self.plugin_canvas(width, height);
            return Ok((self.plugin_layer_texture(output, width, height), canvas));
        }
        if members.len() > MAX_SPACE_MEMBERS {
            return Err(invalid_space(format!(
                "the space has {} members, more than {MAX_SPACE_MEMBERS}",
                members.len()
            )));
        }
        // Before any plugin is asked, any of which can fail: one bad frame
        // does not cost the next its canvas.
        self.meshes.scene_frames.mark_used((width, height));

        let (sources, order) = sources(camera.is_some(), lights.is_some(), members);
        if sources.camera.is_none() {
            return Err(invalid_space(
                "the space has no camera: give <Scene3D> a camera, or a member that offers one"
                    .to_owned(),
            ));
        }
        let mut settled_camera = camera.map(camera_of).transpose().map_err(invalid_space)?;
        let mut settled_lights = match (sources.lights, lights) {
            (Source::Space, Some(lights)) => {
                let lights = lights_of(lights);
                if let Some(message) = invalid_lights(&lights) {
                    return Err(invalid_space(message));
                }
                Some(lights)
            }
            (Source::Member(_), _) => None,
            _ => Some(default_lights()),
        };

        let placements: Vec<[f32; 16]> = members
            .iter()
            .map(|member| placement(member.position, member.rotation, member.scale))
            .collect();
        let mut answers: Vec<Option<(ModelKey, SceneFrame)>> =
            members.iter().map(|_| None).collect();
        for index in order {
            let member = &members[index];
            let invalid = |message: &str| GpuRenderError::InvalidPluginContent {
                layer: member.id.clone(),
                message: message.to_owned(),
            };
            let not_a_scene =
                "a member of a 3D space must be a 3D scene; this plugin returned 2D meshes";
            let SpaceMemberContent::Plugin {
                plugin,
                assets,
                time,
                data,
            } = &member.content;
            let content = PluginContent {
                plugin,
                assets,
                time: *time,
                data,
            };
            let key = self.open_model(&member.id, &content)?;
            if !matches!(self.meshes.models[&key].loaded, LoadedModel::Scene(_)) {
                return Err(invalid(not_a_scene));
            }
            let inputs = SpaceInputs {
                canvas,
                camera: settled_camera
                    .as_ref()
                    .map(|camera| camera_to_member(camera, &placements[index])),
                lights: settled_lights
                    .as_ref()
                    .map(|lights| lights_to_member(lights, member.rotation)),
            };
            let ContentFrame::Scene(frame) =
                self.ask_frame(&member.id, &key, &content, Some(&inputs))?
            else {
                return Err(invalid(not_a_scene));
            };
            // An offer the space does not take, declared or not, is not
            // used: a plugin written before spaces always answers with a
            // camera and lights. It is still checked with the rest of the
            // frame (`invalid_scene_frame`): a camera or lights that are
            // not valid are a fault of the plugin's, whoever uses them.
            if sources.camera == Some(Source::Member(index)) {
                let Some(offered) = &frame.camera else {
                    return Err(invalid(
                        "the member offers the space's camera but its frame has none",
                    ));
                };
                if let Some(message) = invalid_camera(offered) {
                    return Err(invalid(&message));
                }
                settled_camera = Some(camera_to_space(offered, &placements[index]));
            }
            if sources.lights == Source::Member(index) {
                let Some(offered) = &frame.lights else {
                    return Err(invalid(
                        "the member offers the space's lights but its frame has none",
                    ));
                };
                if let Some(message) = invalid_lights(offered) {
                    return Err(invalid(&message));
                }
                settled_lights = Some(lights_to_space(offered, member.rotation));
            }
            answers[index] = Some((key, frame));
        }
        let answers: Vec<(ModelKey, SceneFrame)> = answers
            .into_iter()
            .map(|answer| answer.expect("every member was asked"))
            .collect();
        let outputs: Vec<ColorOutput> = answers
            .iter()
            .map(|(key, _)| match &self.meshes.models[key].loaded {
                LoadedModel::Scene(scene) => scene.model.color_output,
                LoadedModel::Meshes(_) => unreachable!("checked when the member was opened"),
            })
            .collect();
        let blend = blend_space(blend, &outputs);
        let camera = settled_camera.expect("its source answered");
        let lights = settled_lights.expect("their source answered");

        // The main light's shadow map: on when the space says so and has a
        // main light. Its projection is the space's own; else the offer of
        // the first member that declared one, when it gives one this
        // frame; else fitted around what the members cast. A space where
        // nothing casts has no map.
        let shadow = match (shadows, lights.directional.first()) {
            (Some(shadows), Some(main)) => {
                let size = shadows.size.unwrap_or(DEFAULT_SHADOW_MAP_SIZE);
                let given = match shadow_source(shadows.projection.is_some(), members) {
                    Source::Space => {
                        let own = ShadowProjection {
                            view_projection: shadows.projection.expect("the source says so"),
                            size,
                        };
                        if let Some(message) = invalid_shadow(&own) {
                            return Err(invalid_space(message));
                        }
                        Some(own)
                    }
                    Source::Member(index) => match &answers[index].1.shadow {
                        Some(offer) => {
                            // The map's size is the space's: the offer's
                            // own is not checked, since it is not used.
                            let offer = ShadowProjection { size, ..*offer };
                            if let Some(message) = invalid_shadow(&offer) {
                                return Err(GpuRenderError::InvalidPluginContent {
                                    layer: members[index].id.clone(),
                                    message,
                                });
                            }
                            Some(ShadowProjection {
                                size,
                                ..shadow_to_space(&offer, &placements[index])
                            })
                        }
                        None => None,
                    },
                    Source::Default => None,
                };
                given.or_else(|| {
                    let held: Vec<Bounds> = answers
                        .iter()
                        .zip(&placements)
                        .filter_map(|((key, frame), placement)| {
                            let LoadedModel::Scene(scene) = &self.meshes.models[key].loaded else {
                                return None;
                            };
                            let bounds = scene.caster_bounds(frame)?;
                            Some(bounds_to_space(&bounds, placement))
                        })
                        .collect();
                    fit_shadow(main.direction, &held, size)
                })
            }
            _ => None,
        };

        // Members of one model each skin their own pose, into an instance
        // of the model's buffers each, in member order.
        let mut instances: Vec<usize> = Vec::with_capacity(members.len());
        let mut counts: Vec<(&ModelKey, usize)> = Vec::new();
        for (key, _) in &answers {
            match counts.iter_mut().find(|(counted, _)| *counted == key) {
                Some((_, count)) => {
                    instances.push(*count);
                    *count += 1;
                }
                None => {
                    instances.push(0);
                    counts.push((key, 1));
                }
            }
        }
        let sizes: Vec<(u64, u64, usize)> = counts
            .iter()
            .map(|&(key, count)| match &self.meshes.models[key].loaded {
                LoadedModel::Scene(scene) => (
                    scene_buffer_bytes(&scene.model),
                    skinned_bytes(&scene.model),
                    count,
                ),
                LoadedModel::Meshes(_) => unreachable!("checked when the member was opened"),
            })
            .collect();
        let bytes = space_buffer_bytes(&sizes);
        if bytes > SCENE_BUFFER_BUDGET {
            return Err(invalid_space(format!(
                "the space's models take {bytes} bytes, more than {SCENE_BUFFER_BUDGET}"
            )));
        }
        let pipelines = self
            .meshes
            .scene_pipelines
            .as_ref()
            .expect("created when a scene was opened");
        for &(key, count) in &counts {
            if let Some(LoadedModel::Scene(scene)) =
                self.meshes.models.get_mut(key).map(|open| &mut open.loaded)
            {
                scene.ensure_instances(&self.device, pipelines, count);
            }
        }

        let mut resources = std::mem::take(&mut self.meshes.scene_frames);
        let draws: Vec<MemberDraws<'_>> = members
            .iter()
            .zip(&answers)
            .enumerate()
            .map(|(index, (member, (key, frame)))| MemberDraws {
                layer: &member.id,
                scene: match &self.meshes.models[key].loaded {
                    LoadedModel::Scene(scene) => scene,
                    LoadedModel::Meshes(_) => unreachable!("checked when the member was opened"),
                },
                frame,
                placement: placements[index],
                draw_order: member.draw_order,
                instance: instances[index],
            })
            .collect();
        let texture = self.space_texture(
            layer,
            &draws,
            &camera,
            &lights,
            canvas,
            blend,
            shadow.as_ref(),
            width,
            height,
            &mut resources,
        );
        drop(draws);
        self.meshes.scene_frames = resources;
        Ok((texture?, canvas))
    }

    /// A `width` by `height` canvas plugin content is drawn onto: transparent
    /// until something draws on it.
    pub(crate) fn plugin_canvas(&self, width: u32, height: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Celesta mesh canvas"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTPUT_FORMAT,
            // Copied from where a formula-blended mesh reads what is below.
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    /// A drawn `plugin_canvas` as the layer's texture, premultiplied.
    pub(crate) fn plugin_layer_texture(
        &self,
        output: wgpu::Texture,
        width: u32,
        height: u32,
    ) -> LayerTexture {
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Celesta mesh layer texture"),
            layout: &self.texture_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &output.create_view(&Default::default()),
                ),
            }],
        });
        LayerTexture::from_data(TextureData {
            _texture: output,
            bind_group,
            width,
            height,
            baseline_anchor: 0.0,
            anchor_origin: (0.0, 0.0),
            anchor_span: (1.0, 1.0),
            text_box: None,
            raster_scale: 1.0,
            premultiplied: true,
        })
    }
}

fn pipelines_ref(state: &MeshState) -> &Pipelines {
    state.pipelines.as_ref().expect("created before drawing")
}

#[cfg(test)]
mod tests {
    use super::*;
    use celesta_plugin::{GroupState, MaskSource, MeshFrame, MeshGroup, MeshState};
    use std::sync::Arc;

    /// `meshes` triangles on one texture, each in the group `groups` gives.
    fn grouped(groups: Vec<MeshGroup>, of: &[Option<usize>]) -> MeshModel {
        MeshModel {
            canvas: [8.0, 8.0],
            textures: vec![
                TextureSource::Rgba {
                    width: 1,
                    height: 1,
                    pixels: Arc::new(vec![255; 4]),
                }
                .into(),
            ],
            meshes: of
                .iter()
                .map(|group| MeshInfo {
                    group: *group,
                    uvs: vec![[0.0, 0.0]; 3],
                    indices: vec![0, 1, 2],
                    ..MeshInfo::default()
                })
                .collect(),
            groups,
        }
    }

    fn child_of(parent: Option<usize>) -> MeshGroup {
        MeshGroup {
            parent,
            ..MeshGroup::default()
        }
    }

    fn state(index: usize, visible: bool) -> MeshState {
        MeshState {
            index,
            visible,
            opacity: 1.0,
            multiply: [1.0; 3],
            screen: [0.0; 3],
            positions: vec![[0.0, 0.0]; 3],
        }
    }

    fn order(indices: &[usize]) -> MeshFrame {
        MeshFrame {
            meshes: indices.iter().map(|index| state(*index, true)).collect(),
            groups: vec![],
        }
    }

    fn source(target: MaskTarget, threshold: Option<f32>) -> MaskSource {
        MaskSource {
            target,
            mode: MaskMode::Mask,
            threshold,
        }
    }

    #[test]
    fn color_blend_indices_match_layers() {
        use celesta_composition::BlendMode;
        use celesta_plugin::MeshColorBlend as C;
        let shared = [
            (C::Normal, BlendMode::Normal),
            (C::Multiply, BlendMode::Multiply),
            (C::Screen, BlendMode::Screen),
            (C::Overlay, BlendMode::Overlay),
            (C::Darken, BlendMode::Darken),
            (C::Lighten, BlendMode::Lighten),
            (C::ColorDodge, BlendMode::ColorDodge),
            (C::ColorBurn, BlendMode::ColorBurn),
            (C::HardLight, BlendMode::HardLight),
            (C::SoftLight, BlendMode::SoftLight),
            (C::Difference, BlendMode::Difference),
            (C::Exclusion, BlendMode::Exclusion),
            (C::Hue, BlendMode::Hue),
            (C::Saturation, BlendMode::Saturation),
            (C::Color, BlendMode::Color),
            (C::Luminosity, BlendMode::Luminosity),
            (C::Add, BlendMode::Add),
        ];
        for (mesh, layer) in shared {
            assert_eq!(
                color_blend_index(mesh) as f32,
                crate::layer::blend_mode_index(layer),
                "{mesh:?}"
            );
        }
        assert_eq!(color_blend_index(C::AddGlow), 17);
        assert_eq!(color_blend_index(C::LinearBurn), 18);
        assert_eq!(color_blend_index(C::LinearLight), 19);
        use celesta_plugin::MeshAlphaBlend as A;
        let alphas = [A::Over, A::Atop, A::Out, A::Conjoint, A::Disjoint];
        for (index, alpha) in alphas.into_iter().enumerate() {
            assert_eq!(alpha_blend_index(alpha), index as u32);
        }
    }

    #[test]
    fn refuses_groups_out_of_order_or_too_deep() {
        let model = grouped(vec![child_of(Some(1)), child_of(None)], &[]);
        assert_eq!(
            invalid_model(&model).as_deref(),
            Some("group 0's parent 1 is not an earlier group")
        );
        let chain = |depth: usize| {
            (0..depth)
                .map(|index| child_of(index.checked_sub(1)))
                .collect::<Vec<_>>()
        };
        assert_eq!(invalid_model(&grouped(chain(8), &[Some(7)])), None);
        assert_eq!(
            invalid_model(&grouped(chain(9), &[])).as_deref(),
            Some("group 8 is nested more than 8 deep")
        );
        assert_eq!(
            invalid_model(&grouped(chain(1), &[Some(3)])).as_deref(),
            Some("mesh 0 is in group 3, of 1")
        );
    }

    #[test]
    fn refuses_bad_mask_sources_and_thresholds() {
        let masked = |source: MaskSource| {
            let mut model = grouped(vec![child_of(None)], &[None, None]);
            model.meshes[1].mask = Some(MeshMask {
                sources: vec![source],
                inverted: false,
            });
            model
        };
        for threshold in [-0.1, 1.5, f32::NAN] {
            assert_eq!(
                invalid_model(&masked(source(MaskTarget::Mesh(0), Some(threshold)))).as_deref(),
                Some(format!("mask threshold {threshold} is not between 0 and 1").as_str()),
            );
        }
        for threshold in [0.0, 1.0] {
            assert_eq!(
                invalid_model(&masked(source(MaskTarget::Mesh(0), Some(threshold)))),
                None
            );
        }
        // A mesh's own mask keeps today's message.
        assert_eq!(
            invalid_model(&masked(source(MaskTarget::Mesh(5), None))).as_deref(),
            Some("mesh 1 is masked by mesh 5, of 2")
        );
        let mut model = grouped(vec![child_of(None)], &[None]);
        model.groups[0].mask = Some(MeshMask {
            sources: vec![source(MaskTarget::Mesh(5), None)],
            inverted: false,
        });
        assert_eq!(
            invalid_model(&model).as_deref(),
            Some("a mask source names mesh 5, of 1")
        );
        assert_eq!(
            invalid_model(&masked(source(MaskTarget::Group(4), None))).as_deref(),
            Some("a mask source names group 4, of 1")
        );
        let mut model = grouped(vec![child_of(None)], &[None]);
        model.groups[0].mask = Some(MeshMask {
            sources: vec![source(MaskTarget::Mesh(0), Some(2.0))],
            inverted: false,
        });
        assert_eq!(
            invalid_model(&model).as_deref(),
            Some("mask threshold 2 is not between 0 and 1")
        );
    }

    #[test]
    fn refuses_a_mesh_listed_twice() {
        let model = grouped(vec![], &[None, None]);
        assert_eq!(
            invalid_frame(&model, &order(&[0, 1, 0])).as_deref(),
            Some("frame lists mesh 0 twice")
        );
    }

    #[test]
    fn refuses_unknown_or_repeated_groups() {
        let model = grouped(vec![child_of(None)], &[Some(0)]);
        let with = |groups: Vec<GroupState>| MeshFrame {
            groups,
            ..order(&[0])
        };
        let group = |index| GroupState {
            index,
            ..GroupState::default()
        };
        assert_eq!(
            invalid_frame(&model, &with(vec![group(1)])).as_deref(),
            Some("frame lists group 1, of 1")
        );
        assert_eq!(
            invalid_frame(&model, &with(vec![group(0), group(0)])).as_deref(),
            Some("frame lists group 0 twice")
        );
        let mut bad = group(0);
        bad.opacity = f32::NAN;
        assert_eq!(
            invalid_frame(&model, &with(vec![bad])).as_deref(),
            Some("group 0's state is not finite")
        );
        assert_eq!(invalid_frame(&model, &with(vec![group(0)])), None);
    }

    #[test]
    fn group_members_must_be_drawn_together() {
        let model = grouped(vec![child_of(None)], &[Some(0), Some(0), None]);
        assert_eq!(
            invalid_frame(&model, &order(&[0, 2, 1])).as_deref(),
            Some("group 0's drawn meshes are not drawn together")
        );
        assert_eq!(invalid_frame(&model, &order(&[0, 1, 2])), None);
        assert_eq!(invalid_frame(&model, &order(&[2, 0, 1])), None);
        // A member that is not drawn (a mask-only mesh) may be anywhere.
        let mut frame = order(&[0, 2, 1]);
        frame.meshes[2].visible = false;
        assert_eq!(invalid_frame(&model, &frame), None);
        // A nested group's mesh between its parent's meshes.
        let nested = grouped(
            vec![child_of(None), child_of(Some(0))],
            &[Some(0), Some(1), Some(0), None],
        );
        assert_eq!(invalid_frame(&nested, &order(&[0, 1, 2, 3])), None);
        assert_eq!(
            invalid_frame(&nested, &order(&[0, 3, 1, 2])).as_deref(),
            Some("group 0's drawn meshes are not drawn together")
        );
    }

    #[test]
    fn mesh_uvs_must_be_finite() {
        let mut model = MeshModel {
            canvas: [64.0, 64.0],
            textures: vec![
                TextureSource::Rgba {
                    width: 1,
                    height: 1,
                    pixels: Arc::new(vec![255; 4]),
                }
                .into(),
            ],
            meshes: vec![MeshInfo {
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
                indices: vec![0, 1, 2],
                ..MeshInfo::default()
            }],
            groups: vec![],
        };
        assert_eq!(invalid_model(&model), None);
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            model.meshes[0].uvs[1][1] = value;
            assert_eq!(
                invalid_model(&model),
                Some("mesh 0's uvs are not finite at vertex 1".to_owned()),
                "{value}"
            );
        }
    }
}
