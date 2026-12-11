//! Custom vertex attributes: streams of a geometry that mean nothing to
//! Celesta, read by a material in both its stages.

use super::scene::{
    CLEAR, Scenes, WHITE, assert_pixel, bytes, custom, custom_of, invalid, one_square, pixel,
    render_scenes, scaling, shader, translation,
};
use super::*;
use crate::scene::{multiply, scene_buffer_bytes};
use celesta_plugin::{CullFace, DepthBias, DrawInfo, MorphTarget, OutlinePass, SceneShader};

/// A shader that reads `attributes` streams and draws stream 0's colour.
fn reading(attributes: u32) -> SceneShader {
    SceneShader {
        attributes,
        ..shader(
            "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    return vec4f(fragment.attributes[0].rgb, 1.0);
}",
            &[],
        )
    }
}

/// `one_square` drawn with `shader`, its geometry carrying `streams`.
fn with_streams(shader: SceneShader, streams: Vec<Vec<[f32; 4]>>) -> Scenes {
    let mut scenes = one_square();
    scenes.model.geometries[0].attributes = streams;
    scenes.model.shaders = vec![shader];
    scenes.model.materials = vec![custom(0, bytes(&[0.0; 4]))];
    scenes
}

#[test]
fn attribute_streams_are_checked() {
    let stream = vec![[0.0_f32; 4]; 4];
    let Some(message) = invalid(with_streams(reading(1), vec![stream.clone(); 7])) else {
        return;
    };
    assert_eq!(message, "geometry 0 has 7 attribute streams, more than 6");
    let message = invalid(with_streams(
        reading(1),
        vec![stream.clone(), vec![[0.0; 4]; 3]],
    ));
    assert_eq!(
        message.unwrap(),
        "geometry 0 has 3 attribute 1 values for 4 vertices"
    );
    let mut bad = stream.clone();
    bad[2][1] = f32::NAN;
    let message = invalid(with_streams(reading(1), vec![bad])).unwrap();
    assert_eq!(
        message,
        "geometry 0's attribute 0 values are not finite at vertex 2"
    );
    let message = invalid(with_streams(reading(7), vec![stream.clone(); 6])).unwrap();
    assert_eq!(message, "shader 0 reads 7 attributes, more than 6");
    let message = invalid(with_streams(reading(2), vec![stream])).unwrap();
    assert_eq!(
        message,
        "draw 0's geometry 0 has 1 attribute streams, but material 0's shader 0 reads 2"
    );
}

#[test]
fn scene_buffer_bytes_counts_attributes() {
    let plain = one_square().model;
    let mut model = plain.clone();
    model.geometries[0].attributes = vec![vec![[0.0; 4]; 4]; 2];
    assert_eq!(scene_buffer_bytes(&model), scene_buffer_bytes(&plain) + 128);
}

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// A stream that is `left` at the square's left vertices and `right` at its
/// right ones.
fn across(left: [f32; 4], right: [f32; 4]) -> Vec<[f32; 4]> {
    one_square().model.geometries[0]
        .positions
        .iter()
        .map(|position| if position[0] < 0.0 { left } else { right })
        .collect()
}

#[test]
fn a_fragment_reads_an_interpolated_attribute() {
    let Some(frame) = render_scenes(with_streams(reading(1), vec![across(RED, BLUE)])) else {
        return;
    };
    // The square covers pixels 16 to 48: red at its left, blue at its
    // right, as much of each in the middle.
    let [r, _, b, a] = pixel(&frame, 17, 32);
    assert!(r > 240 && b < 80 && a == 255, "left is {r}, {b}");
    let [r, _, b, _] = pixel(&frame, 46, 32);
    assert!(b > 240 && r < 80, "right is {r}, {b}");
    let [r, g, b, _] = pixel(&frame, 32, 32);
    assert!(
        r.abs_diff(b) <= 6 && g == 0 && r > 100,
        "the middle is {r}, {b}"
    );
    assert_pixel(&frame, 8, 32, CLEAR);
}

#[test]
fn a_vertex_hook_reads_an_attribute() {
    let moved = SceneShader {
        attributes: 1,
        ..shader(
            "struct Params { unused: vec4f };
fn material_vertex(vertex: Vertex) -> VertexOffset {
    return VertexOffset(vertex.attributes[0].xyz, vec2f(0.0));
}
fn material_fragment(fragment: Fragment) -> vec4f {
    return vec4f(1.0);
}",
            &[],
        )
    };
    // Half a metre to the right is 16 pixels.
    let offsets = vec![[0.5, 0.0, 0.0, 0.0]; 4];
    let Some(frame) = render_scenes(with_streams(moved, vec![offsets])) else {
        return;
    };
    assert_pixel(&frame, 56, 32, WHITE);
    assert_pixel(&frame, 20, 32, CLEAR);
}

