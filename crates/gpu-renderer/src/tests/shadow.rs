//! The main light's shadow map: casters drawn from the light, and what a
//! receiving material reads of it.

use super::scene::{
    Scenes, assert_pixel, bytes, custom, invalid, layer_on, one_square, pixel, plain,
    render_scenes, scaling, shader, translation, transparent,
};
use super::*;
use crate::scene::{multiply, projection_matrix};
use crate::space::camera_of;
use celesta_composition::{
    SpaceCamera, SpaceLight, SpaceLights, SpaceMember, SpaceMemberContent, SpaceOffer,
    SpaceProjection, SpaceShadows,
};
use celesta_plugin::{
    Camera, ContentFrame, ContentProvider, DirectionalLight, DrawInfo, DrawState, Lights, ModelId,
    Opened, PluginError, Projection, SceneModel, ShadowProjection, SpaceInputs,
};
use std::collections::BTreeMap;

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

// In a shared 3D space: members shadow each other.

/// The plugins of the space tests: `caster`, a red square whose material
/// casts, and `ground`, a square that shows the main light's visibility.
/// A member's `data.shadow` makes its frame offer a projection of a light
/// travelling straight down −Z, in its own coordinates.
#[derive(Default)]
struct Pair {
    opened: Vec<String>,
}

