// Draws a plugin's meshes onto a transparent canvas the size of its own,
// premultiplied (see `mesh.rs`). Each mesh samples a premultiplied texture,
// multiplies its color, screens another over it, and scales by its opacity.
// A mesh can be clipped by a mask: its sources are first drawn, in order,
// onto a coverage canvas cleared to 0 (or to 1 when no source masks), each
// raising the coverage toward 1 by its alpha (`c + a·(1 - c)`) or lowering
// it toward 0 (`c·(1 - a)`), as the mask pipelines' blend states do.

struct Mesh {
    multiply: vec4<f32>,
    screen: vec4<f32>,
    // opacity, mask mode (0 none, 1 inside the mask, 2 outside it), unused, unused
    opacity_mask: vec4<f32>,
};

@group(0) @binding(0)
var mesh_texture: texture_2d<f32>;
@group(0) @binding(1)
var mesh_sampler: sampler;

// Read with `textureLoad` at the fragment's own pixel.
@group(1) @binding(0)
var mask_texture: texture_2d<f32>;

@group(2) @binding(0)
var<storage, read> meshes: array<Mesh>;
// A mask source's threshold, by the instance it is drawn as; below 0 for
// none.
@group(2) @binding(1)
var<storage, read> thresholds: array<f32>;

struct VertexInput {
    // Clip space, y up.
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
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    // Plugins count `v` up from the texture's bottom row.
    output.uv = vec2<f32>(input.uv.x, 1.0 - input.uv.y);
    output.mesh = input.mesh;
    output.slot = slot;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let mesh = meshes[input.mesh];
    var color = textureSample(mesh_texture, mesh_sampler, input.uv);
    let multiplied = color.rgb * mesh.multiply.rgb;
    // Screen on premultiplied color: c + s·a - c·s.
    color = vec4<f32>(
        multiplied + mesh.screen.rgb * color.a - multiplied * mesh.screen.rgb,
        color.a,
    );
    color *= mesh.opacity_mask.x;
    let mode = mesh.opacity_mask.y;
    if mode > 0.5 {
        let coverage = textureLoad(mask_texture, vec2<i32>(floor(input.position.xy)), 0).r;
        color *= select(coverage, 1.0 - coverage, mode > 1.5);
    }
    return color;
}

// A mask source's alpha alone, without its opacity or colors; with a
// threshold, 1 where it is above the threshold and 0 elsewhere.
@fragment
fn fs_mask(input: VertexOutput) -> @location(0) vec4<f32> {
    let alpha = textureSample(mesh_texture, mesh_sampler, input.uv).a;
    let threshold = thresholds[input.slot];
    return vec4<f32>(select(alpha, f32(alpha > threshold), threshold >= 0.0));
}
