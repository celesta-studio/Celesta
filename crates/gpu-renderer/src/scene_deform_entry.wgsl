// The entry point every scene deformer is assembled with
// (`scene_deformer.rs`), after the deformer's code: `scene_skin.wgsl`'s,
// with the deformer's `deform` where the linear blend is.

// `value` scaled to length 1, or left as it is when it has no length.
fn celesta_unit(value: vec3<f32>) -> vec3<f32> {
    let length_squared = dot(value, value);
    if length_squared > 0.0 {
        return value * inverseSqrt(length_squared);
    }
    return value;
}

@compute @workgroup_size(64)
fn celesta_main(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(num_workgroups) groups: vec3<u32>,
) {
    let vertex = id.y * groups.x * 64u + id.x;
    let vertices = celesta_params.counts.x;
    if vertex >= vertices {
        return;
    }
    var position = celesta_positions[vertex].xyz;
    var normal = celesta_normals[vertex].xyz;
    let morph_normals_present = celesta_params.flags.z != 0u;
    for (var pair = 0u; pair < celesta_params.counts.w; pair += 1u) {
        let morph = celesta_frame[celesta_params.counts.z + pair];
        let weight = bitcast<f32>(morph.y);
        let element = morph.x * vertices + vertex;
        position += weight * celesta_morph_positions[element].xyz;
        if morph_normals_present {
            normal += weight * celesta_morph_normals[element].xyz;
        }
    }
    var tangent = vec4<f32>(0.0);
    if celesta_params.flags.y != 0u {
        tangent = celesta_tangents[vertex];
    }
    let skin = celesta_skin_vertices[vertex];
    let deformed: Deformed = deform(DeformVertex(
        position,
        normal,
        tangent,
        skin.joints,
        skin.weights,
        celesta_streams(skin),
    ));
    celesta_skinned[vertex] = CelestaSkinned(
        vec4<f32>(deformed.position, 1.0),
        vec4<f32>(celesta_unit(deformed.normal), 0.0),
        vec4<f32>(celesta_unit(deformed.tangent), tangent.w),
    );
}
