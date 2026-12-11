// Morphs one stream of one draw of a plugin's scene that its skinning does
// not touch (see `scene.rs`): the texture coordinates, or one of the
// geometry's attribute streams. One invocation per vertex adds the stream's
// weighted target offsets to its rest values: `s + Σ wₜ·Δsₜ`. A stream is
// read as `width` floats a vertex, whatever they mean.

struct Params {
    // vertices; the stream's floats a vertex; the draw's first morph pair
    // for this stream in `frame`; how many it has
    counts: vec4<u32>,
    // where the stream starts in `base` and `morphed`, in floats; unused
    flags: vec4<u32>,
};

@group(0) @binding(0)
var<storage, read> base: array<f32>;
// A target's offsets for the stream are a row of one per vertex; the
// offset for vertex `v` of the row that starts at element `r` is the
// `width` floats at `(r + v) × width`.
@group(0) @binding(1)
var<storage, read> deltas: array<f32>;
@group(0) @binding(2)
var<storage, read_write> morphed: array<f32>;

// As `scene_skin.wgsl`'s: here a morph pair is a row's first element in
// `x` and its target's non-zero weight's bits in `y`.
@group(1) @binding(0)
var<storage, read> frame: array<vec4<u32>>;
@group(1) @binding(1)
var<uniform> params: Params;

const WORKGROUP: u32 = 64u;

@compute @workgroup_size(64)
fn cs_stream_morph(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(num_workgroups) groups: vec3<u32>,
) {
    let vertex = id.y * groups.x * WORKGROUP + id.x;
    if vertex >= params.counts.x {
        return;
    }
    let width = params.counts.y;
    let at = params.flags.x + vertex * width;
    for (var component = 0u; component < width; component++) {
        var value = base[at + component];
        for (var pair = 0u; pair < params.counts.w; pair++) {
            let morph = frame[params.counts.z + pair];
            value += bitcast<f32>(morph.y) * deltas[(morph.x + vertex) * width + component];
        }
        morphed[at + component] = value;
    }
}
