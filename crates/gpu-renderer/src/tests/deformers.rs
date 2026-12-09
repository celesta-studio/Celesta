//! Deformers: a plugin's WGSL that skins a geometry's vertices in place of
//! the built-in four-joint linear blend.

use super::scene::{
    CLEAR, Scenes, WHITE, assert_pixel, invalid, one_square, render_scenes, skinned_square,
};
use celesta_plugin::SceneDeformer;

fn deformer(wgsl: &str, streams: u32) -> SceneDeformer {
    SceneDeformer {
        name: None,
        wgsl: wgsl.to_owned(),
        streams,
    }
}

/// `scenes` with its geometry 0 skinned by `deformer`, given `streams`.
fn deformed(mut scenes: Scenes, deformer: SceneDeformer, streams: Vec<Vec<[f32; 4]>>) -> Scenes {
    scenes.model.deformers = vec![deformer];
    scenes.model.geometries[0].deformer = Some(0);
    scenes.model.geometries[0].deformer_streams = streams;
    scenes
}

const BLEND: &str = "fn deform(vertex: DeformVertex) -> Deformed {
    return linear_blend(vertex);
}";

const SHIFT: &str = "fn deform(vertex: DeformVertex) -> Deformed {
    return Deformed(vertex.position + vec3<f32>(0.5, 0.0, 0.0), vertex.normal, vertex.tangent.xyz);
}";

#[test]
fn a_deformer_replaces_the_blend() {
    // Half a metre to the right is 16 pixels: the square covers 32 to 64.
    let Some(frame) = render_scenes(deformed(one_square(), deformer(SHIFT, 0), vec![])) else {
        return;
    };
    assert_pixel(&frame, 56, 32, WHITE);
    assert_pixel(&frame, 20, 32, CLEAR);
    // Without it, where it was.
    let frame = render_scenes(one_square()).unwrap();
    assert_pixel(&frame, 20, 32, WHITE);
    assert_pixel(&frame, 56, 32, CLEAR);
}

#[test]
fn linear_blend_equals_the_built_in() {
    // Skinned and morphed, through the deformer and without one.
    let posed = || {
        let mut scenes = skinned_square();
        for state in &mut scenes.frame.draws {
            state.morph_weights = vec![0.5];
        }
        scenes
    };
    let Some(built_in) = render_scenes(posed()) else {
        return;
    };
    let blended = render_scenes(deformed(posed(), deformer(BLEND, 0), vec![])).unwrap();
    assert_eq!(blended.pixels, built_in.pixels);
    // And it does skin: the pose is not the rest pose.
    let rest = render_scenes(one_square()).unwrap();
    assert_ne!(built_in.pixels, rest.pixels);
}

#[test]
fn a_deformer_reads_its_streams() {
    // Stream 1 moves each vertex: half a metre up is 16 pixels.
    let lifted = deformer(
        "fn deform(vertex: DeformVertex) -> Deformed {
    return Deformed(vertex.position + vertex.streams[1].xyz, vertex.normal, vertex.tangent.xyz);
}",
        2,
    );
    let streams = vec![vec![[9.0; 4]; 4], vec![[0.0, 0.5, 0.0, 0.0]; 4]];
    let Some(frame) = render_scenes(deformed(one_square(), lifted, streams)) else {
        return;
    };
    assert_pixel(&frame, 32, 4, WHITE);
    assert_pixel(&frame, 32, 44, CLEAR);
}

#[test]
fn a_deformer_without_a_skin_reads_identity_matrices() {
    let through = deformer(
        "fn deform(vertex: DeformVertex) -> Deformed {
    let placed = joint_matrix(vertex.joints.x) * vec4<f32>(vertex.position, 1.0);
    return Deformed(placed.xyz, vertex.normal, vertex.tangent.xyz);
}",
        0,
    );
    let Some(frame) = render_scenes(deformed(one_square(), through, vec![])) else {
        return;
    };
    let plain = render_scenes(one_square()).unwrap();
    assert_eq!(frame.pixels, plain.pixels);
}

#[test]
fn deformer_models_are_checked() {
    let stream = vec![[0.0_f32; 4]; 4];
    let mut scenes = deformed(one_square(), deformer(BLEND, 0), vec![]);
    scenes.model.geometries[0].deformer = Some(3);
    let Some(message) = invalid(scenes) else {
        return;
    };
    assert_eq!(message, "geometry 0 uses deformer 3, of 1");
    let message = invalid(deformed(
        one_square(),
        deformer(BLEND, 2),
        vec![stream.clone()],
    ));
    assert_eq!(
        message.unwrap(),
        "geometry 0 has 1 deformer streams, but deformer 0 reads 2"
    );
    let mut scenes = one_square();
    scenes.model.geometries[0].deformer_streams = vec![stream.clone()];
    assert_eq!(
        invalid(scenes).unwrap(),
        "geometry 0 has 1 deformer streams, but names no deformer"
    );
    let message = invalid(deformed(
        one_square(),
        deformer(BLEND, 1),
        vec![vec![[0.0; 4]; 3]],
    ));
    assert_eq!(
        message.unwrap(),
        "geometry 0 has 3 deformer stream 0 values for 4 vertices"
    );
    let mut scenes = deformed(one_square(), deformer(BLEND, 0), vec![]);
    scenes.model.deformers = vec![deformer(BLEND, 0); 9];
    assert_eq!(
        invalid(scenes).unwrap(),
        "the scene has 9 deformers, more than 8"
    );
    let message = invalid(deformed(one_square(), deformer(BLEND, 5), vec![stream; 5]));
    assert_eq!(message.unwrap(), "deformer 0 reads 5 streams, more than 4");
    // Broken WGSL names the deformer and the line.
    let mut broken = deformer(
        "fn deform(vertex: DeformVertex) -> Deformed {\n    return nothing;\n}",
        0,
    );
    broken.name = Some("twist".into());
    let message = invalid(deformed(one_square(), broken, vec![])).unwrap();
    assert!(message.starts_with("deformer 0 (twist): 2:"), "{message}");
}

#[test]
fn linear_blend_equals_the_built_in_for_weights_that_do_not_sum_to_one() {
    // Half of joint 1's matrix alone: the built-in blend's position keeps
    // the `w` the matrices give it, a half here, which the projection
    // divides by.
    let posed = || {
        let mut scenes = skinned_square();
        scenes.model.geometries[0].weights = Some(vec![[0.5, 0.0, 0.0, 0.0]; 4]);
        scenes
    };
    let Some(built_in) = render_scenes(posed()) else {
        return;
    };
    assert_pixel(&built_in, 56, 32, WHITE);
    let blended = render_scenes(deformed(posed(), deformer(BLEND, 0), vec![])).unwrap();
    assert!(blended.pixels == built_in.pixels, "the two blends differ");
}

#[test]
fn a_joint_past_the_skin_reads_its_last_joint() {
    // The skin has two joints; joint 1 moves the square half a metre right.
    let beyond = deformer(
        "fn deform(vertex: DeformVertex) -> Deformed {
    let placed = joint_matrix(99u) * vec4<f32>(vertex.position, 1.0);
    return Deformed(placed.xyz, vertex.normal, vertex.tangent.xyz);
}",
        0,
    );
    let Some(frame) = render_scenes(deformed(skinned_square(), beyond, vec![])) else {
        return;
    };
    assert_pixel(&frame, 56, 32, WHITE);
    assert_pixel(&frame, 20, 32, CLEAR);
}
