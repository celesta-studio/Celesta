//! What a material's vertex code hands its fragment code: four vectors a
//! `material_varyings` hook returns for each vertex, interpolated across
//! the triangle.

use super::scene::{
    CLEAR, Scenes, assert_pixel, bytes, custom, custom_of, one_square, pixel, render_scenes, shader,
};
use celesta_plugin::{CullFace, DepthBias, OutlinePass, SceneShader};

/// `one_square` drawn with `shader`.
fn drawn_with(shader: SceneShader) -> Scenes {
    let mut scenes = one_square();
    scenes.model.shaders = vec![shader];
    scenes.model.materials = vec![custom(0, bytes(&[0.0; 4]))];
    scenes
}

/// Red at the square's left vertices and blue at its right ones, in the
/// last of the four vectors.
const ACROSS: &str = "fn material_varyings(vertex: Vertex) -> array<vec4f, 4> {
    let left = select(0.0, 1.0, vertex.position.x < 0.0);
    return array<vec4f, 4>(vec4f(0.0), vec4f(0.0), vec4f(0.0), vec4f(left, 0.0, 1.0 - left, 1.0));
}
";

#[test]
fn a_fragment_reads_what_the_vertex_hook_hands_it() {
    let handed = shader(
        &format!(
            "struct Params {{ unused: vec4f }};
{ACROSS}fn material_fragment(fragment: Fragment) -> vec4f {{
    return vec4f(fragment.varyings[3].rgb + fragment.varyings[0].rgb, 1.0);
}}"
        ),
        &[],
    );
    let Some(frame) = render_scenes(drawn_with(handed)) else {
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
fn a_material_without_the_hook_reads_zeros() {
    let plain = shader(
        "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    return vec4f(fragment.varyings[0].rgb + fragment.varyings[3].rgb, 1.0);
}",
        &[],
    );
    let Some(frame) = render_scenes(drawn_with(plain)) else {
        return;
    };
    assert_pixel(&frame, 32, 32, [0, 0, 0, 255]);
}

#[test]
fn what_is_handed_on_comes_after_the_attributes() {
    // A stream of green beside the hook's red and blue: each arrives as
    // its own.
    let both = SceneShader {
        attributes: 1,
        ..shader(
            &format!(
                "struct Params {{ unused: vec4f }};
{ACROSS}fn material_fragment(fragment: Fragment) -> vec4f {{
    return vec4f(fragment.varyings[3].r, fragment.attributes[0].g, fragment.varyings[3].b, 1.0);
}}"
            ),
            &[],
        )
    };
    let mut scenes = drawn_with(both);
    scenes.model.geometries[0].attributes = vec![vec![[0.0, 1.0, 0.0, 0.0]; 4]];
    let Some(frame) = render_scenes(scenes) else {
        return;
    };
    let [r, g, b, _] = pixel(&frame, 17, 32);
    assert!(r > 240 && g == 255 && b < 80, "left is {r}, {g}, {b}");
    let [r, g, b, _] = pixel(&frame, 46, 32);
    assert!(r < 80 && g == 255 && b > 240, "right is {r}, {g}, {b}");
}

#[test]
fn the_outline_reads_what_the_hook_hands_it_too() {
    // The outline is the square pushed half a metre outwards across, in
    // the colours the hook gives the vertices.
    let outlined = shader(
        &format!(
            "struct Params {{ unused: vec4f }};
{ACROSS}fn material_fragment(fragment: Fragment) -> vec4f {{
    return vec4f(1.0);
}}
fn material_outline_vertex(vertex: Vertex) -> VertexOffset {{
    return VertexOffset(vec3f(sign(vertex.position.x) * 0.25, 0.0, 0.0), vec2f(0.0));
}}
fn material_outline_fragment(fragment: Fragment) -> vec4f {{
    return vec4f(fragment.varyings[3].rgb, 1.0);
}}"
        ),
        &[],
    );
    let mut scenes = drawn_with(outlined);
    custom_of(&mut scenes.model.materials[0]).outline = Some(OutlinePass {
        cull: CullFace::None,
        depth_bias: DepthBias {
            constant: 0,
            slope_scale: 0.0,
        },
    });
    let Some(frame) = render_scenes(scenes) else {
        return;
    };
    // A quarter of a metre is 8 pixels: the outline shows from 8 to 16
    // and from 48 to 56.
    let [r, _, b, _] = pixel(&frame, 11, 32);
    assert!(r > 200 && b < 80, "the left outline is {r}, {b}");
    let [r, _, b, _] = pixel(&frame, 52, 32);
    assert!(b > 200 && r < 80, "the right outline is {r}, {b}");
}