/// A light travelling straight down −Z onto the origin, from 3 m.
fn straight_down() -> ShadowProjection {
    let camera = camera_of(&SpaceCamera {
        position: [0.0, 0.0, 3.0],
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
        size: 512,
    }
}

impl ContentProvider for Pair {
    fn open(
        &mut self,
        plugin: &str,
        _assets: &BTreeMap<String, PathBuf>,
    ) -> Result<Opened, PluginError> {
        let pair = caster_over(VISIBILITY, None).model;
        // One draw each: the caster's material, or the ground's.
        let material = match plugin {
            "caster" => 0,
            "ground" => 1,
            other => return Err(PluginError::UnknownPlugin(other.into())),
        };
        let model = SceneModel {
            deformers: Vec::new(),
            materials: vec![pair.materials[material].clone()],
            draws: vec![DrawInfo {
                geometry: 0,
                material: 0,
                skin: None,
            }],
            ..pair
        };
        self.opened.push(plugin.to_owned());
        Ok(Opened {
            model: ModelId(self.opened.len() as u64 - 1),
            content: model.into(),
            notices: vec![],
        })
    }

    fn frame(
        &mut self,
        _model: ModelId,
        _time: f64,
        data: &serde_json::Value,
        _space: Option<&SpaceInputs>,
    ) -> Result<ContentFrame, PluginError> {
        let mut frame = one_square().frame;
        frame.camera = None;
        frame.lights = None;
        frame.shadow = (data["shadow"] == true).then(straight_down);
        // A size the space replaces with its own.
        if let (Some(shadow), Some(size)) = (frame.shadow.as_mut(), data["size"].as_u64()) {
            shadow.size = size as u32;
        }
        Ok(frame.into())
    }
}

fn member(id: &str, position: [f32; 3], scale: f32, shadow: Option<bool>) -> SpaceMember {
    SpaceMember {
        id: id.into(),
        content: SpaceMemberContent::Plugin {
            plugin: id.into(),
            assets: BTreeMap::new(),
            time: 0.0,
            data: match shadow {
                Some(shadow) => serde_json::json!({ "shadow": shadow }),
                None => serde_json::Value::Null,
            },
        },
        position,
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale,
        draw_order: 0,
        offers: if shadow.is_some() {
            vec![SpaceOffer::Shadow]
        } else {
            vec![]
        },
    }
}

/// `caster_over`'s scene as a space of two members under a light
/// travelling along (−1, 0, −1), with `shadows`; the caster offers a
/// projection when `offer` says, and gives one in its frame when it is
/// `Some(true)`. `None` without a GPU.
fn space_frame(shadows: Option<SpaceShadows>, offer: Option<bool>) -> Option<GpuFrame> {
    let mut renderer = renderer(transparent())?;
    renderer.renderer = renderer.renderer.with_content_provider(Pair::default());
    Some(renderer.render(&space_scene(shadows, offer)).unwrap())
}

/// `space_frame`'s scene.
fn space_scene(shadows: Option<SpaceShadows>, offer: Option<bool>) -> Scene {
    let shadows = shadows.map(Box::new);
    let mut scene = layer_on(empty_scene(64, 64), 0.0, 1.0);
    scene.layers[0].content = LayerContent::Space {
        canvas: [64.0, 64.0],
        camera: Some(SpaceCamera {
            position: [0.0, 0.0, 5.0],
            target: [0.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            projection: SpaceProjection::Orthographic {
                height: 4.0,
                near: 0.1,
                far: 100.0,
            },
        }),
        lights: Some(SpaceLights {
            directional: vec![SpaceLight {
                direction: [-1.0, 0.0, -1.0],
                color: [1.0; 3],
                intensity: 1.0,
            }],
            ambient: [0.0; 3],
        }),
        blend_space: None,
        shadows,
        members: vec![
            member("ground", [0.0; 3], 4.0, None),
            member("caster", [0.0, 0.0, 1.0], 0.5, offer),
        ],
    };
    scene
}

fn on() -> Option<SpaceShadows> {
    Some(SpaceShadows::default())
}

#[test]
fn one_member_shadows_another() {
    // No projection anywhere: Celesta fits the map around the members,
    // along the space's main light.
    let Some(frame) = space_frame(on(), None) else {
        return;
    };
    assert_pixel(&frame, 32, 32, RED);
    assert_pixel(&frame, 16, 32, SHADOWED);
    for (x, y) in [(48, 32), (16, 16), (16, 48), (6, 32), (26, 32)] {
        assert_pixel(&frame, x, y, LIT);
    }
}

#[test]
fn a_space_without_shadows_has_no_map_even_with_an_offer() {
    let Some(frame) = space_frame(None, Some(true)) else {
        return;
    };
    assert_pixel(&frame, 16, 32, LIT);
}

#[test]
fn a_spaces_shadow_projection_is_its_own_then_an_offer_then_the_fit() {
    // A light straight down puts the shadow under the caster, out of the
    // camera's sight: where the fitted map's shadow falls is lit.
    let Some(offered) = space_frame(on(), Some(true)) else {
        return;
    };
    assert_pixel(&offered, 16, 32, LIT);
    // The offer is the member's own: placed at z = 1 and halved, its
    // projection still holds the ground, whose every point is lit.
    assert_pixel(&offered, 40, 40, LIT);
    // A declared offer left out of the frame falls to the fit.
    let fitted = space_frame(on(), Some(false)).unwrap();
    assert_pixel(&fitted, 16, 32, SHADOWED);
    // The space's own projection outranks an offer.
    let own = Some(SpaceShadows {
        size: Some(1024),
        projection: Some(projection().view_projection),
    });
    let frame = space_frame(own, Some(true)).unwrap();
    assert_pixel(&frame, 16, 32, SHADOWED);
}

#[test]
fn a_spaces_bad_shadow_projection_is_its_own_error() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    renderer.renderer = renderer.renderer.with_content_provider(Pair::default());
    let mut scene = layer_on(empty_scene(64, 64), 0.0, 1.0);
    scene.layers[0].id = "space".into();
    scene.layers[0].content = LayerContent::Space {
        canvas: [64.0, 64.0],
        camera: Some(SpaceCamera {
            position: [0.0, 0.0, 5.0],
            target: [0.0; 3],
            up: [0.0, 1.0, 0.0],
            projection: SpaceProjection::Orthographic {
                height: 4.0,
                near: 0.1,
                far: 100.0,
            },
        }),
        lights: None,
        blend_space: None,
        shadows: Some(Box::new(SpaceShadows {
            size: None,
            projection: Some([0.0; 16]),
        })),
        members: vec![member("ground", [0.0; 3], 4.0, None)],
    };
    match renderer.render(&scene) {
        Err(GpuRenderError::InvalidSpace { layer, message }) => {
            assert_eq!(layer, "space");
            assert!(message.contains("shadow projection"), "{message}");
        }
        other => panic!("expected an invalid space, got {:?}", other.map(|_| ())),
    }
}

#[test]
fn shadow_maps_of_sizes_no_longer_drawn_are_released() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    renderer.renderer = renderer.renderer.with_content_provider(Pair::default());
    let sized = |size| {
        space_scene(
            Some(SpaceShadows {
                size: Some(size),
                projection: None,
            }),
            None,
        )
    };
    let sizes = |renderer: &TestRenderer| renderer.meshes.scene_frames.cached_shadow_sizes();
    renderer.render(&sized(512)).unwrap();
    assert_eq!(sizes(&renderer), [512]);
    // The frame after the one that last drew a size lets go of it.
    renderer.render(&sized(1024)).unwrap();
    renderer.render(&sized(1024)).unwrap();
    assert_eq!(sizes(&renderer), [1024]);
    // So does a space whose shadows were turned off.
    renderer.render(&space_scene(None, None)).unwrap();
    renderer.render(&space_scene(None, None)).unwrap();
    assert_eq!(sizes(&renderer), Vec::<u32>::new());
}

