// Draws a plugin's meshes onto a transparent canvas the size of its own,
// premultiplied (see `mesh.rs`), or onto an offscreen group's canvas, a
// region of it, which then composites onto its parent's.
//
// Each mesh samples a premultiplied texture, multiplies its color, screens
// another over it, and scales by its opacity and its mask. A mask's sources
// are first drawn, in order, onto a coverage canvas the layer's size,
// cleared to 0 (or to 1 when no source masks), each raising the coverage
// toward 1 by its alpha (`c + a·(1 - c)`) or lowering it toward 0
// (`c·(1 - a)`), as the mask pipelines' blend states do.
//
// A mesh or group blends onto what is below either by a fixed-function
// blend state, or by `formula`, reading a copy of the canvas under it.

struct Mesh {
    multiply: vec4<f32>,
    screen: vec4<f32>,
    // opacity, mask mode (0 none, 1 inside the mask, 2 outside it), and for
    // a group, its canvas's origin on the layer's canvas (x, y), in texels
    opacity_mask: vec4<f32>,
    // color blend (`blend.wgsl`'s index), alpha blend (0 over, 1 atop,
    // 2 out, 3 conjoint, 4 disjoint), read by `formula`; whether a group's
    // canvas is taken as `formula` takes a source (1, for a color and alpha
    // blend; 0 for additive and multiplicative), read by `fs_group`; unused
    blend: vec4<f32>,
};

// Where the canvas drawn on sits on the layer's: positions arrive in the
// layer canvas's clip space and `clip` maps them onto this canvas's
// (`xy` scale, `zw` offset); `pixel.xy` is this canvas's origin on the
// layer's, in texels.
struct View {
    clip: vec4<f32>,
    pixel: vec4<f32>,
};

@group(0) @binding(0)
var mesh_texture: texture_2d<f32>;
@group(0) @binding(1)
var mesh_sampler: sampler;

// Read with `textureLoad` at the fragment's pixel on the layer's canvas.
@group(1) @binding(0)
var mask_texture: texture_2d<f32>;

// Meshes' uniforms, then groups'.
@group(2) @binding(0)
var<storage, read> meshes: array<Mesh>;
// A mask source's threshold, by the instance it is drawn as; below 0 for
// none.
@group(2) @binding(1)
var<storage, read> thresholds: array<f32>;
@group(2) @binding(2)
var<uniform> view: View;

// The canvas as it was before a formula-blended mesh or group, copied
// under it, read at the fragment's own pixel.
@group(3) @binding(0)
var backdrop_texture: texture_2d<f32>;

struct VertexInput {
    // The layer canvas's clip space, y up.
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) mesh: u32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) mesh: u32,
    @location(2) @interpolate(flat) slot: u32,
};

@vertex
fn vs_main(input: VertexInput, @builtin(instance_index) slot: u32) -> VertexOutput {
    var output: VertexOutput;
    output.position = vec4<f32>(input.position * view.clip.xy + view.clip.zw, 0.0, 1.0);
    // Plugins count `v` up from the texture's bottom row.
    output.uv = vec2<f32>(input.uv.x, 1.0 - input.uv.y);
    output.mesh = input.mesh;
    output.slot = slot;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return mesh_color(input);
}

@fragment
fn fs_formula(input: VertexOutput) -> @location(0) vec4<f32> {
    return formula(mesh_color(input), input);
}

// A group's canvas through a fixed-function blend. Its members can leave
// color beyond alpha (additive ones add color without alpha), which those
// states would add to the backdrop where `formula` keeps it: for a color
// and alpha blend, the canvas is taken as `formula` takes a source, nothing
// where it has no alpha and color clamped to its alpha elsewhere.
@fragment
fn fs_group(input: VertexOutput) -> @location(0) vec4<f32> {
    let color = group_color(input);
    if meshes[input.mesh].blend.z < 0.5 {
        return color;
    }
    if color.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(color.a)), color.a);
}

