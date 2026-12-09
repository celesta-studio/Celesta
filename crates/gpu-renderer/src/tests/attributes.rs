//! Custom vertex attributes: streams of a geometry that mean nothing to
//! Celesta, read by a material in both its stages.

use super::scene::{
    CLEAR, Scenes, WHITE, assert_pixel, bytes, custom, custom_of, invalid, one_square, pixel,
    render_scenes, scaling, shader, translation,
};
use crate::scene::{multiply, scene_buffer_bytes};
use celesta_plugin::{CullFace, DepthBias, DrawInfo, OutlinePass, SceneShader};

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
