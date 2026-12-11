//! `LayerContent::Space`: several providers' scenes drawn together. A
//! provider made up here stands in for the plugins: the plugin id picks the
//! model, and the member's `data` its frame.

use super::scene::{
    CLEAR, IDENTITY, WHITE, assert_pixel, bytes, custom, custom_of, custom_square, layer_on,
    one_square, pixel, see_through, shader, skinned_square, translation, transparent,
};
use super::*;
use crate::scene::camera_position;
use celesta_composition::{
    BlendSpace, SpaceCamera, SpaceLight, SpaceLights, SpaceMember, SpaceMemberContent, SpaceOffer,
    SpaceProjection,
};
use celesta_plugin::{
    Camera, ColorOutput, ColorSpace, ContentFrame, ContentModel, ContentProvider, DirectionalLight,
    EmptyTexel, Filter, Lights, MeshFrame, MeshModel, ModelId, Opened, PluginError, Projection,
    Sampler, SceneFrame, SceneModel, SceneTexture, SpaceInputs, TextureSource,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// N·L under the main light alone.
const MAIN_LIGHT: &str = "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    let lit = dot(fragment.normal, frame.lights[0].to_light.xyz);
    return vec4f(vec3f(lit), 1.0);
}";

/// What a frame request came with: the plugin asked, and its space.
type Asked = Arc<Mutex<Vec<(String, Option<SpaceInputs>)>>>;

/// The plugins of these tests, each one model, by plugin id:
/// - `square`: `one_square`, opaque;
/// - `blend`: `one_square`, blended and writing depth;
/// - `skinned`: `skinned_square`;
/// - `lit`: `one_square` returning N·L of the main light;
/// - `nothing`: a model with no draws;
/// - `meshes`: 2D meshes.
///
/// A frame follows the member's `data`: `color` (the unlit colour),
/// `joint` (where joint 1 moves a skinned square in x), `center` (the
/// draw's sort centre), and what it answers with beside its draws:
/// `camera` (`[x, y, z]`, an orthographic camera 2 m high there, looking
/// down −Z) and `lights` (`true`, one white light travelling down −Z).
struct Members {
    opened: Vec<String>,
    asked: Asked,
}

impl Members {
    fn new() -> (Self, Asked) {
        let asked = Asked::default();
        (
            Self {
                opened: Vec::new(),
                asked: asked.clone(),
            },
            asked,
        )
    }
}

/// Returns its first texture's colour doubled, which shows what the
/// material read of the texel.
const TEXEL: &str = "struct Params { unused: vec4f };
fn material_fragment(fragment: Fragment) -> vec4f {
    let texel = textureSample(texture_0, sampler_0, fragment.uv);
    return vec4f(texel.rgb * 2.0, 1.0);
}";

/// `plugin`'s model. A name ending in `-encoded` is the same model whose
/// materials return sRGB-encoded colour.
fn model_of(plugin: &str) -> Option<ContentModel> {
    let (name, color_output) = match plugin.strip_suffix("-encoded") {
        Some(name) => (name, ColorOutput::Encoded),
        None => (plugin, ColorOutput::Linear),
    };
    let model = match name {
        "square" => one_square().model,
        "blend" => {
            let mut model = one_square().model;
            model.materials = vec![see_through([1.0; 3], 1.0, true, 0)];
            model
        }
        "skinned" => skinned_square().model,
        "lit" => custom_square(vec![shader(MAIN_LIGHT, &[])], custom(0, bytes(&[0.0; 4]))).model,
        "texel" => {
            let mut material = custom(0, bytes(&[0.0; 4]));
            custom_of(&mut material).textures = vec![Some(0)];
            let mut model =
                custom_square(vec![shader(TEXEL, &[EmptyTexel::White])], material).model;
            // One sRGB texel of 64.
            model.textures = vec![SceneTexture {
                source: TextureSource::Rgba {
                    width: 1,
                    height: 1,
                    pixels: Arc::new(vec![64, 64, 64, 255]),
                },
                color_space: ColorSpace::Srgb,
                sampler: Sampler {
                    mag_filter: Filter::Nearest,
                    min_filter: Filter::Nearest,
                    mipmaps: false,
                    ..Sampler::default()
                },
            }];
            model
        }
        "nothing" => SceneModel {
            deformers: Vec::new(),
            canvas: [64.0, 64.0],
            textures: vec![],
            geometries: vec![],
            skins: vec![],
            shaders: vec![],
            materials: vec![],
            draws: vec![],
            color_output: ColorOutput::Linear,
        },
        "meshes" => {
            return Some(
                MeshModel {
                    canvas: [64.0, 64.0],
                    textures: vec![],
                    meshes: vec![],
                    groups: vec![],
                }
                .into(),
            );
        }
        _ => return None,
    };
    Some(
        SceneModel {
            deformers: Vec::new(),
            color_output,
            ..model
        }
        .into(),
    )
}