@fragment
fn fs_group_formula(input: VertexOutput) -> @location(0) vec4<f32> {
    return formula(group_color(input), input);
}

// A mask source's alpha alone, without its opacity or colors; with a
// threshold, 1 where it is above the threshold and 0 elsewhere.
@fragment
fn fs_mask(input: VertexOutput) -> @location(0) vec4<f32> {
    let alpha = textureSample(mesh_texture, mesh_sampler, input.uv).a;
    let threshold = thresholds[input.slot];
    return vec4<f32>(select(alpha, f32(alpha > threshold), threshold >= 0.0));
}

// The mesh's premultiplied color at this fragment.
fn mesh_color(input: VertexOutput) -> vec4<f32> {
    return shade(textureSample(mesh_texture, mesh_sampler, input.uv), input);
}

// The group canvas's premultiplied color under this fragment.
fn group_color(input: VertexOutput) -> vec4<f32> {
    let origin = meshes[input.mesh].opacity_mask.zw;
    let pixel = floor(input.position.xy) + view.pixel.xy - origin;
    return shade(textureLoad(mesh_texture, vec2<i32>(pixel), 0), input);
}

// `color` multiplied, screened, and scaled by opacity and mask coverage.
fn shade(texel: vec4<f32>, input: VertexOutput) -> vec4<f32> {
    let mesh = meshes[input.mesh];
    let multiplied = texel.rgb * mesh.multiply.rgb;
    // Screen on premultiplied color: c + s·a - c·s.
    var color = vec4<f32>(
        multiplied + mesh.screen.rgb * texel.a - multiplied * mesh.screen.rgb,
        texel.a,
    );
    color *= mesh.opacity_mask.x;
    let mode = mesh.opacity_mask.y;
    if mode > 0.5 {
        let pixel = vec2<i32>(floor(input.position.xy) + view.pixel.xy);
        let coverage = textureLoad(mask_texture, pixel, 0).r;
        color *= select(coverage, 1.0 - coverage, mode > 1.5);
    }
    return color;
}

// Blends `color` with the backdrop under this fragment by the mesh's (or
// group's) color and alpha blends, `X·B(Cs, Cb) + Y·Cs + Z·Cb` on straight
// colors clamped to 0-1, as the pixel's new value. Where `color` has no
// alpha, the backdrop stays as it is.
fn formula(color: vec4<f32>, input: VertexOutput) -> vec4<f32> {
    let mesh = meshes[input.mesh];
    let dst = textureLoad(backdrop_texture, vec2<i32>(floor(input.position.xy)), 0);
    let a_s = color.a;
    let a_b = dst.a;
    if a_s <= 0.0 {
        return dst;
    }
    let cs = clamp(color.rgb / a_s, vec3<f32>(0.0), vec3<f32>(1.0));
    var cb = vec3<f32>(0.0);
    if a_b > 0.0 {
        cb = clamp(dst.rgb / a_b, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    let b = blend(u32(mesh.blend.x + 0.5), cb, cs);
    var w: vec3<f32>;
    switch u32(mesh.blend.y + 0.5) {
        case 0u: {
            w = vec3<f32>(a_s * a_b, a_s * (1.0 - a_b), a_b * (1.0 - a_s));
        }
        case 1u: {
            w = vec3<f32>(a_s * a_b, 0.0, a_b * (1.0 - a_s));
        }
        case 2u: {
            w = vec3<f32>(0.0, 0.0, a_b * (1.0 - a_s));
        }
        case 3u: {
            w = vec3<f32>(min(a_s, a_b), max(a_s - a_b, 0.0), max(a_b - a_s, 0.0));
        }
        default: {
            w = vec3<f32>(max(a_s + a_b - 1.0, 0.0), min(a_s, 1.0 - a_b), min(a_b, 1.0 - a_s));
        }
    }
    return clamp(
        vec4<f32>(w.x * b + w.y * cs + w.z * cb, w.x + w.y + w.z),
        vec4<f32>(0.0),
        vec4<f32>(1.0),
    );
}