#[test]
fn an_outline_hook_reads_an_attribute() {
    // The outline is the square pushed outwards across by stream 1's `x`.
    let outlined = |width: f32| {
        let widened = SceneShader {
            attributes: 2,
            ..shader(
                "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    return vec4f(1.0);
}
fn material_outline_vertex(vertex: Vertex) -> VertexOffset {
    return VertexOffset(vec3f(sign(vertex.position.x) * vertex.attributes[1].x, 0.0, 0.0), vec2f(0.0));
}
fn material_outline_fragment(fragment: Fragment) -> vec4f {
    return vec4f(1.0, 0.0, 0.0, 1.0);
}",
                &[],
            )
        };
        let mut scenes = with_streams(
            widened,
            vec![vec![[0.0; 4]; 4], vec![[width, 0.0, 0.0, 0.0]; 4]],
        );
        custom_of(&mut scenes.model.materials[0]).outline = Some(OutlinePass {
            cull: CullFace::None,
            depth_bias: DepthBias {
                constant: 0,
                slope_scale: 0.0,
            },
        });
        scenes
    };
    let Some(frame) = render_scenes(outlined(0.25)) else {
        return;
    };
    assert_pixel(&frame, 12, 32, [255, 0, 0, 255]);
    assert_pixel(&frame, 4, 32, CLEAR);
    let frame = render_scenes(outlined(0.0)).unwrap();
    assert_pixel(&frame, 12, 32, CLEAR);
}

#[test]
fn shaders_reading_fewer_attributes_share_a_geometry() {
    // One geometry with three streams, drawn three times side by side: by
    // a shader that reads two and shows the second, one that reads three
    // and shows the third, and the unlit material, which reads none.
    let showing = |attributes: u32, stream: u32| SceneShader {
        attributes,
        ..shader(
            &format!(
                "struct Params {{ unused: vec4f }};
fn material_fragment(fragment: Fragment) -> vec4f {{
    return vec4f(fragment.attributes[{stream}].rgb, 1.0);
}}"
            ),
            &[],
        )
    };
    let mut scenes = one_square();
    scenes.model.geometries[0].attributes =
        vec![vec![[1.0, 1.0, 1.0, 1.0]; 4], vec![RED; 4], vec![BLUE; 4]];
    scenes.model.shaders = vec![showing(2, 1), showing(3, 2)];
    scenes.model.materials = vec![
        custom(0, bytes(&[0.0; 4])),
        custom(1, bytes(&[0.0; 4])),
        scenes.model.materials[0].clone(),
    ];
    scenes.model.draws = (0..3)
        .map(|material| DrawInfo {
            geometry: 0,
            material,
            skin: None,
        })
        .collect();
    let state = scenes.frame.draws[0].clone();
    scenes.frame.draws = (0..3)
        .map(|index| {
            let mut state = state.clone();
            state.index = index;
            // A quarter of the size, at 16, 32, and 48 pixels across.
            state.world = multiply(
                &translation(index as f32 * 0.5 - 0.5, 0.0, 0.0),
                &scaling(0.25, 0.25, 1.0),
            );
            state
        })
        .collect();
    let Some(frame) = render_scenes(scenes) else {
        return;
    };
    assert_pixel(&frame, 16, 32, [255, 0, 0, 255]);
    assert_pixel(&frame, 32, 32, [0, 0, 255, 255]);
    assert_pixel(&frame, 48, 32, WHITE);
}

// Morph targets for the texture coordinates and the attribute streams.

/// Red where `u` is at least three quarters, black elsewhere.
const U_STEP: &str = "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    return vec4f(step(0.75, fragment.uv.x), 0.0, 0.0, 1.0);
}";

/// Red where stream 0's first number is at least 0.4, black elsewhere.
const STREAM_STEP: &str = "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    return vec4f(step(0.4, fragment.attributes[0].r), 0.0, 0.0, 1.0);
}";

