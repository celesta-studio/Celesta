//! Plugin meshes' blends, groups, clear texture edges, and mask sources,
//! drawn from a fixed model and frame on a 64x64 canvas.

use super::*;
use celesta_plugin::{
    ContentFrame, ContentProvider, GroupState, MaskMode, MaskSource, MaskTarget, MeshAlphaBlend,
    MeshBlend, MeshColorBlend, MeshFrame, MeshGroup, MeshInfo, MeshMask, MeshModel, MeshState,
    MeshTexture, ModelId, Opened, PluginError, TextureOutside, TextureSource,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// `B(Cb, Cs)` for `color`, on straight colors.
fn color_blend(color: MeshColorBlend, backdrop: [f32; 3], source: [f32; 3]) -> [f32; 3] {
    use MeshColorBlend as C;
    let layer = match color {
        C::Normal => BlendMode::Normal,
        C::Multiply => BlendMode::Multiply,
        C::Screen => BlendMode::Screen,
        C::Overlay => BlendMode::Overlay,
        C::Darken => BlendMode::Darken,
        C::Lighten => BlendMode::Lighten,
        C::ColorDodge => BlendMode::ColorDodge,
        C::ColorBurn => BlendMode::ColorBurn,
        C::HardLight => BlendMode::HardLight,
        C::SoftLight => BlendMode::SoftLight,
        C::Difference => BlendMode::Difference,
        C::Exclusion => BlendMode::Exclusion,
        C::Hue => BlendMode::Hue,
        C::Saturation => BlendMode::Saturation,
        C::Color => BlendMode::Color,
        C::Luminosity => BlendMode::Luminosity,
        C::Add => BlendMode::Add,
        C::AddGlow => return [0, 1, 2].map(|i| source[i] + backdrop[i]),
        C::LinearBurn => return [0, 1, 2].map(|i| (source[i] + backdrop[i] - 1.0).max(0.0)),
        C::LinearLight => {
            return [0, 1, 2].map(|i| (backdrop[i] + 2.0 * source[i] - 1.0).clamp(0.0, 1.0));
        }
    };
    layer
        .blend(backdrop.map(f64::from), source.map(f64::from))
        .map(|channel| channel as f32)
}

/// The spec's formula on premultiplied `src` over premultiplied `dst`.
fn formula(color: MeshColorBlend, alpha: MeshAlphaBlend, src: [f32; 4], dst: [f32; 4]) -> [f32; 4] {
    let (a_s, a_b) = (src[3], dst[3]);
    if a_s <= 0.0 {
        return dst;
    }
    let straight = |c: [f32; 4]| {
        if c[3] > 0.0 {
            [0, 1, 2].map(|i| (c[i] / c[3]).clamp(0.0, 1.0))
        } else {
            [0.0; 3]
        }
    };
    let (cs, cb) = (straight(src), straight(dst));
    let b = color_blend(color, cb, cs);
    let (x, y, z) = match alpha {
        MeshAlphaBlend::Over => (a_s * a_b, a_s * (1.0 - a_b), a_b * (1.0 - a_s)),
        MeshAlphaBlend::Atop => (a_s * a_b, 0.0, a_b * (1.0 - a_s)),
        MeshAlphaBlend::Out => (0.0, 0.0, a_b * (1.0 - a_s)),
        MeshAlphaBlend::Conjoint => (a_s.min(a_b), (a_s - a_b).max(0.0), (a_b - a_s).max(0.0)),
        MeshAlphaBlend::Disjoint => (
            (a_s + a_b - 1.0).max(0.0),
            a_s.min(1.0 - a_b),
            a_b.min(1.0 - a_s),
        ),
    };
    let rgb = [0, 1, 2].map(|i| (x * b[i] + y * cs[i] + z * cb[i]).clamp(0.0, 1.0));
    [rgb[0], rgb[1], rgb[2], (x + y + z).clamp(0.0, 1.0)]
}

fn to_bytes(color: [f32; 4]) -> [u8; 4] {
    color.map(|channel| (channel * 255.0).round() as u8)
}

/// A left and a right pixel.
type Sides = [[u8; 4]; 2];

/// A backdrop of `[0.25, 0.5, 0.75]` at opacity 0.5 over the left half, none
/// on the right, then a full quad of `[0.5, 0.5, 0.5]` at opacity 0.75
/// blended by `blend`: the left and right pixels, and what `formula` gives
/// for `color`, `alpha`.
fn over_backdrop(
    blend: MeshBlend,
    color: MeshColorBlend,
    alpha: MeshAlphaBlend,
) -> Option<(Sides, Sides)> {
    let full = [0.0, 0.0, 1.0, 1.0];
    let meshes = vec![
        quad(0, full),
        MeshInfo {
            blend,
            ..quad(0, full)
        },
    ];
    let states = vec![
        at(0, rect(0.0, 0.0, 32.0, SIZE), [0.25, 0.5, 0.75], 0.5),
        at(1, rect(0.0, 0.0, SIZE, SIZE), [0.5; 3], 0.75),
    ];
    let drawn = draw(model(vec![white(2, 2)], meshes), frame(states))?.unwrap();
    let src = [0.375, 0.375, 0.375, 0.75];
    let backdrop = [0.125, 0.25, 0.375, 0.5];
    let expected = [
        to_bytes(formula(color, alpha, src, backdrop)),
        to_bytes(formula(color, alpha, src, [0.0; 4])),
    ];
    Some(([pixel(&drawn, 16, 32), pixel(&drawn, 48, 32)], expected))
}

#[test]
fn fixed_equivalents_match_the_formulas() {
    use MeshAlphaBlend as A;
    use MeshColorBlend as C;
    let blend = |color, alpha| MeshBlend::Blend { color, alpha };
    let cases = [
        (blend(C::Normal, A::Over), C::Normal, A::Over),
        (blend(C::Screen, A::Over), C::Screen, A::Over),
        (blend(C::Exclusion, A::Over), C::Exclusion, A::Over),
        (blend(C::Normal, A::Atop), C::Normal, A::Atop),
        (blend(C::Screen, A::Atop), C::Screen, A::Atop),
        (blend(C::Multiply, A::Out), C::Multiply, A::Out),
        (blend(C::AddGlow, A::Over), C::AddGlow, A::Over),
        (MeshBlend::Multiplicative, C::Multiply, A::Atop),
    ];
    for (mesh_blend, color, alpha) in cases {
        let Some((actual, expected)) = over_backdrop(mesh_blend, color, alpha) else {
            return;
        };
        for side in 0..2 {
            assert!(
                near(actual[side], expected[side], 2),
                "{mesh_blend:?} side {side}: {:?}, expected {:?}",
                actual[side],
                expected[side]
            );
        }
    }
}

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
        _space: Option<&celesta_plugin::SpaceInputs>,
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

#[test]
fn color_blends_match_the_formulas() {
    use MeshColorBlend as C;
    let colors = [
        C::Normal,
        C::Multiply,
        C::Screen,
        C::Overlay,
        C::Darken,
        C::Lighten,
        C::ColorDodge,
        C::ColorBurn,
        C::HardLight,
        C::SoftLight,
        C::Difference,
        C::Exclusion,
        C::Hue,
        C::Saturation,
        C::Color,
        C::Luminosity,
        C::Add,
        C::AddGlow,
        C::LinearBurn,
        C::LinearLight,
    ];
    for color in colors {
        let alpha = MeshAlphaBlend::Over;
        let blend = MeshBlend::Blend { color, alpha };
        let Some((actual, expected)) = over_backdrop(blend, color, alpha) else {
            return;
        };
        for side in 0..2 {
            assert!(
                near(actual[side], expected[side], 2),
                "{color:?} side {side}: {:?}, expected {:?}",
                actual[side],
                expected[side]
            );
        }
    }
}

#[test]
fn alpha_blends_match_the_table() {
    use MeshAlphaBlend as A;
    use MeshColorBlend as C;
    for (color, alpha) in [
        (C::Multiply, A::Conjoint),
        (C::Multiply, A::Disjoint),
        (C::Overlay, A::Atop),
    ] {
        let blend = MeshBlend::Blend { color, alpha };
        let Some((actual, expected)) = over_backdrop(blend, color, alpha) else {
            return;
        };
        for side in 0..2 {
            assert!(
                near(actual[side], expected[side], 2),
                "{color:?} {alpha:?} side {side}: {:?}, expected {:?}",
                actual[side],
                expected[side]
            );
        }
    }
}

#[test]
fn fixed_and_formula_paths_agree() {
    use MeshAlphaBlend as A;
    use MeshColorBlend as C;
    for (color, alpha) in [
        (C::Screen, A::Over),
        (C::Normal, A::Atop),
        (C::AddGlow, A::Over),
    ] {
        let blend = MeshBlend::Blend { color, alpha };
        let Some((fixed, _)) = over_backdrop(blend, color, alpha) else {
            return;
        };
        crate::mesh::FORCE_FORMULA.with(|force| force.set(true));
        let formula = over_backdrop(blend, color, alpha);
        crate::mesh::FORCE_FORMULA.with(|force| force.set(false));
        let (formula, _) = formula.unwrap();
        for side in 0..2 {
            assert!(
                near(fixed[side], formula[side], 1),
                "{color:?} {alpha:?} side {side}: fixed {:?}, formula {:?}",
                fixed[side],
                formula[side]
            );
        }
    }
}

#[test]
fn color_without_alpha_is_clamped_under_a_formula_mesh() {
    // Mesh 0 adds red to the clear canvas (color, no alpha); mesh 1 overlays
    // with a texture clear on its left and opaque on its right, at 0.5; mesh
    // 2 draws gray at 0.5 over all, which shows what is below it.
    let full = [0.0, 0.0, 1.0, 1.0];
    let halves = texture(2, 1, |x, _| [255, 255, 255, if x == 0 { 0 } else { 255 }]);
    let meshes = vec![
        MeshInfo {
            blend: MeshBlend::Additive,
            ..quad(0, full)
        },
        MeshInfo {
            blend: MeshBlend::Blend {
                color: MeshColorBlend::Overlay,
                alpha: MeshAlphaBlend::Over,
            },
            ..quad(1, full)
        },
        quad(0, full),
    ];
    let whole = rect(0.0, 0.0, SIZE, SIZE);
    let states = vec![
        at(0, whole, [1.0, 0.0, 0.0], 1.0),
        at(1, whole, [0.5, 0.25, 0.75], 0.5),
        at(2, whole, [0.5; 3], 0.5),
    ];
    let Some(drawn) = draw(model(vec![white(2, 2), halves], meshes), frame(states)) else {
        return;
    };
    let drawn = drawn.unwrap();
    let gray = [0.25, 0.25, 0.25, 0.5];
    let over = |below: [f32; 4]| formula(MeshColorBlend::Normal, MeshAlphaBlend::Over, gray, below);
    // Left: the red, kept under the clear texels, shows through the gray:
    // 0.25 + 1·0.5 on the canvas, which the layer's composite clamps to its
    // alpha (0.5). Without the red it would be 0.25.
    let left = [0.5, 0.25, 0.25, 0.5];
    assert!(
        near(pixel(&drawn, 4, 32), to_bytes(left), 2),
        "{:?}",
        pixel(&drawn, 4, 32)
    );
    // Right: the overlay over a backdrop whose alpha is 0 reads it as black.
    let overlaid = formula(
        MeshColorBlend::Overlay,
        MeshAlphaBlend::Over,
        [0.25, 0.125, 0.375, 0.5],
        [1.0, 0.0, 0.0, 0.0],
    );
    let right = to_bytes(over(overlaid));
    assert!(
        near(pixel(&drawn, 60, 32), right, 2),
        "{:?} vs {right:?}",
        pixel(&drawn, 60, 32)
    );
}

#[test]
fn formula_meshes_off_the_canvas_draw_nothing() {
    let full = [0.0, 0.0, 1.0, 1.0];
    let soft = MeshBlend::Blend {
        color: MeshColorBlend::SoftLight,
        alpha: MeshAlphaBlend::Over,
    };
    let meshes = vec![
        MeshInfo {
            blend: soft,
            ..quad(0, full)
        },
        MeshInfo {
            blend: soft,
            ..quad(0, full)
        },
    ];
    let states = vec![
        at(0, rect(-200.0, 0.0, -100.0, SIZE), [1.0; 3], 1.0),
        at(1, rect(48.0, 0.0, 96.0, SIZE), [0.5; 3], 0.5),
    ];
    let Some(drawn) = draw(model(vec![white(2, 2)], meshes), frame(states)) else {
        return;
    };
    let drawn = drawn.unwrap();
    assert_eq!(pixel(&drawn, 8, 32), [0; 4]);
    let expected = to_bytes(formula(
        MeshColorBlend::SoftLight,
        MeshAlphaBlend::Over,
        [0.25, 0.25, 0.25, 0.5],
        [0.0; 4],
    ));
    assert!(
        near(pixel(&drawn, 56, 32), expected, 2),
        "{:?}",
        pixel(&drawn, 56, 32)
    );
}

#[test]
fn canvases_are_reused_across_frames() {
    let full = [0.0, 0.0, 1.0, 1.0];
    let meshes = vec![MeshInfo {
        blend: MeshBlend::Blend {
            color: MeshColorBlend::Overlay,
            alpha: MeshAlphaBlend::Over,
        },
        ..quad(0, full)
    }];
    let states = vec![at(0, rect(0.0, 0.0, SIZE, SIZE), [0.5; 3], 0.5)];
    let Some(mut renderer) = renderer(GpuRenderOptions {
        background: Color::rgba(0, 0, 0, 0),
        ..GpuRenderOptions::default()
    }) else {
        return;
    };
    renderer.renderer = renderer.renderer.with_content_provider(Fixed {
        model: model(vec![white(2, 2)], meshes),
        frame: frame(states),
    });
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
    let before = crate::mesh::CANVAS_ALLOCATIONS.with(|count| count.get());
    renderer.render(&scene).unwrap();
    renderer.render(&scene).unwrap();
    let after = crate::mesh::CANVAS_ALLOCATIONS.with(|count| count.get());
    assert_eq!(after - before, 1, "the backdrop is allocated once");
}

/// A quad on texture 0 (white) in `group`.
fn member(group: usize) -> MeshInfo {
    MeshInfo {
        group: Some(group),
        ..quad(0, [0.0, 0.0, 1.0, 1.0])
    }
}

fn grouped(groups: Vec<MeshGroup>, meshes: Vec<MeshInfo>) -> MeshModel {
    MeshModel {
        groups,
        ..model(vec![white(2, 2)], meshes)
    }
}

fn with_groups(meshes: Vec<MeshState>, groups: Vec<GroupState>) -> MeshFrame {
    MeshFrame { meshes, groups }
}

fn group_state(index: usize, opacity: f32) -> GroupState {
    GroupState {
        index,
        opacity,
        ..GroupState::default()
    }
}

fn expect_pixels(drawn: &GpuFrame, expected: &[(u32, [u8; 4])]) {
    for (x, color) in expected {
        assert!(
            near(pixel(drawn, *x, 32), *color, 2),
            "x {x}: {:?}, expected {color:?}",
            pixel(drawn, *x, 32)
        );
    }
}

#[test]
fn group_opacity_applies_to_the_group_as_one() {
    let states = vec![
        at(0, rect(0.0, 0.0, 40.0, SIZE), [1.0, 0.0, 0.0], 1.0),
        at(1, rect(24.0, 0.0, SIZE, SIZE), [0.0, 1.0, 0.0], 1.0),
    ];
    let Some(drawn) = draw(
        grouped(vec![MeshGroup::default()], vec![member(0), member(0)]),
        with_groups(states, vec![group_state(0, 0.5)]),
    ) else {
        return;
    };
    // The overlap is the group's green at 0.5, not green over half red.
    expect_pixels(
        &drawn.unwrap(),
        &[
            (8, [128, 0, 0, 128]),
            (32, [0, 128, 0, 128]),
            (56, [0, 128, 0, 128]),
        ],
    );
}

#[test]
fn nested_groups_composite_inside_out() {
    let groups = vec![
        MeshGroup::default(),
        MeshGroup {
            parent: Some(0),
            blend: MeshBlend::Multiplicative,
            mask: None,
        },
    ];
    let whole = rect(0.0, 0.0, SIZE, SIZE);
    let states = vec![
        at(0, whole, [0.5; 3], 1.0),
        at(1, whole, [0.5, 1.0, 1.0], 1.0),
    ];
    let Some(drawn) = draw(
        grouped(groups, vec![member(0), member(1)]),
        with_groups(states, vec![group_state(0, 0.5)]),
    ) else {
        return;
    };
    // Group 1 multiplies group 0's gray by [0.5, 1, 1]; group 0 is at 0.5.
    expect_pixels(&drawn.unwrap(), &[(32, [32, 64, 64, 128])]);
}

#[test]
fn a_group_is_clipped_by_its_mask() {
    let groups = vec![MeshGroup {
        mask: Some(MeshMask::meshes(vec![0], false)),
        ..MeshGroup::default()
    }];
    let states = vec![
        source_at(0, 0.0, 32.0),
        at(1, rect(0.0, 0.0, SIZE, SIZE), [0.0, 1.0, 0.0], 1.0),
    ];
    let Some(drawn) = draw(
        grouped(groups, vec![quad(0, [0.0, 0.0, 1.0, 1.0]), member(0)]),
        with_groups(states, vec![]),
    ) else {
        return;
    };
    expect_pixels(&drawn.unwrap(), &[(16, [0, 255, 0, 255]), (48, [0; 4])]);
}

#[test]
fn group_colors_tint_the_group() {
    let states = vec![at(0, rect(0.0, 0.0, SIZE, SIZE), [1.0; 3], 1.0)];
    let tint = GroupState {
        multiply: [1.0, 0.0, 0.0],
        screen: [0.0, 0.0, 1.0],
        ..GroupState::default()
    };
    let Some(drawn) = draw(
        grouped(vec![MeshGroup::default()], vec![member(0)]),
        with_groups(states, vec![tint]),
    ) else {
        return;
    };
    expect_pixels(&drawn.unwrap(), &[(32, [255, 0, 255, 255])]);
}

#[test]
fn a_hidden_group_draws_nothing_but_its_members_still_mask() {
    let meshes = vec![
        member(0),
        MeshInfo {
            mask: Some(MeshMask::meshes(vec![0], false)),
            ..quad(0, [0.0, 0.0, 1.0, 1.0])
        },
    ];
    let states = vec![
        at(0, rect(0.0, 0.0, 32.0, SIZE), [1.0; 3], 1.0),
        at(1, rect(0.0, 0.0, SIZE, SIZE), [0.0, 1.0, 0.0], 0.5),
    ];
    let hidden = GroupState {
        visible: false,
        ..GroupState::default()
    };
    let Some(drawn) = draw(
        grouped(vec![MeshGroup::default()], meshes),
        with_groups(states, vec![hidden]),
    ) else {
        return;
    };
    // Green at 0.5 where the hidden member is, with no white under it.
    expect_pixels(&drawn.unwrap(), &[(16, [0, 128, 0, 128]), (48, [0; 4])]);
}

#[test]
fn a_group_blend_reads_the_canvas_below() {
    let overlay = MeshBlend::Blend {
        color: MeshColorBlend::Overlay,
        alpha: MeshAlphaBlend::Over,
    };
    let groups = vec![MeshGroup {
        blend: overlay,
        ..MeshGroup::default()
    }];
    let states = vec![
        at(0, rect(0.0, 0.0, 32.0, SIZE), [0.25, 0.5, 0.75], 0.5),
        at(1, rect(0.0, 0.0, SIZE, SIZE), [0.5; 3], 0.75),
    ];
    let Some(drawn) = draw(
        grouped(groups, vec![quad(0, [0.0, 0.0, 1.0, 1.0]), member(0)]),
        with_groups(states, vec![]),
    ) else {
        return;
    };
    let src = [0.375, 0.375, 0.375, 0.75];
    let below = [0.125, 0.25, 0.375, 0.5];
    let over = |dst| {
        to_bytes(formula(
            MeshColorBlend::Overlay,
            MeshAlphaBlend::Over,
            src,
            dst,
        ))
    };
    expect_pixels(&drawn.unwrap(), &[(16, over(below)), (48, over([0.0; 4]))]);
}

#[test]
fn group_canvases_are_bounded_to_their_members() {
    let states = vec![at(0, rect(0.0, 0.0, 16.0, 16.0), [1.0; 3], 1.0)];
    crate::mesh::LARGEST_GROUP_CANVAS.with(|largest| largest.set(0));
    let Some(drawn) = draw(
        grouped(vec![MeshGroup::default()], vec![member(0)]),
        with_groups(states, vec![]),
    ) else {
        return;
    };
    drawn.unwrap();
    let largest = crate::mesh::LARGEST_GROUP_CANVAS.with(|largest| largest.get());
    assert!(largest > 0, "a group canvas was used");
    assert!(largest <= 64 * 16, "{largest} texels");
}

/// Answers `frames[time]` for plugin `fixed`'s one model.
struct Frames {
    model: MeshModel,
    frames: Vec<MeshFrame>,
}

impl ContentProvider for Frames {
    fn open(
        &mut self,
        plugin: &str,
        _assets: &BTreeMap<String, PathBuf>,
    ) -> Result<Opened, PluginError> {
        Fixed {
            model: self.model.clone(),
            frame: MeshFrame::default(),
        }
        .open(plugin, _assets)
    }

    fn frame(
        &mut self,
        _model: ModelId,
        time: f64,
        _data: &serde_json::Value,
        _space: Option<&celesta_plugin::SpaceInputs>,
    ) -> Result<ContentFrame, PluginError> {
        Ok(self.frames[time as usize].clone().into())
    }
}

/// Each of `frames` drawn in turn by one renderer, as `draw` draws one.
fn draw_frames(model: MeshModel, frames: Vec<MeshFrame>) -> Option<Vec<GpuFrame>> {
    let mut renderer = renderer(GpuRenderOptions {
        background: Color::rgba(0, 0, 0, 0),
        ..GpuRenderOptions::default()
    })?;
    let count = frames.len();
    renderer.renderer = renderer
        .renderer
        .with_content_provider(Frames { model, frames });
    let drawn = (0..count)
        .map(|time| {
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
                    time: time as f64,
                    data: serde_json::Value::Null,
                },
            });
            renderer.render(&scene).unwrap()
        })
        .collect();
    Some(drawn)
}

