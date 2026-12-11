//! A shared 3D space's arithmetic: where a member stands, and whose camera
//! and lights the space is drawn with. See
//! `docs/handoff/2026-12-09-shared-3d-space.md`.
//!
//! Matrices are column-major, the space is right-handed with +Y up, and a
//! camera looks down its −Z, as scene content's are.

use crate::scene::{multiply, transform_point};
use celesta_composition::{
    BlendSpace, SpaceCamera, SpaceLight, SpaceLights, SpaceMember, SpaceOffer, SpaceProjection,
};
use celesta_plugin::{
    Bounds, Camera, ColorOutput, DirectionalLight, Lights, Projection, ShadowProjection,
};

type Vec3 = [f64; 3];

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalized(a: Vec3) -> Option<Vec3> {
    let length = dot(a, a).sqrt();
    (length.is_finite() && length > 0.0).then(|| a.map(|value| value / length))
}

/// The rotation `rotation` (`x, y, z, w`, of any length above 0) turns by,
/// as the columns it takes the axes to. The identity for no length, which a
/// member's rotation never has.
fn rotation_columns(rotation: [f32; 4]) -> [Vec3; 3] {
    let [x, y, z, w] = rotation.map(f64::from);
    let length = (x * x + y * y + z * z + w * w).sqrt();
    if !(length.is_finite() && length > 0.0) {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let [x, y, z, w] = [x, y, z, w].map(|value| value / length);
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + z * w),
            2.0 * (x * z - y * w),
        ],
        [
            2.0 * (x * y - z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + x * w),
        ],
        [
            2.0 * (x * z + y * w),
            2.0 * (y * z - x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

fn turned(columns: &[Vec3; 3], vector: [f32; 3]) -> [f32; 3] {
    let vector = vector.map(f64::from);
    std::array::from_fn(|row| {
        (0..3)
            .map(|column| columns[column][row] * vector[column])
            .sum::<f64>() as f32
    })
}

/// A rotation's inverse: its transpose.
fn transposed(columns: &[Vec3; 3]) -> [Vec3; 3] {
    std::array::from_fn(|column| std::array::from_fn(|row| columns[row][column]))
}

/// Where a member stands: `T·R·S` of its position, rotation (`x, y, z, w`),
/// and uniform scale, taking the member's coordinates to the space's.
pub(crate) fn placement(position: [f32; 3], rotation: [f32; 4], scale: f32) -> [f32; 16] {
    let columns = rotation_columns(rotation);
    let mut matrix = [0.0; 16];
    for (column, axis) in columns.iter().enumerate() {
        for (row, value) in axis.iter().enumerate() {
            matrix[column * 4 + row] = (value * f64::from(scale)) as f32;
        }
    }
    matrix[12..15].copy_from_slice(&position);
    matrix[15] = 1.0;
    matrix
}

/// A placement's uniform scale, and the placement without it (`T·R`).
fn unscaled(placement: &[f32; 16]) -> (f32, [f32; 16]) {
    let scale = (0..3)
        .map(|row| f64::from(placement[row]).powi(2))
        .sum::<f64>()
        .sqrt() as f32;
    let mut rigid = *placement;
    for value in &mut rigid[..12] {
        *value /= scale;
    }
    for row in [3, 7, 11] {
        rigid[row] = 0.0;
    }
    (scale, rigid)
}

/// The inverse of a rigid matrix (a rotation, then a translation).
fn rigid_inverse(matrix: &[f32; 16]) -> [f32; 16] {
    let mut inverse = [0.0; 16];
    for column in 0..3 {
        for row in 0..3 {
            inverse[column * 4 + row] = matrix[row * 4 + column];
        }
    }
    let translation = [matrix[12], matrix[13], matrix[14]].map(f64::from);
    for row in 0..3 {
        inverse[12 + row] = -(0..3)
            .map(|k| f64::from(matrix[row * 4 + k]) * translation[k])
            .sum::<f64>() as f32;
    }
    inverse[15] = 1.0;
    inverse
}

fn scaled_projection(projection: Projection, by: f32) -> Projection {
    match projection {
        Projection::Perspective { yfov, near, far } => Projection::Perspective {
            yfov,
            near: near * by,
            far: far * by,
        },
        Projection::Orthographic { height, near, far } => Projection::Orthographic {
            height: height * by,
            near: near * by,
            far: far * by,
        },
    }
}

/// A camera given in a member's coordinates, in the space's. The camera
/// moves and turns with its member, and its distances (where it stands from
/// the member's origin, its depth range, an orthographic height) grow with
/// the member's scale; the view itself stays unscaled, so the space is
/// seen at its own size.
pub(crate) fn camera_to_space(camera: &Camera, placement: &[f32; 16]) -> Camera {
    let (scale, rigid) = unscaled(placement);
    let mut view = camera.view;
    for value in &mut view[12..15] {
        *value *= scale;
    }
    Camera {
        view: multiply(&view, &rigid_inverse(&rigid)),
        projection: scaled_projection(camera.projection, scale),
    }
}

/// The space's camera in a member's coordinates: `camera_to_space`'s
/// inverse.
pub(crate) fn camera_to_member(camera: &Camera, placement: &[f32; 16]) -> Camera {
    let (scale, rigid) = unscaled(placement);
    let mut view = multiply(&camera.view, &rigid);
    for value in &mut view[12..15] {
        *value /= scale;
    }
    Camera {
        view,
        projection: scaled_projection(camera.projection, 1.0 / scale),
    }
}

fn lights_turned(lights: &Lights, columns: &[Vec3; 3], identity: bool) -> Lights {
    let mut ambient = lights.ambient;
    if !identity {
        // Only the flat term is the same from every side: the others would
        // have to be turned as spherical harmonics are. What they add on
        // average over every direction stays: a third of the z² term
        // (`ambient_light`'s basis); the rest average to 0.
        let z_squared = ambient[6];
        for (flat, z) in ambient[3].iter_mut().zip(z_squared) {
            *flat += z / 3.0;
        }
        for (index, coefficient) in ambient.iter_mut().enumerate() {
            if index != 3 {
                *coefficient = [0.0; 3];
            }
        }
    }
    Lights {
        directional: lights
            .directional
            .iter()
            .map(|light| DirectionalLight {
                direction: turned(columns, light.direction),
                ..*light
            })
            .collect(),
        ambient,
    }
}

fn is_identity(columns: &[Vec3; 3]) -> bool {
    *columns == [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

/// Lights given in a member's coordinates, in the space's: their
/// directions turned by the member's `rotation`. The ambient is kept whole
/// when the rotation is the identity; otherwise only its flat term
/// (`ambient[3]`) is kept, with the others' mean over every direction.
pub(crate) fn lights_to_space(lights: &Lights, rotation: [f32; 4]) -> Lights {
    let columns = rotation_columns(rotation);
    lights_turned(lights, &columns, is_identity(&columns))
}

/// The space's lights in a member's coordinates: `lights_to_space`'s
/// inverse, but for the ambient terms that one drops.
pub(crate) fn lights_to_member(lights: &Lights, rotation: [f32; 4]) -> Lights {
    let columns = rotation_columns(rotation);
    lights_turned(lights, &transposed(&columns), is_identity(&columns))
}

/// The camera a space names: at `position`, looking at `target`. Why it
/// sees nothing, otherwise.
pub(crate) fn camera_of(camera: &SpaceCamera) -> Result<Camera, String> {
    let position = camera.position.map(f64::from);
    let target = camera.target.map(f64::from);
    let toward = std::array::from_fn(|axis| target[axis] - position[axis]);
    let Some(forward) = normalized(toward) else {
        return Err("the space's camera needs a target away from its position".to_owned());
    };
    // Looking along `up`, any side does.
    let right = normalized(cross(forward, camera.up.map(f64::from)))
        .or_else(|| normalized(cross(forward, [0.0, 0.0, -1.0])))
        .or_else(|| normalized(cross(forward, [1.0, 0.0, 0.0])))
        .ok_or_else(|| "the space's camera has no direction".to_owned())?;
    let up = cross(right, forward);
    let back = forward.map(|value| -value);
    let mut view = [0.0; 16];
    for (row, axis) in [right, up, back].iter().enumerate() {
        for column in 0..3 {
            view[column * 4 + row] = axis[column] as f32;
        }
        view[12 + row] = -dot(*axis, position) as f32;
    }
    view[15] = 1.0;
    if !view.iter().all(|value| value.is_finite()) {
        return Err("the space's camera is not finite".to_owned());
    }
    let range = |near: f32, far: f32| {
        (near > 0.0 && near < far && far.is_finite()).then_some(()).ok_or_else(|| {
            format!("the space's camera near is {near} and far {far}: they must be finite, with 0 < near < far")
        })
    };
    let projection = match camera.projection {
        SpaceProjection::Perspective { fov, near, far } => {
            if !(fov > 0.0 && fov < 180.0) {
                return Err(format!(
                    "the space's camera fov is {fov}: degrees between 0 and 180"
                ));
            }
            range(near, far)?;
            Projection::Perspective {
                yfov: fov.to_radians(),
                near,
                far,
            }
        }
        SpaceProjection::Orthographic { height, near, far } => {
            if !(height > 0.0 && height.is_finite()) {
                return Err(format!(
                    "the space's camera height is {height}: metres above 0"
                ));
            }
            range(near, far)?;
            Projection::Orthographic { height, near, far }
        }
    };
    Ok(Camera { view, projection })
}

/// The lights a space names, its flat ambient as the constant term.
pub(crate) fn lights_of(lights: &SpaceLights) -> Lights {
    let mut ambient = [[0.0; 3]; 9];
    ambient[3] = lights.ambient;
    Lights {
        directional: lights
            .directional
            .iter()
            .map(|light: &SpaceLight| DirectionalLight {
                direction: light.direction,
                color: light.color,
                intensity: light.intensity,
            })
            .collect(),
        ambient,
    }
}

/// The lights of a space that names none and is offered none: Unity's
/// default directional light (rotation (50°, 150°, 0°), sRGB (255, 244,
/// 214)) and its default ambient colour (sRGB (54, 58, 66)), in linear
/// colour.
pub(crate) fn default_lights() -> Lights {
    let mut ambient = [[0.0; 3]; 9];
    ambient[3] = [0.0368895, 0.0423114, 0.0544803];
    Lights {
        directional: vec![DirectionalLight {
            direction: [-0.3213938, -0.7660444, -0.5566704],
            color: [1.0, 0.9046612, 0.6724432],
            intensity: 1.0,
        }],
        ambient,
    }
}

/// The values a space blends its members' colours in: its own choice;
/// else the one all its members' materials return; else, when they differ
/// or there are none, linear.
pub(crate) fn blend_space(prop: Option<BlendSpace>, members: &[ColorOutput]) -> BlendSpace {
    prop.unwrap_or_else(|| {
        let encoded =
            !members.is_empty() && members.iter().all(|output| *output == ColorOutput::Encoded);
        if encoded {
            BlendSpace::Encoded
        } else {
            BlendSpace::Linear
        }
    })
}

/// The box of `bounds` (a member's own coordinates) in the space: the box
/// that holds its eight corners moved by `placement`.
pub(crate) fn bounds_to_space(bounds: &Bounds, placement: &[f32; 16]) -> Bounds {
    let mut moved = Bounds {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };
    for corner in 0..8 {
        let point = transform_point(
            placement,
            std::array::from_fn(|axis| {
                if corner >> axis & 1 == 0 {
                    bounds.min[axis]
                } else {
                    bounds.max[axis]
                }
            }),
        );
        for (axis, at) in point.into_iter().enumerate() {
            moved.min[axis] = moved.min[axis].min(at);
            moved.max[axis] = moved.max[axis].max(at);
        }
    }
    moved
}

/// A shadow projection given in a member's coordinates, in the space's:
/// `view_projection × placement⁻¹`, so that a point of the space is taken
/// where the member's own point it came from is.
pub(crate) fn shadow_to_space(
    shadow: &ShadowProjection,
    placement: &[f32; 16],
) -> ShadowProjection {
    let (scale, rigid) = unscaled(placement);
    let mut inverse = rigid_inverse(&rigid);
    // `(T·R·S)⁻¹ = S⁻¹·(T·R)⁻¹`: the rows of the rigid inverse, shrunk.
    for column in 0..4 {
        for row in 0..3 {
            inverse[column * 4 + row] /= scale;
        }
    }
    ShadowProjection {
        view_projection: multiply(&shadow.view_projection, &inverse),
        size: shadow.size,
    }
}

/// How far a fitted shadow map reaches past what it holds, of its extent on
/// each axis: what keeps a caster at the box's face inside the map.
const FIT_MARGIN: f64 = 0.01;

/// An orthographic shadow projection along `direction` (where the light
/// travels) that holds every one of `bounds` (the space's coordinates),
/// depth 0 at the side the light comes from. `None` with nothing to hold,
/// no direction, or bounds that are not finite.
pub(crate) fn fit_shadow(
    direction: [f32; 3],
    bounds: &[Bounds],
    size: u32,
) -> Option<ShadowProjection> {
    let finite = |bounds: &Bounds| {
        bounds
            .min
            .iter()
            .chain(&bounds.max)
            .all(|value| value.is_finite())
    };
    if bounds.is_empty() || !bounds.iter().all(finite) {
        return None;
    }
    let forward = normalized(direction.map(f64::from))?;
    // Any up does, as long as the light does not travel along it.
    let right = normalized(cross(forward, [0.0, 1.0, 0.0]))
        .filter(|_| forward[1].abs() < 0.999)
        .or_else(|| normalized(cross(forward, [0.0, 0.0, 1.0])))?;
    let up = cross(right, forward);
    let axes = [right, up, forward];
    let mut least = [f64::INFINITY; 3];
    let mut most = [f64::NEG_INFINITY; 3];
    for bounds in bounds {
        for corner in 0..8 {
            let point: Vec3 = std::array::from_fn(|axis| {
                f64::from(if corner >> axis & 1 == 0 {
                    bounds.min[axis]
                } else {
                    bounds.max[axis]
                })
            });
            for (axis, along) in axes.iter().enumerate() {
                let at = dot(*along, point);
                least[axis] = least[axis].min(at);
                most[axis] = most[axis].max(at);
            }
        }
    }
    if !least.iter().chain(&most).all(|value| value.is_finite()) {
        return None;
    }
    // Row `k` of the matrix takes a point to `scale × (axis·p) + offset`:
    // −1 to 1 across and up, 0 to 1 in depth.
    let mut matrix = [0.0_f32; 16];
    for axis in 0..3 {
        let extent = (most[axis] - least[axis]).max(1e-3);
        let (from, to) = (
            least[axis] - extent * FIT_MARGIN,
            most[axis] + extent * FIT_MARGIN,
        );
        let (scale, offset) = if axis == 2 {
            (1.0 / (to - from), -from / (to - from))
        } else {
            (2.0 / (to - from), -(to + from) / (to - from))
        };
        for column in 0..3 {
            matrix[column * 4 + axis] = (scale * axes[axis][column]) as f32;
        }
        matrix[12 + axis] = offset as f32;
    }
    matrix[15] = 1.0;
    Some(ShadowProjection {
        view_projection: matrix,
        size,
    })
}

/// Where a space's shadow projection comes from: the space's own; else the
/// first member, in order, that declares the offer; else (`Default`)
/// Celesta's fit around the members.
pub(crate) fn shadow_source(has_projection: bool, members: &[SpaceMember]) -> Source {
    if has_projection {
        return Source::Space;
    }
    members
        .iter()
        .position(|member| member.offers.contains(&SpaceOffer::Shadow))
        .map_or(Source::Default, Source::Member)
}

/// Where a space's camera or lights come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// The space's own.
    Space,
    /// The member at this index, which declared the offer.
    Member(usize),
    /// Neither: `default_lights`.
    Default,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sources {
    /// `None` when the space has no camera and no member offers one.
    pub(crate) camera: Option<Source>,
    pub(crate) lights: Source,
}

/// Who supplies a space's camera and lights: the space, when it has its
/// own; else the first member, in order, that declares the offer; else,
/// for the lights, the default. And the order to ask the members in: the
/// camera's supplier, then the lights', then the rest in member order, so
/// that only the camera's supplier is asked without a camera.
pub(crate) fn sources(
    has_camera: bool,
    has_lights: bool,
    members: &[SpaceMember],
) -> (Sources, Vec<usize>) {
    let offering = |offer| {
        members
            .iter()
            .position(|member| member.offers.contains(&offer))
            .map(Source::Member)
    };
    let sources = Sources {
        camera: if has_camera {
            Some(Source::Space)
        } else {
            offering(SpaceOffer::Camera)
        },
        lights: if has_lights {
            Source::Space
        } else {
            offering(SpaceOffer::Lights).unwrap_or(Source::Default)
        },
    };
    let mut order = Vec::with_capacity(members.len());
    for source in [sources.camera, Some(sources.lights)] {
        if let Some(Source::Member(index)) = source
            && !order.contains(&index)
        {
            order.push(index);
        }
    }
    for index in 0..members.len() {
        if !order.contains(&index) {
            order.push(index);
        }
    }
    (sources, order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::camera_position;
    use celesta_composition::{SpaceMemberContent, SpaceProjection};
    use celesta_plugin::{DirectionalLight, Projection};

    const IDENTITY: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ];
    const NO_TURN: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

    /// A quarter turn about +Y: +X goes to −Z.
    fn quarter_turn() -> [f32; 4] {
        let half = std::f32::consts::FRAC_PI_4;
        [0.0, half.sin(), 0.0, half.cos()]
    }

    fn near(a: &[f32], b: &[f32], tolerance: f32) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= tolerance)
    }

    fn camera(view: [f32; 16]) -> Camera {
        Camera {
            view,
            projection: Projection::Perspective {
                yfov: 1.0,
                near: 0.1,
                far: 100.0,
            },
        }
    }

    fn member(offers: &[SpaceOffer]) -> SpaceMember {
        SpaceMember {
            id: "m".into(),
            content: SpaceMemberContent::Plugin {
                plugin: "p".into(),
                assets: Default::default(),
                time: 0.0,
                data: serde_json::Value::Null,
            },
            position: [0.0; 3],
            rotation: NO_TURN,
            scale: 1.0,
            draw_order: 0,
            offers: offers.to_vec(),
        }
    }

    #[test]
    fn placement_composes_translation_rotation_scale() {
        let matrix = placement([1.0, 2.0, 3.0], quarter_turn(), 2.0);
        // Scaled to (2, 0, 0), turned to (0, 0, −2), moved to (1, 2, 1).
        let moved = transform_point(&matrix, [1.0, 0.0, 0.0]);
        assert!(near(&moved, &[1.0, 2.0, 1.0], 1e-6), "{moved:?}");
        assert_eq!(placement([0.0; 3], NO_TURN, 1.0), IDENTITY);
        // A quaternion that is not unit turns as its direction does.
        let long = quarter_turn().map(|value| value * 3.0);
        assert!(near(&placement([1.0, 2.0, 3.0], long, 2.0), &matrix, 1e-6));
    }

    #[test]
    fn a_camera_goes_to_the_space_and_back() {
        let mut view = IDENTITY;
        view[12] = 0.5;
        view[14] = -4.0;
        let given = camera(view);
        let placed = placement([1.0, 2.0, 3.0], quarter_turn(), 2.0);
        let back = camera_to_member(&camera_to_space(&given, &placed), &placed);
        assert!(near(&back.view, &given.view, 1e-5), "{:?}", back.view);
        assert_eq!(back.projection, given.projection);
    }

    #[test]
    fn a_member_camera_moves_with_its_member() {
        // At the member's origin, looking down −Z.
        let placed = placement([5.0, 0.0, 0.0], NO_TURN, 1.0);
        let in_space = camera_to_space(&camera(IDENTITY), &placed);
        let eye = camera_position(&in_space.view).map(|value| value as f32);
        assert!(near(&eye, &[5.0, 0.0, 0.0], 1e-6), "{eye:?}");
        // The view stays rigid under a scaled member: a point one metre in
        // front of the eye is one metre in front in view space.
        let scaled = placement([5.0, 0.0, 0.0], NO_TURN, 4.0);
        let in_space = camera_to_space(&camera(IDENTITY), &scaled);
        let ahead = transform_point(&in_space.view, [5.0, 0.0, -1.0]);
        assert!(near(&ahead, &[0.0, 0.0, -1.0], 1e-6), "{ahead:?}");
    }

    #[test]
    fn lights_turn_with_the_member_and_keep_only_flat_ambient_when_turned() {
        let mut ambient = [[0.0; 3]; 9];
        ambient[0] = [1.0; 3];
        ambient[3] = [0.25; 3];
        let lights = Lights {
            directional: vec![DirectionalLight {
                direction: [0.0, 0.0, -1.0],
                color: [1.0, 0.5, 0.25],
                intensity: 2.0,
            }],
            ambient,
        };
        let turned = lights_to_space(&lights, quarter_turn());
        let light = turned.directional[0];
        assert!(
            near(&light.direction, &[-1.0, 0.0, 0.0], 1e-6),
            "{:?}",
            light.direction
        );
        assert_eq!((light.color, light.intensity), ([1.0, 0.5, 0.25], 2.0));
        let mut flat = [[0.0; 3]; 9];
        flat[3] = [0.25; 3];
        assert_eq!(turned.ambient, flat);
        // The z² term's mean over every direction, a third of it, stays in
        // the flat term; x² − y²'s mean is 0.
        let mut squares = [[0.0; 3]; 9];
        squares[6] = [0.75; 3];
        squares[8] = [0.5; 3];
        let turned_squares = lights_to_space(
            &Lights {
                directional: vec![],
                ambient: squares,
            },
            quarter_turn(),
        );
        let mut mean = [[0.0; 3]; 9];
        mean[3] = [0.25; 3];
        assert_eq!(turned_squares.ambient, mean);
        // Unturned, the ambient is whole.
        assert_eq!(lights_to_space(&lights, NO_TURN), lights);
        // And back.
        let back = lights_to_member(&turned, quarter_turn());
        assert!(near(
            &back.directional[0].direction,
            &[0.0, 0.0, -1.0],
            1e-6
        ));
    }

    #[test]
    fn the_space_prop_outranks_offers_and_the_first_offer_wins() {
        use SpaceOffer::{Camera, Lights};
        let members = [member(&[]), member(&[Camera]), member(&[Camera, Lights])];
        assert_eq!(
            sources(false, false, &members),
            (
                Sources {
                    camera: Some(Source::Member(1)),
                    lights: Source::Member(2),
                },
                vec![1, 2, 0]
            )
        );
        assert_eq!(
            sources(true, false, &members),
            (
                Sources {
                    camera: Some(Source::Space),
                    lights: Source::Member(2),
                },
                vec![2, 0, 1]
            )
        );
        // The camera's supplier is asked first, so only it is asked without
        // a camera.
        let members = [member(&[Lights]), member(&[Camera])];
        assert_eq!(sources(false, false, &members).1, [1, 0]);
        let members = [member(&[])];
        assert_eq!(
            sources(false, true, &members),
            (
                Sources {
                    camera: None,
                    lights: Source::Space,
                },
                vec![0]
            )
        );
        assert_eq!(sources(true, false, &members).0.lights, Source::Default);
        assert_eq!(sources(true, true, &[]).1, [0usize; 0]);
    }

    #[test]
    fn a_space_camera_looks_at_its_target() {
        let given = |position, target, projection| SpaceCamera {
            position,
            target,
            up: [0.0, 1.0, 0.0],
            projection,
        };
        let lens = SpaceProjection::Perspective {
            fov: 30.0,
            near: 0.01,
            far: 100.0,
        };
        let camera = camera_of(&given([0.0, 1.0, 5.0], [0.0, 1.0, 0.0], lens)).unwrap();
        assert_eq!(
            camera.projection,
            Projection::Perspective {
                yfov: 30.0_f32.to_radians(),
                near: 0.01,
                far: 100.0,
            }
        );
        let target = transform_point(&camera.view, [0.0, 1.0, 0.0]);
        assert!(near(&target, &[0.0, 0.0, -5.0], 1e-6), "{target:?}");
        // +X stays to the right and +Y up.
        let right = transform_point(&camera.view, [1.0, 2.0, 0.0]);
        assert!(near(&right, &[1.0, 1.0, -5.0], 1e-6), "{right:?}");
        let ortho = SpaceProjection::Orthographic {
            height: 2.0,
            near: 0.1,
            far: 10.0,
        };
        assert_eq!(
            camera_of(&given([0.0, 0.0, 1.0], [0.0; 3], ortho))
                .unwrap()
                .projection,
            Projection::Orthographic {
                height: 2.0,
                near: 0.1,
                far: 10.0,
            }
        );
        // Looking straight down still has an up.
        let down = camera_of(&given([0.0, 3.0, 0.0], [0.0; 3], lens)).unwrap();
        let below = transform_point(&down.view, [0.0; 3]);
        assert!(near(&below, &[0.0, 0.0, -3.0], 1e-6), "{below:?}");

        let refused = |camera: SpaceCamera| camera_of(&camera).unwrap_err();
        assert!(refused(given([1.0; 3], [1.0; 3], lens)).contains("target"));
        for fov in [0.0, 180.0, f32::NAN] {
            let lens = SpaceProjection::Perspective {
                fov,
                near: 0.01,
                far: 100.0,
            };
            assert!(refused(given([0.0, 0.0, 1.0], [0.0; 3], lens)).contains("fov"));
        }
        for (near, far) in [(0.0, 100.0), (2.0, 1.0), (0.1, f32::INFINITY)] {
            let lens = SpaceProjection::Perspective {
                fov: 30.0,
                near,
                far,
            };
            assert!(refused(given([0.0, 0.0, 1.0], [0.0; 3], lens)).contains("near"));
        }
        let flat = SpaceProjection::Orthographic {
            height: 0.0,
            near: 0.1,
            far: 10.0,
        };
        assert!(refused(given([0.0, 0.0, 1.0], [0.0; 3], flat)).contains("height"));
    }

    fn bounds(min: [f32; 3], max: [f32; 3]) -> Bounds {
        Bounds { min, max }
    }

    fn corners(bounds: &Bounds) -> Vec<[f32; 3]> {
        (0..8)
            .map(|corner| {
                std::array::from_fn(|axis| {
                    if corner >> axis & 1 == 0 {
                        bounds.min[axis]
                    } else {
                        bounds.max[axis]
                    }
                })
            })
            .collect()
    }

    /// `point` in `shadow`'s clip space: x, y, and depth.
    fn projected(shadow: &ShadowProjection, point: [f32; 3]) -> [f32; 3] {
        transform_point(&shadow.view_projection, point)
    }

    #[test]
    fn the_fit_holds_the_bounds() {
        // A light travelling straight down, a box 2 m a side on the ground.
        let held = bounds([-1.0, 0.0, -1.0], [1.0, 2.0, 1.0]);
        let shadow = fit_shadow([0.0, -1.0, 0.0], &[held], 1024).unwrap();
        assert_eq!(shadow.size, 1024);
        for corner in corners(&held) {
            let [x, y, depth] = projected(&shadow, corner);
            assert!(x.abs() <= 1.0 && y.abs() <= 1.0, "{corner:?} at {x}, {y}");
            assert!((0.0..=1.0).contains(&depth), "{corner:?} at depth {depth}");
        }
        // Tightly: the top is nearest the light and the ground farthest,
        // each a hundredth of the range inside the map's.
        let top = projected(&shadow, [0.0, 2.0, 0.0])[2];
        let ground = projected(&shadow, [0.0, 0.0, 0.0])[2];
        assert!(top > 0.0 && top < 0.02, "{top}");
        assert!(ground < 1.0 && ground > 0.98, "{ground}");
        let edge = projected(&shadow, [1.0, 0.0, 0.0])[0].abs();
        assert!(edge > 0.97, "{edge}");
        assert!(crate::scene::invalid_shadow(&shadow).is_none());

        // Several boxes are held together, along any light.
        let other = bounds([4.0, -1.0, 0.0], [5.0, 0.0, 3.0]);
        let shadow = fit_shadow([-1.0, -2.0, -0.5], &[held, other], 512).unwrap();
        for corner in corners(&held).into_iter().chain(corners(&other)) {
            let [x, y, depth] = projected(&shadow, corner);
            assert!(x.abs() <= 1.0 && y.abs() <= 1.0 && (0.0..=1.0).contains(&depth));
        }
        // A flat box still has a depth range.
        let flat = bounds([-1.0, 0.0, -1.0], [1.0, 0.0, 1.0]);
        let shadow = fit_shadow([0.0, -1.0, 0.0], &[flat], 512).unwrap();
        assert!(crate::scene::invalid_shadow(&shadow).is_none());

        // Nothing to hold, or no direction: no map.
        assert!(fit_shadow([0.0, -1.0, 0.0], &[], 1024).is_none());
        assert!(fit_shadow([0.0; 3], &[held], 1024).is_none());
        assert!(fit_shadow([0.0, -1.0, 0.0], &[bounds([f32::NAN; 3], [1.0; 3])], 1024).is_none());
    }

    #[test]
    fn bounds_move_with_the_placement() {
        // A unit box turned a quarter about +Y, doubled, and moved.
        let unit = bounds([0.0; 3], [1.0; 3]);
        let placed = placement([10.0, 0.0, 0.0], quarter_turn(), 2.0);
        let moved = bounds_to_space(&unit, &placed);
        // x goes to −z and z to +x: x from 10 to 12, y 0 to 2, z −2 to 0.
        assert!(near(&moved.min, &[10.0, 0.0, -2.0], 1e-5), "{moved:?}");
        assert!(near(&moved.max, &[12.0, 2.0, 0.0], 1e-5), "{moved:?}");
        assert_eq!(bounds_to_space(&unit, &IDENTITY), unit);
    }

    #[test]
    fn a_shadow_projection_moves_with_its_member() {
        // What a member's projection shows of a point of its own, the
        // space's shows of that point placed.
        let shadow = fit_shadow([0.0, -1.0, 0.0], &[bounds([-1.0; 3], [1.0; 3])], 256).unwrap();
        let placed = placement([3.0, 1.0, -2.0], quarter_turn(), 2.0);
        let in_space = shadow_to_space(&shadow, &placed);
        assert_eq!(in_space.size, 256);
        let point = [0.25, -0.5, 0.75];
        let there = transform_point(&placed, point);
        assert!(near(
            &projected(&in_space, there),
            &projected(&shadow, point),
            1e-5
        ));
    }

    #[test]
    fn shadow_sources_follow_the_rule() {
        use SpaceOffer::{Camera, Shadow};
        let members = [member(&[Camera]), member(&[Shadow]), member(&[Shadow])];
        assert_eq!(shadow_source(true, &members), Source::Space);
        assert_eq!(shadow_source(false, &members), Source::Member(1));
        assert_eq!(shadow_source(false, &members[..1]), Source::Default);
    }

    #[test]
    fn blend_space_follows_the_prop_then_the_members() {
        use BlendSpace::{Encoded, Linear};
        let linear = ColorOutput::Linear;
        let encoded = ColorOutput::Encoded;
        assert_eq!(blend_space(None, &[encoded, encoded]), Encoded);
        assert_eq!(blend_space(None, &[encoded, linear]), Linear);
        assert_eq!(blend_space(None, &[linear]), Linear);
        assert_eq!(blend_space(None, &[]), Linear);
        assert_eq!(blend_space(Some(Encoded), &[linear]), Encoded);
        assert_eq!(blend_space(Some(Linear), &[encoded]), Linear);
    }

    #[test]
    fn space_lights_become_frame_lights() {
        let lights = lights_of(&SpaceLights {
            directional: vec![SpaceLight {
                direction: [0.0, -1.0, 0.0],
                color: [1.0, 0.5, 0.25],
                intensity: 2.0,
            }],
            ambient: [0.1, 0.2, 0.3],
        });
        assert_eq!(lights.directional.len(), 1);
        assert_eq!(lights.directional[0].direction, [0.0, -1.0, 0.0]);
        assert_eq!(lights.ambient[3], [0.1, 0.2, 0.3]);
        assert!(
            lights
                .ambient
                .iter()
                .enumerate()
                .all(|(k, c)| k == 3 || *c == [0.0; 3])
        );
    }

    #[test]
    fn the_default_lights_are_one_light_and_a_flat_ambient() {
        let lights = default_lights();
        assert_eq!(lights.directional.len(), 1);
        let light = lights.directional[0];
        assert_eq!(light.direction, [-0.3213938, -0.7660444, -0.5566704]);
        assert_eq!(light.intensity, 1.0);
        // sRGB (255, 244, 214) and (54, 58, 66), in linear colour.
        assert!(near(&light.color, &[1.0, 0.9046612, 0.6724432], 1e-5));
        assert!(near(
            &lights.ambient[3],
            &[0.0368895, 0.0423114, 0.0544803],
            1e-5
        ));
        assert!(crate::scene::invalid_lights(&lights).is_none());
    }
}