fn floats<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let values = value.as_array()?;
    (values.len() == N).then(|| std::array::from_fn(|index| values[index].as_f64().unwrap() as f32))
}

/// The camera a member's `data.camera` asks for, in its own coordinates.
fn member_camera([x, y, z]: [f32; 3]) -> Camera {
    Camera {
        view: translation(-x, -y, -z),
        projection: Projection::Orthographic {
            height: 2.0,
            near: 0.1,
            far: 100.0,
        },
    }
}

impl ContentProvider for Members {
    fn open(
        &mut self,
        plugin: &str,
        _assets: &BTreeMap<String, PathBuf>,
    ) -> Result<Opened, PluginError> {
        let content = model_of(plugin).ok_or_else(|| PluginError::UnknownPlugin(plugin.into()))?;
        self.opened.push(plugin.to_owned());
        Ok(Opened {
            model: ModelId(self.opened.len() as u64 - 1),
            content,
            notices: vec![],
        })
    }

    fn frame(
        &mut self,
        model: ModelId,
        _time: f64,
        data: &Value,
        space: Option<&SpaceInputs>,
    ) -> Result<ContentFrame, PluginError> {
        let plugin = self.opened[model.0 as usize].clone();
        self.asked
            .lock()
            .unwrap()
            .push((plugin.clone(), space.cloned()));
        if plugin == "meshes" {
            return Ok(MeshFrame {
                meshes: vec![],
                groups: vec![],
            }
            .into());
        }
        let mut frame = match plugin.as_str() {
            "skinned" => skinned_square().frame,
            "nothing" => SceneFrame {
                shadow: None,
                bounds: None,
                draws: vec![],
                ..one_square().frame
            },
            _ => one_square().frame,
        };
        frame.camera = floats(&data["camera"]).map(member_camera);
        frame.lights = (data["lights"] == true).then(|| Lights {
            directional: vec![DirectionalLight {
                direction: [0.0, 0.0, -1.0],
                color: [1.0; 3],
                intensity: 1.0,
            }],
            ambient: [[0.0; 3]; 9],
        });
        if let Some(draw) = frame.draws.first_mut() {
            draw.overrides.base_color = floats(&data["color"]);
            draw.center = floats(&data["center"]);
        }
        if let Some(x) = data["joint"].as_f64() {
            frame.skins = vec![vec![IDENTITY, translation(x as f32, 0.0, 0.0)]];
        }
        Ok(frame.into())
    }
}

/// A member of plugin `plugin` at the origin.
fn member(id: &str, plugin: &str, data: Value) -> SpaceMember {
    SpaceMember {
        id: id.into(),
        content: SpaceMemberContent::Plugin {
            plugin: plugin.into(),
            assets: BTreeMap::new(),
            time: 0.0,
            data,
        },
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: 1.0,
        draw_order: 0,
        offers: vec![],
    }
}

fn at(mut member: SpaceMember, position: [f32; 3]) -> SpaceMember {
    member.position = position;
    member
}

fn offering(mut member: SpaceMember, offers: &[SpaceOffer]) -> SpaceMember {
    member.offers = offers.to_vec();
    member
}

/// An orthographic camera 2 m high at `position`, looking down −Z: on a
/// 64x64 canvas, 32 pixels a metre, as `one_square`'s own camera.
fn camera_at(position: [f32; 3]) -> SpaceCamera {
    let [x, y, z] = position;
    SpaceCamera {
        position,
        target: [x, y, z - 1.0],
        up: [0.0, 1.0, 0.0],
        projection: SpaceProjection::Orthographic {
            height: 2.0,
            near: 0.1,
            far: 100.0,
        },
    }
}

const FRONT: [f32; 3] = [0.0, 0.0, 5.0];

