//! Plugin meshes' blends, groups, clear texture edges, and mask sources,
//! drawn from a fixed model and frame on a 64x64 canvas.

use super::*;
use celesta_plugin::{
    ContentFrame, ContentProvider, MaskMode, MaskSource, MaskTarget, MeshFrame, MeshInfo, MeshMask,
    MeshModel, MeshState, MeshTexture, ModelId, Opened, PluginError, TextureOutside, TextureSource,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Answers one model and one frame for plugin `fixed`.
struct Fixed {
    model: MeshModel,
    frame: MeshFrame,
}

impl ContentProvider for Fixed {
    fn open(
        &mut self,
        plugin: &str,
        _assets: &BTreeMap<String, PathBuf>,
    ) -> Result<Opened, PluginError> {
        if plugin != "fixed" {
            return Err(PluginError::UnknownPlugin(plugin.to_owned()));
        }
        Ok(Opened {
            model: ModelId(1),
            content: self.model.clone().into(),
            notices: vec![],
        })
    }

    fn frame(
        &mut self,
        _model: ModelId,
        _time: f64,
        _data: &serde_json::Value,
    ) -> Result<ContentFrame, PluginError> {
        Ok(self.frame.clone().into())
    }
}

const SIZE: f32 = 64.0;

/// `model` and `frame` drawn as a 64x64 layer on a transparent 64x64 scene,
/// read back premultiplied; `None` without a GPU.
fn draw(model: MeshModel, frame: MeshFrame) -> Option<Result<GpuFrame, GpuRenderError>> {
    let mut renderer = renderer(GpuRenderOptions {
        background: Color::rgba(0, 0, 0, 0),
        ..GpuRenderOptions::default()
    })?;
    renderer.renderer = renderer
        .renderer
        .with_content_provider(Fixed { model, frame });
    let mut scene = empty_scene(64, 64);
    scene.layers.push(Layer {
        id: "fixed".into(),
        transform: EvaluatedTransform {
            anchor: Point { x: 0.0, y: 0.0 },
            ..EvaluatedTransform::default()
        },
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        effects: Default::default(),
        content: LayerContent::Plugin {
            plugin: "fixed".into(),
            assets: BTreeMap::new(),
            time: 0.0,
            data: serde_json::Value::Null,
        },
    });
    Some(renderer.render(&scene))
}

fn pixel(frame: &GpuFrame, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * frame.width + x) * 4) as usize;
    frame.pixels[offset..offset + 4].try_into().unwrap()
}

fn near(actual: [u8; 4], expected: [u8; 4], tolerance: u8) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(a, e)| a.abs_diff(e) <= tolerance)
}

/// A texture of `width` x `height` texels, straight alpha, from `texel`.
fn texture(width: u32, height: u32, texel: impl Fn(u32, u32) -> [u8; 4]) -> MeshTexture {
    let pixels = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| texel(x, y))
        .collect();
    TextureSource::Rgba {
        width,
        height,
        pixels: Arc::new(pixels),
    }
    .into()
}

fn white(width: u32, height: u32) -> MeshTexture {
    texture(width, height, |_, _| [255; 4])
}

/// A quad mesh on `texture` whose texture coordinates run `u0..u1` left to
/// right and `v0..v1` top to bottom (in the image's rows, top first).
fn quad(texture: usize, [u0, v0, u1, v1]: [f32; 4]) -> MeshInfo {
    MeshInfo {
        texture,
        double_sided: true,
        // Plugins count `v` up from the bottom row.
        uvs: vec![
            [u0, 1.0 - v0],
            [u1, 1.0 - v0],
            [u1, 1.0 - v1],
            [u0, 1.0 - v1],
        ],
        indices: vec![0, 2, 1, 0, 3, 2],
        ..MeshInfo::default()
    }
}