/// Group 0, and group 1 in it.
fn nested() -> Vec<MeshGroup> {
    vec![
        MeshGroup::default(),
        MeshGroup {
            parent: Some(0),
            ..MeshGroup::default()
        },
    ]
}

#[test]
fn a_hidden_or_transparent_parent_hides_the_groups_in_it() {
    let whole = rect(0.0, 0.0, SIZE, SIZE);
    let hidden = GroupState {
        visible: false,
        ..GroupState::default()
    };
    for parent in [hidden, group_state(0, 0.0)] {
        let Some(drawn) = draw(
            grouped(nested(), vec![member(1)]),
            with_groups(vec![at(0, whole, [1.0; 3], 1.0)], vec![parent]),
        ) else {
            return;
        };
        expect_pixels(&drawn.unwrap(), &[(32, [0; 4])]);
    }
}

#[test]
fn nested_groups_off_the_canvas_draw_nothing() {
    let off = rect(100.0, 100.0, 120.0, 120.0);
    let Some(drawn) = draw(
        grouped(nested(), vec![member(1)]),
        with_groups(vec![at(0, off, [1.0; 3], 1.0)], vec![]),
    ) else {
        return;
    };
    expect_pixels(&drawn.unwrap(), &[(32, [0; 4])]);
}

#[test]
fn a_group_left_empty_shows_nothing_of_an_earlier_frame() {
    let whole = rect(0.0, 0.0, SIZE, SIZE);
    let states = || vec![at(0, whole, [1.0, 0.0, 0.0], 1.0)];
    let hidden_child = GroupState {
        index: 1,
        visible: false,
        ..GroupState::default()
    };
    let Some(drawn) = draw_frames(
        grouped(nested(), vec![member(1)]),
        vec![
            with_groups(states(), vec![]),
            with_groups(states(), vec![hidden_child]),
        ],
    ) else {
        return;
    };
    expect_pixels(&drawn[0], &[(32, [255, 0, 0, 255])]);
    expect_pixels(&drawn[1], &[(32, [0; 4])]);
}