fn space(camera: Option<SpaceCamera>, members: Vec<SpaceMember>) -> LayerContent {
    LayerContent::Space {
        canvas: [64.0, 64.0],
        camera,
        lights: None,
        blend_space: None,
        shadows: None,
        members,
    }
}

/// A 64x64 scene whose one layer, `space`, is `content`.
fn scene_of(content: LayerContent) -> Scene {
    let mut scene = layer_on(empty_scene(64, 64), 0.0, 1.0);
    let layer = scene.layers.last_mut().unwrap();
    layer.id = "space".into();
    layer.content = content;
    scene
}

/// `content` drawn, and what the plugins were asked; `None` without a GPU.
fn render(content: LayerContent) -> Option<(Result<GpuFrame, GpuRenderError>, Asked)> {
    let mut renderer = renderer(transparent())?;
    let (members, asked) = Members::new();
    renderer.renderer = renderer.renderer.with_content_provider(members);
    Some((renderer.render(&scene_of(content)), asked))
}

fn drawn(content: LayerContent) -> Option<(GpuFrame, Asked)> {
    let (frame, asked) = render(content)?;
    Some((frame.unwrap(), asked))
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn red() -> Value {
    json!({ "color": [1, 0, 0, 1] })
}

fn blue() -> Value {
    json!({ "color": [0, 0, 1, 1] })
}

#[test]
fn the_nearer_member_hides_the_farther_by_position() {
    // The same members in the same order; only where they stand changes.
    for (red_z, blue_z, front) in [(0.0, -1.0, RED), (-1.0, 0.0, BLUE)] {
        let Some((frame, _)) = drawn(space(
            Some(camera_at(FRONT)),
            vec![
                at(member("red", "square", red()), [0.0, 0.0, red_z]),
                at(member("blue", "square", blue()), [0.0, 0.0, blue_z]),
            ],
        )) else {
            return;
        };
        assert_pixel(&frame, 32, 32, front);
        assert_pixel(&frame, 4, 4, CLEAR);
    }
}

#[test]
fn a_member_is_placed_and_scaled() {
    let mut placed = at(member("m", "square", Value::Null), [0.5, 0.0, 0.0]);
    placed.scale = 0.5;
    let Some((frame, _)) = drawn(space(Some(camera_at(FRONT)), vec![placed])) else {
        return;
    };
    // Half a metre wide about x = 0.5 m: pixels 40 to 56, and 24 to 40 down.
    assert_pixel(&frame, 48, 32, WHITE);
    assert_pixel(&frame, 42, 26, WHITE);
    assert_pixel(&frame, 54, 38, WHITE);
    for (x, y) in [(36, 32), (60, 32), (48, 20), (48, 44), (16, 32)] {
        assert_pixel(&frame, x, y, CLEAR);
    }
}

#[test]
fn a_member_is_turned() {
    // A quarter turn about +Y puts the square edge on to the camera.
    let half = std::f32::consts::FRAC_PI_4;
    let mut turned = member("m", "square", Value::Null);
    turned.rotation = [0.0, half.sin(), 0.0, half.cos()];
    let Some((frame, _)) = drawn(space(Some(camera_at(FRONT)), vec![turned])) else {
        return;
    };
    assert!(frame.pixels.iter().all(|&value| value == 0));
}

/// A member whose own camera is 1 m to its right, so that its square shows
/// 32 pixels left of the centre.
fn off_centre() -> Value {
    json!({ "camera": [1, 0, 5] })
}

#[test]
fn the_space_camera_outranks_a_members_offer() {
    let offer = || offering(member("m", "square", off_centre()), &[SpaceOffer::Camera]);
    let Some((frame, _)) = drawn(space(Some(camera_at(FRONT)), vec![offer()])) else {
        return;
    };
    assert_pixel(&frame, 32, 32, WHITE);
    // Without a camera of its own, the space takes the member's.
    let (frame, _) = drawn(space(None, vec![offer()])).unwrap();
    assert_pixel(&frame, 8, 32, WHITE);
    assert_pixel(&frame, 32, 32, CLEAR);
}

#[test]
fn a_declared_offer_supplies_the_camera_moved_by_its_placement() {
    // A member with nothing to draw, its camera at its own origin: where
    // the member stands is where the camera is.
    let camera = offering(
        at(
            member("camera", "nothing", json!({ "camera": [0, 0, 0] })),
            [1.0, 0.0, 5.0],
        ),
        &[SpaceOffer::Camera],
    );
    let Some((frame, _)) = drawn(space(
        None,
        vec![camera, member("m", "square", Value::Null)],
    )) else {
        return;
    };
    // Seen from 1 m to the right, the square is 32 pixels left of centre.
    assert_pixel(&frame, 8, 32, WHITE);
    assert_pixel(&frame, 40, 32, CLEAR);
}

#[test]
fn members_are_told_what_is_settled() {
    let members = vec![
        at(member("m", "square", Value::Null), [1.0, 0.0, 0.0]),
        offering(
            at(
                member("camera", "nothing", json!({ "camera": [0, 0, 0] })),
                FRONT,
            ),
            &[SpaceOffer::Camera],
        ),
    ];
    let Some((_, asked)) = drawn(space(None, members)) else {
        return;
    };
    let asked = asked.lock().unwrap();
    // The camera's supplier first, told the canvas alone; then the other,
    // told the camera in its own coordinates. Each once.
    let [(first, supplier), (second, other)] = &asked[..] else {
        panic!("expected two requests, got {asked:?}");
    };
    assert_eq!((first.as_str(), second.as_str()), ("nothing", "square"));
    let supplier = supplier.as_ref().unwrap();
    assert_eq!(supplier.canvas, [64.0, 64.0]);
    assert!(supplier.camera.is_none());
    let other = other.as_ref().unwrap();
    assert_eq!(other.canvas, [64.0, 64.0]);
    // 5 m in front of the space's origin, which is 1 m left of the member.
    let eye = camera_position(&other.camera.unwrap().view);
    for (axis, expected) in [-1.0, 0.0, 5.0].into_iter().enumerate() {
        assert!((eye[axis] - expected).abs() < 1e-5, "{eye:?}");
    }
    // The default lights, which nobody offered.
    assert_eq!(other.lights.as_ref().unwrap().directional.len(), 1);
}

#[test]
fn an_undeclared_camera_in_an_answer_is_ignored() {
    // As a plugin written before spaces answers: always with a camera.
    let Some((frame, _)) = drawn(space(
        Some(camera_at(FRONT)),
        vec![member("m", "square", off_centre())],
    )) else {
        return;
    };
    assert_pixel(&frame, 32, 32, WHITE);
    assert_pixel(&frame, 8, 32, CLEAR);
}

#[test]
fn a_space_without_a_camera_is_an_error() {
    let Some((frame, _)) = render(space(None, vec![member("m", "square", off_centre())])) else {
        return;
    };
    match frame {
        Err(GpuRenderError::InvalidSpace { layer, message }) => {
            assert_eq!(layer, "space");
            assert_eq!(
                message,
                "the space has no camera: give <Scene3D> a camera, or a member that offers one"
            );
        }
        other => panic!("expected an invalid space, got {:?}", other.map(|_| ())),
    }
}

#[test]
fn an_empty_space_is_transparent_and_needs_no_camera() {
    let Some((frame, asked)) = drawn(space(None, vec![])) else {
        return;
    };
    assert!(frame.pixels.iter().all(|&value| value == 0));
    assert!(asked.lock().unwrap().is_empty());
}

/// Why drawing `content` fails, and for which layer.
fn refused(content: LayerContent) -> Option<(String, String)> {
    match render(content)?.0 {
        Err(GpuRenderError::InvalidPluginContent { layer, message }) => Some((layer, message)),
        other => panic!(
            "expected invalid plugin content, got {:?}",
            other.map(|_| ())
        ),
    }
}

#[test]
fn a_meshes_member_and_a_broken_offer_are_errors_under_the_members_id() {
    let Some((layer, message)) = refused(space(
        Some(camera_at(FRONT)),
        vec![
            member("fine", "square", Value::Null),
            member("flat", "meshes", Value::Null),
        ],
    )) else {
        return;
    };
    assert_eq!(layer, "flat");
    assert_eq!(
        message,
        "a member of a 3D space must be a 3D scene; this plugin returned 2D meshes"
    );
    let offer = |offers: &[SpaceOffer]| offering(member("empty", "square", Value::Null), offers);
    let (layer, message) = refused(space(None, vec![offer(&[SpaceOffer::Camera])])).unwrap();
    assert_eq!(layer, "empty");
    assert_eq!(
        message,
        "the member offers the space's camera but its frame has none"
    );
    let (layer, message) = refused(space(
        Some(camera_at(FRONT)),
        vec![offer(&[SpaceOffer::Lights])],
    ))
    .unwrap();
    assert_eq!(layer, "empty");
    assert_eq!(
        message,
        "the member offers the space's lights but its frame has none"
    );
}

#[test]
fn default_lights_light_a_space_that_names_none() {
    let Some((frame, _)) = drawn(space(
        Some(camera_at(FRONT)),
        vec![member("m", "lit", Value::Null)],
    )) else {
        return;
    };
    // The default light travels along (−0.32, −0.77, −0.56), so N·L for the
    // square's +Z normal is 0.5566704: 197 sRGB-encoded.
    assert_pixel(&frame, 32, 32, [197, 197, 197, 255]);
}

#[test]
fn the_spaces_lights_outrank_an_offer_and_an_offer_the_default() {
    let lit = |lights: Option<SpaceLights>, data: Value, offers: &[SpaceOffer]| {
        let (frame, _) = drawn(LayerContent::Space {
            canvas: [64.0, 64.0],
            camera: Some(camera_at(FRONT)),
            lights,
            blend_space: None,
            shadows: None,
            members: vec![offering(member("m", "lit", data), offers)],
        })?;
        Some(pixel(&frame, 32, 32)[0])
    };
    // Travelling down −Y: N·L for the +Z normal is 0.
    let down = SpaceLights {
        directional: vec![SpaceLight {
            direction: [0.0, -1.0, 0.0],
            color: [1.0; 3],
            intensity: 1.0,
        }],
        ambient: [0.0; 3],
    };
    let offer = json!({ "lights": true });
    let Some(under_the_spaces) = lit(Some(down), offer.clone(), &[SpaceOffer::Lights]) else {
        return;
    };
    assert_eq!(under_the_spaces, 0);
    // The member's light travels down −Z, straight onto the square.
    assert_eq!(lit(None, offer.clone(), &[SpaceOffer::Lights]), Some(255));
    // Undeclared, it is not taken.
    assert_eq!(lit(None, offer, &[]), Some(197));
}

#[test]
fn draw_order_puts_a_stage_before_a_nearer_centred_dancer() {
    // Both blend and write depth, as every MMD material does. The stage is
    // 3 m wide, 2 m back, and its sort centre is nearer the camera than the
    // dancer's, so by distance it is drawn second and rejected behind the
    // dancer's half-clear square.
    let members = |stage_order| {
        let mut stage = at(
            member(
                "stage",
                "blend",
                json!({ "color": [0, 0, 1, 1], "center": [0, 0, 1] }),
            ),
            [0.0, 0.0, -2.0],
        );
        stage.scale = 3.0;
        stage.draw_order = stage_order;
        let dancer = at(
            member("dancer", "blend", json!({ "color": [1, 0, 0, 0.5] })),
            [0.0, 0.0, -1.0],
        );
        // The dancer first in the list: member order does not decide.
        vec![dancer, stage]
    };
    let Some((frame, _)) = drawn(space(Some(camera_at(FRONT)), members(0))) else {
        return;
    };
    // Half red over nothing.
    assert_pixel(&frame, 32, 32, [128, 0, 0, 128]);
    assert_pixel(&frame, 4, 4, BLUE);
    let (frame, _) = drawn(space(Some(camera_at(FRONT)), members(-1))).unwrap();
    // Half red over blue, blended in linear light.
    assert_pixel(&frame, 32, 32, [188, 0, 188, 255]);
    assert_pixel(&frame, 4, 4, BLUE);
}

#[test]
fn two_members_of_one_model_show_their_own_poses() {
    let Some((frame, asked)) = drawn(space(
        Some(camera_at(FRONT)),
        vec![
            member("left", "skinned", json!({ "joint": -0.75 })),
            member("right", "skinned", json!({ "joint": 0.75 })),
        ],
    )) else {
        return;
    };
    // One model, asked for two frames.
    assert_eq!(asked.lock().unwrap().len(), 2);
    assert_pixel(&frame, 8, 32, WHITE);
    assert_pixel(&frame, 56, 32, WHITE);
    assert_pixel(&frame, 32, 32, CLEAR);
}

#[test]
fn a_model_keeps_no_more_instances_than_its_last_render_drew() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    let (members, _) = Members::new();
    renderer.renderer = renderer.renderer.with_content_provider(members);
    let twins = |count: usize| {
        scene_of(space(
            Some(camera_at(FRONT)),
            (0..count)
                .map(|index| {
                    member(
                        &format!("m{index}"),
                        "skinned",
                        json!({ "joint": index as f64 * 0.1 }),
                    )
                })
                .collect(),
        ))
    };
    renderer.render(&twins(3)).unwrap();
    let after_three = renderer.meshes.scene_frames.allocations;
    renderer.render(&twins(3)).unwrap();
    // The same space again makes nothing new.
    assert_eq!(renderer.meshes.scene_frames.allocations, after_three);
    let frame = renderer.render(&twins(1)).unwrap();
    assert_pixel(&frame, 32, 32, WHITE);
}