/// The state of a quad with corners `corners` (top-left, top-right,
/// bottom-right, bottom-left), multiplied by `color`.
fn at(index: usize, corners: [[f32; 2]; 4], color: [f32; 3], opacity: f32) -> MeshState {
    MeshState {
        index,
        visible: true,
        opacity,
        multiply: color,
        screen: [0.0; 3],
        positions: corners.to_vec(),
    }
}

/// An axis-aligned rectangle's corners.
fn rect(left: f32, top: f32, right: f32, bottom: f32) -> [[f32; 2]; 4] {
    [[left, top], [right, top], [right, bottom], [left, bottom]]
}

/// A square of side `side` centered on the canvas, turned by `degrees`.
fn turned(side: f32, degrees: f32) -> [[f32; 2]; 4] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let half = side / 2.0;
    [[-half, -half], [half, -half], [half, half], [-half, half]].map(|[x, y]| {
        [
            SIZE / 2.0 + x * cos - y * sin,
            SIZE / 2.0 + x * sin + y * cos,
        ]
    })
}

fn model(textures: Vec<MeshTexture>, meshes: Vec<MeshInfo>) -> MeshModel {
    MeshModel {
        canvas: [SIZE, SIZE],
        textures,
        meshes,
        groups: vec![],
    }
}

fn frame(meshes: Vec<MeshState>) -> MeshFrame {
    MeshFrame {
        meshes,
        groups: vec![],
    }
}

fn clear(mut texture: MeshTexture) -> MeshTexture {
    texture.outside = TextureOutside::Clear;
    texture
}

#[test]
fn clear_textures_are_transparent_past_their_edges() {
    let past = [-0.5, -0.5, 1.5, 1.5];
    let full = frame(vec![at(0, rect(0.0, 0.0, SIZE, SIZE), [1.0; 3], 1.0)]);
    let Some(drawn) = draw(
        model(vec![clear(white(4, 4))], vec![quad(0, past)]),
        full.clone(),
    ) else {
        return;
    };
    let drawn = drawn.unwrap();
    for x in [2, 61] {
        assert_eq!(pixel(&drawn, x, 32), [0, 0, 0, 0], "x {x}");
    }
    assert_eq!(pixel(&drawn, 32, 32), [255; 4]);
    let edge = draw(model(vec![white(4, 4)], vec![quad(0, past)]), full)
        .unwrap()
        .unwrap();
    assert_eq!(pixel(&edge, 2, 32), [255; 4]);
}

#[test]
fn clear_edges_do_not_widen_when_rotated() {
    // The texture's square is 32 pixels a side (16 texels, 2 pixels each)
    // inside a 48-pixel quad, turned 45°.
    let past = [-0.25, -0.25, 1.25, 1.25];
    let Some(drawn) = draw(
        model(vec![clear(white(16, 16))], vec![quad(0, past)]),
        frame(vec![at(0, turned(48.0, 45.0), [1.0; 3], 1.0)]),
    ) else {
        return;
    };
    let drawn = drawn.unwrap();
    let (sin, cos) = (-45f32).to_radians().sin_cos();
    for y in 0..64 {
        for x in 0..64 {
            let (dx, dy) = (x as f32 + 0.5 - 32.0, y as f32 + 0.5 - 32.0);
            let (rx, ry) = (dx * cos - dy * sin, dx * sin + dy * cos);
            let outside = rx.abs().max(ry.abs()) - 16.0;
            if outside > 1.5 {
                let alpha = pixel(&drawn, x, y)[3];
                assert!(alpha <= 2, "({x}, {y}) is {outside} px outside: {alpha}");
            }
        }
    }
}