#[test]
fn growing_groups_do_not_pile_up_canvases() {
    let frames = (0..8)
        .map(|row| {
            let bottom = 16.0 + row as f32;
            with_groups(
                vec![at(0, rect(0.0, 0.0, 16.0, bottom), [1.0; 3], 1.0)],
                vec![],
            )
        })
        .collect();
    let model = grouped(vec![MeshGroup::default()], vec![member(0)]);
    let Some(_) = draw_frames(model, frames) else {
        return;
    };
    let pooled = crate::mesh::POOLED_GROUP_CANVASES.with(|pooled| pooled.get());
    assert_eq!(pooled, 1, "one group needs one canvas");
}

#[test]
fn an_empty_mask_hides_its_mesh_as_before() {
    let whole = rect(0.0, 0.0, SIZE, SIZE);
    for (inverted, expected) in [(false, [0; 4]), (true, [255; 4])] {
        let meshes = vec![MeshInfo {
            mask: Some(MeshMask::meshes(vec![], inverted)),
            ..quad(0, [0.0, 0.0, 1.0, 1.0])
        }];
        let Some(drawn) = draw(
            model(vec![white(2, 2)], meshes),
            frame(vec![at(0, whole, [1.0; 3], 1.0)]),
        ) else {
            return;
        };
        expect_pixels(&drawn.unwrap(), &[(32, expected)]);
    }
}