#[test]
fn a_model_in_two_spaces_keeps_the_most_instances_either_drew() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    let (members, _) = Members::new();
    renderer.renderer = renderer.renderer.with_content_provider(members);
    let twins = |count: usize| -> Vec<SpaceMember> {
        (0..count)
            .map(|index| {
                member(
                    &format!("m{index}"),
                    "skinned",
                    json!({ "joint": index as f64 * 0.1 }),
                )
            })
            .collect()
    };
    // One space of three members and one of one, in each render: the
    // second does not shrink what the first made, so nothing is made again.
    let mut scene = scene_of(space(Some(camera_at(FRONT)), twins(3)));
    let mut second = scene.layers[0].clone();
    second.id = "second".into();
    second.content = space(Some(camera_at(FRONT)), twins(1));
    scene.layers.push(second);
    renderer.render(&scene).unwrap();
    assert_eq!(renderer.meshes.instance_counts(), [3]);
    renderer.render(&scene).unwrap();
    assert_eq!(renderer.meshes.instance_counts(), [3]);
    // A render that draws it alone lets the other two go.
    renderer
        .render(&scene_of(space(Some(camera_at(FRONT)), twins(1))))
        .unwrap();
    assert_eq!(renderer.meshes.instance_counts(), [1]);
}

#[test]
fn measuring_a_space_asks_no_plugin() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    let (members, asked) = Members::new();
    renderer.renderer = renderer.renderer.with_content_provider(members);
    // Turned in perspective, the layer is measured before it is drawn.
    let mut scene = scene_of(space(
        Some(camera_at(FRONT)),
        vec![
            member("a", "square", red()),
            at(member("b", "square", blue()), [0.0, 0.0, -1.0]),
        ],
    ));
    let layer = scene.layers.pop().unwrap();
    scene
        .layers
        .push(transform_3d::in_perspective(layer, 0.0, 30.0, 400.0));
    renderer.render(&scene).unwrap();
    assert_eq!(asked.lock().unwrap().len(), 2);
}