#[test]
fn clear_edges_fade_within_a_texel_when_minified() {
    // 64 texels over 8 pixels: the texture's square is 28..36.
    let past = [-0.5, -0.5, 1.5, 1.5];
    let Some(drawn) = draw(
        model(vec![clear(white(64, 64))], vec![quad(0, past)]),
        frame(vec![at(0, rect(24.0, 24.0, 40.0, 40.0), [1.0; 3], 1.0)]),
    ) else {
        return;
    };
    let drawn = drawn.unwrap();
    for (x, y) in [(25, 32), (38, 32), (32, 25), (32, 38)] {
        assert!(
            pixel(&drawn, x, y)[3] <= 2,
            "({x}, {y}): {:?}",
            pixel(&drawn, x, y)
        );
    }
    assert_eq!(pixel(&drawn, 32, 32)[3], 255);
}

/// A hidden mask source over `left..right` (full height) on texture 0.
fn source_at(index: usize, left: f32, right: f32) -> MeshState {
    MeshState {
        visible: false,
        ..at(index, rect(left, 0.0, right, SIZE), [1.0; 3], 1.0)
    }
}

fn masked_by(sources: Vec<MaskSource>) -> MeshInfo {
    MeshInfo {
        mask: Some(MeshMask {
            sources,
            inverted: false,
        }),
        ..quad(0, [0.0, 0.0, 1.0, 1.0])
    }
}

fn source(mesh: usize, mode: MaskMode, threshold: Option<f32>) -> MaskSource {
    MaskSource {
        target: MaskTarget::Mesh(mesh),
        mode,
        threshold,
    }
}

#[test]
fn masks_and_dodges_apply_in_order() {
    let full = [0.0, 0.0, 1.0, 1.0];
    let meshes = vec![
        quad(0, full),
        quad(0, full),
        quad(0, full),
        masked_by(vec![
            source(0, MaskMode::Mask, None),
            source(1, MaskMode::Dodge, None),
            source(2, MaskMode::Mask, None),
        ]),
    ];
    let states = vec![
        source_at(0, 0.0, 32.0),
        source_at(1, 0.0, 16.0),
        source_at(2, 48.0, 64.0),
        at(3, rect(0.0, 0.0, SIZE, SIZE), [0.0, 1.0, 0.0], 1.0),
    ];
    let Some(drawn) = draw(model(vec![white(2, 2)], meshes), frame(states)) else {
        return;
    };
    let drawn = drawn.unwrap();
    let green = [0, 255, 0, 255];
    for (x, expected) in [(8, [0; 4]), (24, green), (40, [0; 4]), (56, green)] {
        assert!(
            near(pixel(&drawn, x, 32), expected, 2),
            "x {x}: {:?}",
            pixel(&drawn, x, 32)
        );
    }
}

#[test]
fn mask_thresholds_cut_hard() {
    // The source's alpha is 100/255 on its left texel, 200/255 on its right.
    let halves = texture(2, 1, |x, _| [255, 255, 255, if x == 0 { 100 } else { 200 }]);
    let cases: [(Option<f32>, [u8; 2]); 4] = [
        (Some(0.5), [0, 255]),
        (None, [100, 200]),
        (Some(0.0), [255, 255]),
        (Some(1.0), [0, 0]),
    ];
    for (threshold, [left, right]) in cases {
        let meshes = vec![
            quad(1, [0.0, 0.0, 1.0, 1.0]),
            MeshInfo {
                texture: 0,
                ..masked_by(vec![source(0, MaskMode::Mask, threshold)])
            },
        ];
        let states = vec![
            source_at(0, 0.0, SIZE),
            at(1, rect(0.0, 0.0, SIZE, SIZE), [0.0, 1.0, 0.0], 1.0),
        ];
        let Some(drawn) = draw(
            model(vec![white(2, 2), halves.clone()], meshes),
            frame(states),
        ) else {
            return;
        };
        let drawn = drawn.unwrap();
        for (x, coverage) in [(4, left), (60, right)] {
            let expected = [0, coverage, 0, coverage];
            assert!(
                near(pixel(&drawn, x, 32), expected, 3),
                "threshold {threshold:?}, x {x}: {:?}",
                pixel(&drawn, x, 32)
            );
        }
    }
}
