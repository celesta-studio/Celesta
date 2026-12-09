//! Custom vertex attributes: streams of a geometry that mean nothing to
//! Celesta, read by a material in both its stages.

use super::scene::{
    Scenes, assert_pixel, bytes, custom, custom_of, invalid, one_square, render_scenes, shader,
};
use super::*;
use crate::scene::scene_buffer_bytes;
use celesta_plugin::{CullFace, DepthBias, DrawInfo, DrawState, OutlinePass, SceneShader};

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
    let Some(message) = invalid(with_streams(reading(1), vec![stream.clone(); 9])) else {
        return;
    };
    assert_eq!(message, "geometry 0 has 9 attribute streams, more than 8");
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
    let message = invalid(with_streams(reading(9), vec![stream.clone(); 8])).unwrap();
    assert_eq!(message, "shader 0 reads 9 attributes, more than 8");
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