#[test]
fn a_lone_scene_layer_is_asked_without_space() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    let (members, asked) = Members::new();
    renderer.renderer = renderer.renderer.with_content_provider(members);
    let mut scene = scene_of(LayerContent::Plugin {
        plugin: "square".into(),
        assets: BTreeMap::new(),
        time: 0.0,
        data: json!({ "camera": [0, 0, 5] }),
    });
    scene.layers[0].id = "alone".into();
    let frame = renderer.render(&scene).unwrap();
    assert_pixel(&frame, 32, 32, WHITE);
    assert_eq!(*asked.lock().unwrap(), [("square".to_owned(), None)]);
}

#[test]
fn the_same_member_in_two_spaces_is_asked_for_each() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    let (members, asked) = Members::new();
    renderer.renderer = renderer.renderer.with_content_provider(members);
    // Two layers, the same member and data, different cameras: the answers
    // are not shared, since each space tells its member its own camera.
    let mut scene = scene_of(space(
        Some(camera_at(FRONT)),
        vec![member("m", "square", Value::Null)],
    ));
    let mut second = scene.layers[0].clone();
    second.id = "second".into();
    second.content = space(
        Some(camera_at([1.0, 0.0, 5.0])),
        vec![member("n", "square", Value::Null)],
    );
    scene.layers.push(second);
    renderer.render(&scene).unwrap();
    assert_eq!(asked.lock().unwrap().len(), 2);
}

