//! The main light's shadow map: casters drawn from the light, and what a
//! receiving material reads of it.

use super::scene::{
    Scenes, assert_pixel, bytes, custom, invalid, one_square, pixel, plain, render_scenes, scaling,
    shader, translation,
};
use crate::scene::{multiply, projection_matrix};
use crate::space::camera_of;
use celesta_composition::{SpaceCamera, SpaceProjection};
use celesta_plugin::{
    Camera, DirectionalLight, DrawInfo, DrawState, Lights, Projection, ShadowProjection,
};

/// White where the main light reaches, black in shadow.
const VISIBILITY: &str = "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    return vec4f(vec3f(shadow_visibility(fragment.position)), 1.0);
}";

/// How much farther from the light the fragment is than what the map holds
/// there, 3.5 times over; green where a map exists.
const DEPTHS: &str = "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    let depths = shadow_depths(fragment.position);
    return vec4f((depths.x - depths.y) * 3.5, select(0.0, 1.0, shadow_exists()), 0.0, 1.0);
}";

/// A light travelling along (−1, 0, −1), seen from 3 m up it: an
/// orthographic box 6 m across, from 0.1 to 10 m deep.
fn projection() -> ShadowProjection {
    let camera = camera_of(&SpaceCamera {
        position: [3.0, 0.0, 3.0],
        target: [0.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        projection: SpaceProjection::Orthographic {
            height: 6.0,
            near: 0.1,
            far: 10.0,
        },
    })
    .unwrap();
    ShadowProjection {
        view_projection: multiply(&projection_matrix(&camera.projection, 1.0), &camera.view),
        size: 1024,
    }
}

/// A red square half a metre wide, 1 m above a receiver that fills the
/// canvas and is drawn with `receiver`, seen straight on from 5 m through
/// a camera 4 m high: 16 pixels a metre. The light travels along
/// (−1, 0, −1), so the square's shadow falls 1 m to its left: pixels 12 to
/// 20 across, 28 to 36 down.
fn caster_over(receiver: &str, shadow: Option<ShadowProjection>) -> Scenes {
    let mut scenes = one_square();
    let mut caster = plain([1.0, 0.0, 0.0, 1.0]);
    caster.cast_shadow = true;
    let mut ground = custom(0, bytes(&[0.0; 4]));
    ground.receive_shadow = true;
    scenes.model.shaders = vec![shader(receiver, &[])];
    scenes.model.materials = vec![caster, ground];
    scenes.model.draws = vec![
        DrawInfo {
            geometry: 0,
            material: 0,
            skin: None,
        },
        DrawInfo {
            geometry: 0,
            material: 1,
            skin: None,
        },
    ];
    let draw = |index, world| DrawState {
        index,
        visible: true,
        world,
        morph_weights: vec![0.0],
        center: None,
        overrides: Default::default(),
        params: None,
    };
    scenes.frame.draws = vec![
        draw(
            0,
            multiply(&translation(0.0, 0.0, 1.0), &scaling(0.5, 0.5, 1.0)),
        ),
        draw(1, scaling(4.0, 4.0, 1.0)),
    ];
    scenes.frame.camera = Some(Camera {
        view: translation(0.0, 0.0, -5.0),
        projection: Projection::Orthographic {
            height: 4.0,
            near: 0.1,
            far: 100.0,
        },
    });
    scenes.frame.lights = Some(Lights {
        directional: vec![DirectionalLight {
            direction: [-1.0, 0.0, -1.0],
            color: [1.0; 3],
            intensity: 1.0,
        }],
        ambient: [[0.0; 3]; 9],
    });
    scenes.frame.shadow = shadow;
    scenes
}

const RED: [u8; 4] = [255, 0, 0, 255];
const LIT: [u8; 4] = [255; 4];
const SHADOWED: [u8; 4] = [0, 0, 0, 255];

#[test]
fn a_caster_shadows_a_receiver() {
    let Some(frame) = render_scenes(caster_over(VISIBILITY, Some(projection()))) else {
        return;
    };
    // The square itself, its shadow a metre to the left, and the ground.
    assert_pixel(&frame, 32, 32, RED);
    assert_pixel(&frame, 16, 32, SHADOWED);
    assert_pixel(&frame, 14, 30, SHADOWED);
    assert_pixel(&frame, 18, 34, SHADOWED);
    for (x, y) in [(48, 32), (16, 16), (16, 48), (6, 32), (26, 32)] {
        assert_pixel(&frame, x, y, LIT);
    }
    // A material that does not cast leaves the ground lit.
    let mut scenes = caster_over(VISIBILITY, Some(projection()));
    scenes.model.materials[0].cast_shadow = false;
    let frame = render_scenes(scenes).unwrap();
    assert_pixel(&frame, 16, 32, LIT);
}

#[test]
fn the_raw_depths_differ_by_the_gap_in_shadow() {
    let Some(frame) = render_scenes(caster_over(DEPTHS, Some(projection()))) else {
        return;
    };
    // The light travels √2 m from the square to the ground, of the box's
    // 9.9 m: 0.1428 of the depth range, 0.5 as the material scales it, 188
    // encoded. Beside the shadow the map holds nothing nearer: 0.
    let [red, green, _, _] = pixel(&frame, 16, 32);
    assert!(red.abs_diff(188) <= 3, "{red}");
    assert_eq!(green, 255);
    assert_pixel(&frame, 48, 32, [0, 255, 0, 255]);
}

#[test]
fn without_a_map_everything_is_lit_and_shadow_exists_is_false() {
    let Some(frame) = render_scenes(caster_over(VISIBILITY, None)) else {
        return;
    };
    assert_pixel(&frame, 16, 32, LIT);
    let frame = render_scenes(caster_over(DEPTHS, None)).unwrap();
    // No map: the depths are (0, 1), and `shadow_exists` is false.
    assert_pixel(&frame, 16, 32, [0, 0, 0, 255]);
    // Outside the map's box everything is lit too.
    let mut far = projection();
    far.view_projection = multiply(&far.view_projection, &translation(100.0, 0.0, 0.0));
    let frame = render_scenes(caster_over(VISIBILITY, Some(far))).unwrap();
    assert_pixel(&frame, 16, 32, LIT);
    assert_pixel(&frame, 48, 32, LIT);
}

#[test]
fn a_bad_projection_is_refused() {
    let refused = |edit: fn(&mut ShadowProjection)| {
        let mut shadow = projection();
        edit(&mut shadow);
        invalid(caster_over(VISIBILITY, Some(shadow)))
    };
    let Some(message) = refused(|shadow| shadow.size = 0) else {
        return;
    };
    assert!(message.contains("shadow map"), "{message}");
    let message = refused(|shadow| shadow.view_projection[5] = f32::NAN).unwrap();
    assert!(message.contains("shadow projection"), "{message}");
    let message = refused(|shadow| shadow.view_projection = [0.0; 16]).unwrap();
    assert!(message.contains("shadow projection"), "{message}");
    // A map larger than the limit is drawn at the limit.
    let mut large = projection();
    large.size = 1 << 20;
    let frame = render_scenes(caster_over(VISIBILITY, Some(large))).unwrap();
    assert_pixel(&frame, 16, 32, SHADOWED);
}