const DRAWN_RED: [u8; 4] = [255, 0, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// A target that moves no position.
fn still() -> MorphTarget {
    MorphTarget {
        positions: vec![[0.0; 3]; 4],
        ..Default::default()
    }
}

/// `one_square` drawn with `U_STEP`, with a second target that moves every
/// `u` by a half, at `weight`.
fn uv_morphed(weight: f32) -> Scenes {
    let mut scenes = with_streams(shader(U_STEP, &[]), vec![]);
    scenes.model.geometries[0].targets.push(MorphTarget {
        uvs: vec![[0.5, 0.0]; 4],
        ..still()
    });
    scenes.frame.draws[0].morph_weights = vec![0.0, weight];
    scenes
}

#[test]
fn a_uv_morph_moves_the_texture_coordinates() {
    // `u` runs 0 to 1 over pixels 16 to 48: three quarters is at pixel 40,
    // and at pixel 24 once every `u` is a half more.
    let Some(frame) = render_scenes(uv_morphed(1.0)) else {
        return;
    };
    assert_pixel(&frame, 30, 32, DRAWN_RED);
    assert_pixel(&frame, 20, 32, BLACK);
    // Half the weight moves it half as far: to pixel 32.
    let frame = render_scenes(uv_morphed(0.5)).unwrap();
    assert_pixel(&frame, 30, 32, BLACK);
    assert_pixel(&frame, 36, 32, DRAWN_RED);
}

#[test]
fn zero_weights_draw_the_rest_values() {
    let Some(frame) = render_scenes(uv_morphed(0.0)) else {
        return;
    };
    assert_pixel(&frame, 36, 32, BLACK);
    assert_pixel(&frame, 44, 32, DRAWN_RED);
    // The same as the geometry without the target.
    let plain = render_scenes(with_streams(shader(U_STEP, &[]), vec![])).unwrap();
    assert_eq!(frame.pixels, plain.pixels);
}

#[test]
fn an_attribute_morph_changes_what_the_material_reads() {
    let morphed = |weight: f32| {
        let step = SceneShader {
            attributes: 2,
            ..shader(STREAM_STEP, &[])
        };
        // Stream 1 is there to be left alone: the target moves stream 0.
        let mut scenes = with_streams(step, vec![vec![[0.0; 4]; 4], vec![[9.0; 4]; 4]]);
        scenes.model.geometries[0].targets.push(MorphTarget {
            attributes: vec![vec![[1.0, 0.0, 0.0, 0.0]; 4]],
            ..still()
        });
        scenes.frame.draws[0].morph_weights = vec![0.0, weight];
        scenes
    };
    let Some(frame) = render_scenes(morphed(0.5)) else {
        return;
    };
    assert_pixel(&frame, 32, 32, DRAWN_RED);
    let frame = render_scenes(morphed(0.25)).unwrap();
    assert_pixel(&frame, 32, 32, BLACK);
}

#[test]
fn stream_deltas_are_checked() {
    let with_target = |target: MorphTarget| {
        let mut scenes = with_streams(reading(1), vec![vec![[0.0; 4]; 4]]);
        scenes.model.geometries[0].targets.push(target);
        scenes.frame.draws[0].morph_weights = vec![0.0, 0.0];
        invalid(scenes)
    };
    let Some(message) = with_target(MorphTarget {
        uvs: vec![[0.0; 2]; 3],
        ..still()
    }) else {
        return;
    };
    assert_eq!(message, "geometry 0's target 1 has 3 uvs for 4 vertices");
    let message = with_target(MorphTarget {
        attributes: vec![vec![[0.0; 4]; 5]],
        ..still()
    });
    assert_eq!(
        message.unwrap(),
        "geometry 0's target 1 has 5 attribute 0 offsets for 4 vertices"
    );
    // The geometry has one stream: there is no stream 1 to move.
    let message = with_target(MorphTarget {
        attributes: vec![vec![], vec![[0.0; 4]; 4]],
        ..still()
    });
    assert_eq!(
        message.unwrap(),
        "geometry 0's target 1 moves 2 attribute streams, of the geometry's 1"
    );
    let message = with_target(MorphTarget {
        uvs: vec![[0.0, f32::INFINITY]; 4],
        ..still()
    });
    assert_eq!(
        message.unwrap(),
        "geometry 0's target 1's uvs are not finite at vertex 0"
    );
}

#[test]
fn scene_buffer_bytes_counts_stream_offsets_and_copies() {
    let plain = one_square().model;
    let mut model = plain.clone();
    model.geometries[0].attributes = vec![vec![[0.0; 4]; 4]; 2];
    let with_streams = scene_buffer_bytes(&model);
    // A row of UV offsets (32 bytes) and the draw's copy of the UVs (32);
    // a row of attribute offsets (64) and its copy of both streams (128).
    model.geometries[0].targets.push(MorphTarget {
        uvs: vec![[0.0; 2]; 4],
        attributes: vec![vec![], vec![[0.0; 4]; 4]],
        ..still()
    });
    // The target's positions are a row of the position offsets too.
    assert_eq!(
        scene_buffer_bytes(&model),
        with_streams + 64 + 32 + 32 + 64 + 128
    );
}

#[test]
fn two_members_of_one_model_morph_their_own_uvs() {
    use celesta_composition::{SpaceCamera, SpaceMember, SpaceMemberContent, SpaceProjection};
    let Some(mut renderer) = super::renderer(super::scene::transparent()) else {
        return;
    };
    // The provider reads the weight from the member's data.
    let mut scenes = uv_morphed(0.0);
    scenes.by_data = Some(|frame, data| {
        frame.draws[0].morph_weights = vec![0.0, data["weight"].as_f64().unwrap() as f32];
    });
    renderer.renderer = renderer.renderer.with_content_provider(scenes);
    let member = |id: &str, weight: f32, y: f32| SpaceMember {
        id: id.into(),
        content: SpaceMemberContent::Plugin {
            plugin: "scenes".into(),
            assets: Default::default(),
            time: 0.0,
            data: serde_json::json!({ "weight": weight }),
        },
        position: [0.0, y, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: 0.5,
        draw_order: 0,
        offers: vec![],
    };
    let mut scene = super::scene::layer_on(super::empty_scene(64, 64), 0.0, 1.0);
    scene.layers[0].content = LayerContent::Space {
        canvas: [64.0, 64.0],
        camera: Some(SpaceCamera {
            position: [0.0, 0.0, 2.0],
            target: [0.0; 3],
            up: [0.0, 1.0, 0.0],
            projection: SpaceProjection::Orthographic {
                height: 2.0,
                near: 0.1,
                far: 100.0,
            },
        }),
        lights: None,
        blend_space: None,
        shadows: None,
        members: vec![member("rest", 0.0, 0.5), member("moved", 1.0, -0.5)],
    };
    let frame = renderer.render(&scene).unwrap();
    // Each square is 16 pixels wide, from 24 to 40: three quarters of the
    // way across is pixel 36, and pixel 28 once `u` is a half more. The
    // member at rest is the upper one.
    assert_pixel(&frame, 30, 16, BLACK);
    assert_pixel(&frame, 38, 16, DRAWN_RED);
    assert_pixel(&frame, 30, 48, DRAWN_RED);
    assert_pixel(&frame, 26, 48, BLACK);
}

#[test]
fn a_later_stream_morphs_by_several_targets_beside_one_left_alone() {
    // Red where stream 1's first number is at least 0.4 and stream 0, which
    // no target moves, still reads 9.
    let both = SceneShader {
        attributes: 2,
        ..shader(
            "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    let kept = step(8.5, fragment.attributes[0].r);
    return vec4f(kept * step(0.4, fragment.attributes[1].r), 0.0, 0.0, 1.0);
}",
            &[],
        )
    };
    let morphed = |up: f32, down: f32| {
        let mut scenes = with_streams(both.clone(), vec![vec![[9.0; 4]; 4], vec![[0.0; 4]; 4]]);
        // Two targets move stream 1, each a row of its own.
        for delta in [1.0, -0.5] {
            scenes.model.geometries[0].targets.push(MorphTarget {
                attributes: vec![vec![], vec![[delta, 0.0, 0.0, 0.0]; 4]],
                ..still()
            });
        }
        scenes.frame.draws[0].morph_weights = vec![0.0, up, down];
        scenes
    };
    // 0.5 − 0.5 × 0.1 is 0.45; 0.5 − 0.5 × 0.4 is 0.3.
    let Some(frame) = render_scenes(morphed(0.5, 0.1)) else {
        return;
    };
    assert_pixel(&frame, 32, 32, DRAWN_RED);
    let frame = render_scenes(morphed(0.5, 0.4)).unwrap();
    assert_pixel(&frame, 32, 32, BLACK);
    let frame = render_scenes(morphed(0.0, 0.0)).unwrap();
    assert_pixel(&frame, 32, 32, BLACK);
}