// The blend space: linear or sRGB-encoded values.

/// What `blend` draws at the canvas's centre for `members` seen from
/// `FRONT`: red, as every channel is the same in these tests.
fn centre(blend: Option<BlendSpace>, members: Vec<SpaceMember>) -> Option<u8> {
    let (frame, _) = drawn(LayerContent::Space {
        canvas: [64.0, 64.0],
        camera: Some(camera_at(FRONT)),
        lights: None,
        blend_space: blend,
        shadows: None,
        members,
    })?;
    let [red, green, blue, alpha] = pixel(&frame, 32, 32);
    assert_eq!(
        (red, alpha),
        (green, 255),
        "{:?}",
        [red, green, blue, alpha]
    );
    assert_eq!(red, blue);
    Some(red)
}

#[track_caller]
fn assert_grey(actual: u8, expected: u8) {
    assert!(actual.abs_diff(expected) <= 1, "{actual}, not {expected}");
}

/// Half-clear white 1 m in front of opaque black, both of plugins whose
/// names end in `suffix`.
fn white_over_black(suffix: &str) -> Vec<SpaceMember> {
    vec![
        member(
            "black",
            &format!("square{suffix}"),
            json!({ "color": [0, 0, 0, 1] }),
        ),
        at(
            member(
                "white",
                &format!("blend{suffix}"),
                json!({ "color": [1, 1, 1, 0.5] }),
            ),
            [0.0, 0.0, 1.0],
        ),
    ]
}

