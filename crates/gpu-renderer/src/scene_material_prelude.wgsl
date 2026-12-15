// What every scene material's WGSL is written against (`scene_material.rs`):
// declared before the material's own code, which defines `struct Params`
// and `fn material_fragment(fragment: Fragment) -> vec4f`, and may define
// `fn material_vertex(vertex: Vertex) -> VertexOffset`,
// `fn material_varyings(vertex: Vertex) -> array<vec4f, 4>`,
// `fn material_outline_fragment(fragment: Fragment) -> vec4f`, and, with
// it, `fn material_outline_vertex(vertex: Vertex) -> VertexOffset`.
//
// `material_varyings` is what the vertex stage hands the fragment stage:
// four vectors of the material's own for each vertex (before any offset),
// which a fragment of either pass reads interpolated as
// `fragment.varyings`. It is for what has to be worked out at the
// vertices and not at each pixel.
//
// The material's texture slots follow this file: slot `k`'s
// `texture_k: texture_2d<f32>` at group 2 binding `2k` and its
// `sampler_k: sampler` at binding `2k + 1`, read by both stages.

struct Light {
    // Towards the light, length 1.
    to_light: vec4f,
    // Its color times its intensity; black when the light is absent.
    color: vec4f,
};

// The frame: the camera, the lights, and the time. 512 bytes.
struct Frame {
    // Projection × view.
    view_projection: mat4x4f,
    view: mat4x4f,
    projection: mat4x4f,
    // The camera's position in world space; `w` 1 for a perspective
    // camera, 0 for an orthographic one.
    eye: vec4f,
    // The camera's +Z, towards the viewer, in world space.
    forward: vec4f,
    // Nothing: the time is `draw.time`, since the scenes drawn together in
    // a shared 3D space each have their own.
    celesta_reserved0: f32,
    // The canvas's height over its width.
    height_over_width: f32,
    // How many of `lights` are lit: 0 to `MAX_LIGHTS`.
    light_count: u32,
    celesta_reserved: u32,
    // The main light first.
    lights: array<Light, MAX_LIGHTS>,
    // The RGB of the ambient light's nine spherical harmonics
    // coefficients, in `ambient_light`'s order.
    ambient: array<vec4f, 9>,
};

// The draw. 144 bytes.
struct Draw {
    world: mat4x4f,
    // Takes the model's normals to world space, up to a positive scale.
    normal_matrix: mat3x3f,
    // −1 when `world` mirrors, else 1.
    handedness: f32,
    // A mask material's alpha cutoff, else 0.
    alpha_cutoff: f32,
    // The time of the draw's frame, in seconds.
    time: f32,
    // How Celesta takes the material's colour to the canvas's values: 0 as
    // it is, 1 encoded to sRGB, 2 decoded from it. Celesta's entry points
    // read it; a material returns its model's `colorOutput` whatever it is.
    celesta_convert: f32,
    // 1 when the draw's material receives shadows (`receiveShadow`), else
    // 0. `shadow_exists` reads it.
    celesta_receive_shadow: f32,
};

// One skinned vertex, in world space.
struct Vertex {
    position: vec3f,
    // `safe_normalize(normal_matrix × the skinned normal)`.
    normal: vec3f,
    // `xyz`: `safe_normalize` of `world`'s 3×3 times the skinned tangent;
    // `w`: the tangent's sign times `draw.handedness`. All 0 when the
    // geometry has no tangents.
    tangent: vec4f,
    // The geometry's first texture coordinates.
    uv: vec2f,
    // `view_projection × position`.
    clip: vec4f,
    // The geometry's attribute streams the shader says it reads, in order;
    // zero past those.
    attributes: array<vec4f, 6>,
};

// How a vertex hook moves its vertex: `world` is added to the position
// before it is projected, then `clip` to the projected `xy`.
struct VertexOffset {
    world: vec3f,
    clip: vec2f,
};

// One fragment of a surface, in world space.
struct Fragment {
    // After the vertex offset.
    position: vec3f,
    // Interpolated and renormalised. Not turned towards the viewer on a
    // back face: `front_facing` says which side is drawn.
    normal: vec3f,
    // `xyz` renormalised, `w` interpolated.
    tangent: vec4f,
    uv: vec2f,
    // Towards the viewer, length 1: towards the eye in perspective, along
    // the camera's +Z orthographic.
    view: vec3f,
    front_facing: bool,
    // The fragment's position on the canvas, in pixels.
    pixel: vec2f,
    // The vertices' attribute streams, interpolated; zero past those the
    // shader says it reads.
    attributes: array<vec4f, 6>,
    // What the material's `material_varyings` returned for the vertices,
    // interpolated as it is (a direction is not renormalised); zero for a
    // material that does not define it.
    varyings: array<vec4f, 4>,
};

@group(0) @binding(0)
var<uniform> frame: Frame;
@group(1) @binding(0)
var<uniform> draw: Draw;
// The material declares `struct Params`.
@group(1) @binding(1)
var<uniform> params: Params;