#[test]
fn a_small_caster_shadows_a_vast_ground() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    renderer.renderer = renderer.renderer.with_content_provider(Pair::default());
    // The ground is 2 km a side. The map is fitted around what casts, so
    // the half-metre square's shadow is as sharp as on a small ground.
    let mut scene = space_scene(on(), None);
    let LayerContent::Space { members, .. } = &mut scene.layers[0].content else {
        unreachable!()
    };
    members[0].scale = 2000.0;
    let frame = renderer.render(&scene).unwrap();
    assert_pixel(&frame, 32, 32, RED);
    assert_pixel(&frame, 16, 32, SHADOWED);
    assert_pixel(&frame, 14, 30, SHADOWED);
    assert_pixel(&frame, 18, 34, SHADOWED);
    for (x, y) in [(48, 32), (16, 16), (16, 48), (6, 32), (26, 32)] {
        assert_pixel(&frame, x, y, LIT);
    }
}

#[test]
fn a_space_where_nothing_casts_has_no_map() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    renderer.renderer = renderer.renderer.with_content_provider(Pair::default());
    let mut scene = space_scene(on(), None);
    let LayerContent::Space { members, .. } = &mut scene.layers[0].content else {
        unreachable!()
    };
    members.truncate(1);
    let frame = renderer.render(&scene).unwrap();
    assert_pixel(&frame, 16, 32, LIT);
    assert_eq!(
        renderer.meshes.scene_frames.cached_shadow_sizes(),
        Vec::<u32>::new()
    );
}

#[test]
fn a_face_that_casts_does_not_shadow_itself_under_a_steep_light() {
    // The light grazes the ground, which casts too, at a third of a
    // metre down for each metre across, into a coarse map.
    let camera = camera_of(&SpaceCamera {
        position: [9.0, 0.0, 3.0],
        target: [0.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        projection: SpaceProjection::Orthographic {
            height: 6.0,
            near: 7.0,
            far: 12.0,
        },
    })
    .unwrap();
    let steep = ShadowProjection {
        view_projection: multiply(&projection_matrix(&camera.projection, 1.0), &camera.view),
        size: 512,
    };
    let mut scenes = caster_over(VISIBILITY, Some(steep));
    scenes.model.materials[1].cast_shadow = true;
    scenes.frame.lights.as_mut().unwrap().directional[0].direction = [-3.0, 0.0, -1.0];
    let Some(frame) = render_scenes(scenes) else {
        return;
    };
    // The square's shadow falls 3 m to its left, off the ground.
    for y in (4..64).step_by(8) {
        for x in (4..64).step_by(4) {
            if (26..38).contains(&x) && (26..38).contains(&y) {
                continue;
            }
            assert_pixel(&frame, x, y, LIT);
        }
    }
}

#[test]
fn a_material_that_does_not_receive_is_lit_whatever_its_shader_reads() {
    let mut scenes = caster_over(VISIBILITY, Some(projection()));
    scenes.model.materials[1].receive_shadow = false;
    let Some(frame) = render_scenes(scenes) else {
        return;
    };
    assert_pixel(&frame, 16, 32, LIT);
    // To it there is no map: no depths, and `shadow_exists` is false.
    let mut scenes = caster_over(DEPTHS, Some(projection()));
    scenes.model.materials[1].receive_shadow = false;
    let frame = render_scenes(scenes).unwrap();
    assert_pixel(&frame, 16, 32, [0, 0, 0, 255]);
}

#[test]
fn bad_bounds_are_refused() {
    let refused = |min: [f32; 3], max: [f32; 3]| {
        let mut scenes = caster_over(VISIBILITY, None);
        scenes.frame.bounds = Some(celesta_plugin::Bounds { min, max });
        invalid(scenes)
    };
    let Some(message) = refused([f32::NAN, 0.0, 0.0], [1.0; 3]) else {
        return;
    };
    assert!(message.contains("bounds"), "{message}");
    let message = refused([0.0; 3], [1.0, f32::INFINITY, 1.0]).unwrap();
    assert!(message.contains("bounds"), "{message}");
    // A box whose least corner is past its greatest holds nothing.
    let message = refused([2.0, 0.0, 0.0], [1.0; 3]).unwrap();
    assert!(message.contains("bounds"), "{message}");
}

#[test]
fn an_offered_projection_is_not_refused_for_a_size_the_space_replaces() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    renderer.renderer = renderer.renderer.with_content_provider(Pair::default());
    let mut scene = space_scene(on(), Some(true));
    let LayerContent::Space { members, .. } = &mut scene.layers[0].content else {
        unreachable!()
    };
    let SpaceMemberContent::Plugin { data, .. } = &mut members[1].content;
    *data = serde_json::json!({ "shadow": true, "size": 0 });
    let frame = renderer.render(&scene).unwrap();
    // The offer, a light straight down, is used at the space's size.
    assert_pixel(&frame, 16, 32, LIT);
    assert_eq!(
        renderer.meshes.scene_frames.cached_shadow_sizes(),
        [celesta_plugin::scene::DEFAULT_SHADOW_MAP_SIZE]
    );
}