#[test]
fn a_space_blends_in_its_members_colour_space_or_its_own() {
    // Half white over black is half grey: 0.5 as a linear value is 188
    // encoded; as an encoded value it is 128.
    let Some(linear) = centre(None, white_over_black("")) else {
        return;
    };
    assert_grey(linear, 188);
    assert_grey(centre(None, white_over_black("-encoded")).unwrap(), 128);
    // The space's own choice outranks its members'.
    let encoded = Some(BlendSpace::Encoded);
    assert_grey(centre(encoded, white_over_black("")).unwrap(), 128);
    let linear = Some(BlendSpace::Linear);
    assert_grey(centre(linear, white_over_black("-encoded")).unwrap(), 188);
    // Members that disagree blend linear values.
    let mixed = vec![
        member("black", "square", json!({ "color": [0, 0, 0, 1] })),
        at(
            member("white", "blend-encoded", json!({ "color": [1, 1, 1, 0.5] })),
            [0.0, 0.0, 1.0],
        ),
    ];
    assert_grey(centre(None, mixed).unwrap(), 188);
}

#[test]
fn opaque_colours_are_the_same_in_either_space() {
    // A linear model's 0.5 is 188 encoded, and an encoded model's 0.5 is
    // 128, whichever space they are drawn in.
    let grey = json!({ "color": [0.5, 0.5, 0.5, 1] });
    for blend in [None, Some(BlendSpace::Linear), Some(BlendSpace::Encoded)] {
        let Some(linear) = centre(blend, vec![member("m", "square", grey.clone())]) else {
            return;
        };
        assert_grey(linear, 188);
        let encoded = centre(blend, vec![member("m", "square-encoded", grey.clone())]);
        assert_grey(encoded.unwrap(), 128);
    }
}

#[test]
fn an_encoded_model_reads_its_srgb_texture_bytes() {
    // The material returns its texel doubled, which shows what it read of
    // an sRGB texture of 64: an encoded model the byte itself (64 doubled
    // is 128), a linear one the decoded 0.0513 (doubled, 90 encoded).
    let Some(encoded) = centre(None, vec![member("m", "texel-encoded", Value::Null)]) else {
        return;
    };
    assert_grey(encoded, 128);
    assert_grey(
        centre(None, vec![member("m", "texel", Value::Null)]).unwrap(),
        90,
    );
}

#[test]
fn a_scene_alone_blends_in_its_own_colour_space() {
    let Some(mut renderer) = renderer(transparent()) else {
        return;
    };
    let (members, _) = Members::new();
    renderer.renderer = renderer.renderer.with_content_provider(members);
    // Half-clear white over nothing: its colour is what the model returned.
    let mut alone = |plugin: &str| {
        let scene = scene_of(LayerContent::Plugin {
            plugin: plugin.into(),
            assets: BTreeMap::new(),
            time: 0.0,
            data: json!({ "camera": [0, 0, 5], "color": [0.5, 0.5, 0.5, 1] }),
        });
        pixel(&renderer.render(&scene).unwrap(), 32, 32)[0]
    };
    assert_grey(alone("square"), 188);
    assert_grey(alone("square-encoded"), 128);
}