// The most lights a frame has.
const MAX_LIGHTS: u32 = 4u;

// `saturate((t − start) / (end − start))`: 0 at `start`, 1 at `end`,
// linear between and clamped beyond. When `end` equals `start`, a step: 0
// up to `start` and 1 above it.
fn linearstep(start: f32, end: f32, t: f32) -> f32 {
    let span = end - start;
    if span == 0.0 {
        return select(0.0, 1.0, t > start);
    }
    return saturate((t - start) / span);
}

// The ambient light from the direction `n`, length 1: `frame.ambient`'s
// coefficients c0…c8 times x, y, z, 1, xy, yz, z², zx, and x² − y².
fn ambient_light(n: vec3f) -> vec3f {
    let c = frame.ambient;
    return c[0].rgb * n.x + c[1].rgb * n.y + c[2].rgb * n.z + c[3].rgb
        + c[4].rgb * (n.x * n.y) + c[5].rgb * (n.y * n.z) + c[6].rgb * (n.z * n.z)
        + c[7].rgb * (n.z * n.x) + c[8].rgb * (n.x * n.x - n.y * n.y);
}

// `v` scaled to length 1, or `v` itself when it has no length.
fn safe_normalize(v: vec3f) -> vec3f {
    let length_squared = dot(v, v);
    if length_squared > 0.0 {
        return v * inverseSqrt(length_squared);
    }
    return v;
}

// The main light's shadow map, when the frame has one: what takes a point
// of the scene to the light's clip space, and `params.x` 1 when there is a
// map, `params.y` how much nearer the light a point must be than the map
// says to count as lit.
struct CelestaShadow {
    view_projection: mat4x4f,
    params: vec4f,
};

@group(0) @binding(1)
var<uniform> celesta_shadow: CelestaShadow;
@group(0) @binding(2)
var celesta_shadow_map: texture_depth_2d;
@group(0) @binding(3)
var celesta_shadow_sampler: sampler_comparison;

// Whether the draw has a shadow map to read: the frame has one, and the
// draw's material receives shadows.
fn shadow_exists() -> bool {
    return celesta_shadow.params.x == 1.0 && draw.celesta_receive_shadow == 1.0;
}

// `position` (world space) in the shadow map: `xy` its texture coordinates,
// `z` its depth from the light, 0 at the map's near side and 1 at its far
// one, and `w` 1 when the map covers it, else 0: without a map, nothing is
// covered. A point past the far side is covered, at more than 1: what the
// map holds is between it and the light. One before the near side is not.
fn celesta_shadow_point(position: vec3f) -> vec4f {
    let clip = celesta_shadow.view_projection * vec4f(position, 1.0);
    let w = select(1.0, clip.w, clip.w != 0.0);
    let point = clip.xyz / w;
    let uv = point.xy * vec2f(0.5, -0.5) + 0.5;
    let inside = shadow_exists() && clip.w > 0.0
        && all(uv >= vec2f(0.0)) && all(uv <= vec2f(1.0))
        && point.z >= 0.0;
    return vec4f(uv, point.z, select(0.0, 1.0, inside));
}

// How much of the main light reaches `position` (world space): 1 lit, 0
// where a caster is nearer the light, between at a shadow's edge (four
// texels filtered). 1 without a map, and where the map does not cover: to
// its sides, and nearer the light than it starts. A point farther from the
// light than the map ends is shadowed by what the map holds.
fn shadow_visibility(position: vec3f) -> f32 {
    let point = celesta_shadow_point(position);
    let lit = textureSampleCompareLevel(
        celesta_shadow_map,
        celesta_shadow_sampler,
        point.xy,
        min(point.z, 1.0) - celesta_shadow.params.y,
    );
    return select(1.0, lit, point.w == 1.0);
}

// For a material with a shadow formula of its own: `x` the depth of
// `position` (world space) from the light, and `y` the depth the map holds
// there, both 0 at the map's near side and 1 at its far one (`x` is more
// than 1 past the far side); a caster is nearer the light by their
// difference. `(0, 1)` without a map, and where the map does not cover.
fn shadow_depths(position: vec3f) -> vec2f {
    let point = celesta_shadow_point(position);
    let size = vec2f(textureDimensions(celesta_shadow_map));
    let texel = vec2i(clamp(point.xy * size, vec2f(0.0), size - vec2f(1.0)));
    let held = textureLoad(celesta_shadow_map, texel, 0);
    return select(vec2f(0.0, 1.0), vec2f(point.z, held), point.w == 1.0);
}

// A blend entry point's straight color: `color` with its alpha clamped to
// 0…1, the fragment discarded below 2^−10. Called after the material has
// run, so its texture samples stay in uniform control flow.
fn celesta_blend(color: vec4f) -> vec4f {
    let alpha = clamp(color.a, 0.0, 1.0);
    if alpha < 0.0009765625 {
        discard;
    }
    return vec4f(color.rgb, alpha);
}
