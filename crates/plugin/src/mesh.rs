//! What a content plugin draws: textured triangle meshes in canvas pixels,
//! blended by color and alpha blends, optionally in offscreen groups.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

/// A model's fixed part, sent once when its assets are opened.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshModel {
    /// The layer's size in pixels; mesh positions are in this space.
    pub canvas: [f32; 2],
    pub textures: Vec<MeshTexture>,
    pub meshes: Vec<MeshInfo>,
    /// Offscreen groups, each drawn onto a canvas of its own and composited
    /// as one. A group's parent comes before it.
    pub groups: Vec<MeshGroup>,
}

/// A texture's pixels, straight alpha. Celesta premultiplies them and
/// builds mipmaps.
#[derive(Clone, Debug, PartialEq)]
pub enum TextureSource {
    /// An image file Celesta decodes.
    Path(PathBuf),
    Rgba {
        width: u32,
        height: u32,
        pixels: Arc<Vec<u8>>,
    },
}

/// A mesh texture and how it is sampled outside [0, 1].
#[derive(Clone, Debug, PartialEq)]
pub struct MeshTexture {
    pub source: TextureSource,
    pub outside: TextureOutside,
}

impl From<TextureSource> for MeshTexture {
    fn from(source: TextureSource) -> Self {
        Self {
            source,
            outside: TextureOutside::Edge,
        }
    }
}

/// What a texture reads as outside [0, 1].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextureOutside {
    /// Its edge texels, stretched outwards.
    #[default]
    Edge,
    /// Transparent, as a clear border.
    Clear,
}

/// What color the overlap of a source and its backdrop takes: the W3C
/// Compositing and Blending modes, plus `AddGlow` (`Cs + Cb`, not clamped
/// before compositing), `LinearBurn` (`max(Cs + Cb − 1, 0)`), and
/// `LinearLight` (`clamp(Cb + 2·Cs − 1, 0, 1)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MeshColorBlend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    /// `min(Cs + Cb, 1)`.
    Add,
    AddGlow,
    LinearBurn,
    LinearLight,
}

/// How much of the source, the backdrop, and their overlap remain: the
/// Porter-Duff source-over, source-atop, and destination-out, and the
/// conjoint and disjoint overs of `NV_blend_equation_advanced`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MeshAlphaBlend {
    #[default]
    Over,
    Atop,
    Out,
    Conjoint,
    Disjoint,
}

/// How a mesh, or a group's canvas, composites onto what is drawn below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeshBlend {
    /// `X·B(Cs, Cb) + Y·Cs + Z·Cb`: `color` is `B`, `alpha` gives the
    /// weights.
    Blend {
        color: MeshColorBlend,
        alpha: MeshAlphaBlend,
    },
    /// Adds premultiplied color; the canvas's alpha stays.
    Additive,
    /// `dst·src + dst·(1 − a)`; the canvas's alpha stays.
    Multiplicative,
}

impl MeshBlend {
    /// Source-over: what a mesh does unless it says otherwise.
    pub const NORMAL: Self = Self::Blend {
        color: MeshColorBlend::Normal,
        alpha: MeshAlphaBlend::Over,
    };
}

impl Default for MeshBlend {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// Whether a mask source adds to the mask or takes away from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MaskMode {
    #[default]
    Mask,
    Dodge,
}

/// What a mask source is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MaskTarget {
    Mesh(usize),
    /// A group's composited canvas. Not drawn yet: a model with one is
    /// refused when drawn.
    Group(usize),
}

/// One source of a mask: its texture alpha, or, with a threshold, 1 where
/// that alpha is greater than the threshold and 0 elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskSource {
    pub target: MaskTarget,
    pub mode: MaskMode,
    pub threshold: Option<f32>,
}

/// Clips a mesh or a group. Coverage starts at 0 if any source masks, else
/// at 1; each source in order raises it toward 1 by its alpha (masking) or
/// lowers it toward 0 (dodging); `inverted` takes one minus the result. The
/// sources' own visibility, opacity, and colors do not matter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshMask {
    pub sources: Vec<MaskSource>,
    pub inverted: bool,
}

impl MeshMask {
    /// The union of `meshes`' alpha, or everywhere else when `inverted`.
    pub fn meshes(meshes: Vec<usize>, inverted: bool) -> Self {
        Self {
            sources: meshes
                .into_iter()
                .map(|mesh| MaskSource {
                    target: MaskTarget::Mesh(mesh),
                    mode: MaskMode::Mask,
                    threshold: None,
                })
                .collect(),
            inverted,
        }
    }
}

/// What does not change for a mesh while the model animates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshInfo {
    pub texture: usize,
    pub blend: MeshBlend,
    /// Back faces are drawn too. A triangle faces front when its vertices
    /// turn counter-clockwise as seen on the canvas: top-left, bottom-left,
    /// bottom-right.
    pub double_sided: bool,
    pub mask: Option<MeshMask>,
    /// The group it is drawn in, or none for the layer's canvas.
    pub group: Option<usize>,
    /// Texture coordinates, `v` counting up from the bottom row, each
    /// finite.
    pub uvs: Vec<[f32; 2]>,
    /// Triangles, three vertex indices each.
    pub indices: Vec<u32>,
}

/// An offscreen group: its members draw onto a canvas of their own, which
/// then composites onto its parent's (or the layer's) through its blend,
/// colors, opacity, and mask.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshGroup {
    /// The group it is in; it comes before this one.
    pub parent: Option<usize>,
    pub blend: MeshBlend,
    pub mask: Option<MeshMask>,
}

/// A model at one moment: every mesh, in drawing order, and the groups'
/// states.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshFrame {
    pub meshes: Vec<MeshState>,
    /// Groups not listed are visible at opacity 1 with no colors.
    pub groups: Vec<GroupState>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshState {
    /// Which `MeshModel::meshes` entry this is.
    pub index: usize,
    /// A hidden mesh is not drawn but still masks others.
    pub visible: bool,
    pub opacity: f32,
    /// Multiplies the texture's color.
    pub multiply: [f32; 3],
    /// Screens over it, after `multiply`.
    pub screen: [f32; 3],
    /// One per vertex, in canvas pixels, y down.
    pub positions: Vec<[f32; 2]>,
}

/// A group at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupState {
    /// Which `MeshModel::groups` entry this is.
    pub index: usize,
    /// A hidden group draws nothing; its meshes still mask others.
    pub visible: bool,
    pub opacity: f32,
    /// Multiplies the group canvas's color.
    pub multiply: [f32; 3],
    /// Screens over it, after `multiply`.
    pub screen: [f32; 3],
}

impl Default for GroupState {
    fn default() -> Self {
        Self {
            index: 0,
            visible: true,
            opacity: 1.0,
            multiply: [1.0; 3],
            screen: [0.0; 3],
        }
    }
}
