// What a scene deformer is written against (`scene_deformer.rs`): a
// plugin's WGSL that takes a geometry's morphed vertices to their skinned
// places, in place of `scene_skin.wgsl`'s four-joint linear blend. The
// deformer defines `fn deform(vertex: DeformVertex) -> Deformed`. The
// bindings are the skinning pass's own; `CelestaSkinVertex`, with the
// geometry's deformer streams after its joints and weights, is written
// before this for each deformer.

struct CelestaSkinned {
    position: vec4<f32>,
    normal: vec4<f32>,
    tangent: vec4<f32>,
};

// `scene_skin.wgsl`'s `Params`.
struct CelestaParams {
    counts: vec4<u32>,
    flags: vec4<u32>,
};

@group(0) @binding(0)
var<storage, read> celesta_positions: array<vec4<f32>>;
@group(0) @binding(1)
var<storage, read> celesta_normals: array<vec4<f32>>;
@group(0) @binding(2)
var<storage, read> celesta_tangents: array<vec4<f32>>;
@group(0) @binding(3)
var<storage, read> celesta_skin_vertices: array<CelestaSkinVertex>;
@group(0) @binding(4)
var<storage, read> celesta_morph_positions: array<vec4<f32>>;
@group(0) @binding(5)
var<storage, read> celesta_morph_normals: array<vec4<f32>>;
@group(0) @binding(6)
var<storage, read_write> celesta_skinned: array<CelestaSkinned>;

@group(1) @binding(0)
var<storage, read> celesta_frame: array<vec4<u32>>;
@group(1) @binding(1)
var<uniform> celesta_params: CelestaParams;

// One vertex of the geometry, morphed and not yet skinned, in the
// geometry's own space.
struct DeformVertex {
    position: vec3<f32>,
    normal: vec3<f32>,
    // `xyz`, and the bitangent's sign in `w`. All 0 without tangents.
    tangent: vec4<f32>,
    // The four joints that move the vertex and how much each does. All 0
    // for a geometry without them.
    joints: vec4<u32>,
    weights: vec4<f32>,
    // The geometry's deformer streams, in order; zero past those the
    // deformer says it reads.
    streams: array<vec4<f32>, 4>,
};

// Where a vertex is skinned to. The normal and tangent need not have
// length 1: Celesta renormalises them, and keeps the tangent's `w`.
struct Deformed {
    position: vec3<f32>,
    normal: vec3<f32>,
    tangent: vec3<f32>,
};

// The skinning matrix of `joint` of the draw's skin this frame; the
// identity for a draw without a skin. A joint past the skin's last reads
// the last.
fn joint_matrix(joint: u32) -> mat4x4<f32> {
    if celesta_params.flags.x == 0u {
        return mat4x4<f32>(
            vec4<f32>(1.0, 0.0, 0.0, 0.0),
            vec4<f32>(0.0, 1.0, 0.0, 0.0),
            vec4<f32>(0.0, 0.0, 1.0, 0.0),
            vec4<f32>(0.0, 0.0, 0.0, 1.0),
        );
    }
    let last = max(celesta_params.flags.w, 1u) - 1u;
    let first = celesta_params.counts.y + min(joint, last) * 4u;
    return mat4x4<f32>(
        bitcast<vec4<f32>>(celesta_frame[first]),
        bitcast<vec4<f32>>(celesta_frame[first + 1u]),
        bitcast<vec4<f32>>(celesta_frame[first + 2u]),
        bitcast<vec4<f32>>(celesta_frame[first + 3u]),
    );
}

// What Celesta does without a deformer: the vertex through its four
// joints' matrices, weighted. Weights that do not sum to 1 scale the
// position's `w` with it, which is divided out here as the projection
// divides it out there. A draw without a skin keeps its vertex. One
// difference: a vertex whose weights are all 0, which the built-in blend
// leaves at `w` 0 so that it is not drawn, is placed here at the origin of
// the geometry's space, since a deformer returns a place and not a `w`.
fn linear_blend(vertex: DeformVertex) -> Deformed {
    if celesta_params.flags.x == 0u {
        return Deformed(vertex.position, vertex.normal, vertex.tangent.xyz);
    }
    var matrix = mat4x4<f32>(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    for (var i = 0u; i < 4u; i += 1u) {
        matrix += joint_matrix(vertex.joints[i]) * vertex.weights[i];
    }
    let linear = mat3x3<f32>(matrix[0].xyz, matrix[1].xyz, matrix[2].xyz);
    let placed = matrix * vec4<f32>(vertex.position, 1.0);
    return Deformed(
        placed.xyz / select(1.0, placed.w, placed.w != 0.0),
        linear * vertex.normal,
        linear * vertex.tangent.xyz,
    );
}