#[test]
fn a_group_of_color_without_alpha_leaves_the_backdrop() {
    // An additive member leaves red without alpha on the group's clear
    // canvas: by the formula, a source without alpha keeps the backdrop.
    let whole = rect(0.0, 0.0, SIZE, SIZE);
    let screen = MeshBlend::Blend {
        color: MeshColorBlend::Screen,
        alpha: MeshAlphaBlend::Over,
    };
    for blend in [MeshBlend::NORMAL, screen] {
        for force_formula in [false, true] {
            let groups = vec![MeshGroup {
                blend,
                ..MeshGroup::default()
            }];
            let meshes = vec![
                quad(0, [0.0, 0.0, 1.0, 1.0]),
                MeshInfo {
                    blend: MeshBlend::Additive,
                    ..member(0)
                },
            ];
            let states = vec![
                at(0, whole, [0.0, 0.0, 1.0], 1.0),
                at(1, whole, [1.0, 0.0, 0.0], 1.0),
            ];
            crate::mesh::FORCE_FORMULA.with(|force| force.set(force_formula));
            let drawn = draw(grouped(groups, meshes), with_groups(states, vec![]));
            crate::mesh::FORCE_FORMULA.with(|force| force.set(false));
            let Some(drawn) = drawn else {
                return;
            };
            let drawn = drawn.unwrap();
            assert!(
                near(pixel(&drawn, 32, 32), [0, 0, 255, 255], 1),
                "{blend:?}, formula {force_formula}: {:?}",
                pixel(&drawn, 32, 32)
            );
        }
    }
}

#[test]
fn thin_clear_textures_stay_when_minified() {
    // 1024x4 texels drawn 64 pixels wide: the level the GPU asks for is a
    // sixteenth as wide, and its padded chain is under 3 texels tall from the
    // second level. The chain stops at a level with an interior row, so the
    // strip's middle shows, fading within one texel of that level as clear
    // edges do.
    let strip = clear(texture(1024, 4, |_, _| [255; 4]));
    let Some(drawn) = draw(
        model(vec![strip], vec![quad(0, [0.0, 0.0, 1.0, 1.0])]),
        frame(vec![at(0, rect(0.0, 30.0, SIZE, 34.0), [1.0; 3], 1.0)]),
    ) else {
        return;
    };
    let drawn = drawn.unwrap();
    for y in [31, 32] {
        let middle = pixel(&drawn, 32, y);
        assert!(middle[3] >= 128, "the strip's middle, row {y}: {middle:?}");
    }
}
