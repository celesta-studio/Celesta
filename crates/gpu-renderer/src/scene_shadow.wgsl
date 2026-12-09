// The main light's shadow map (see `scene.rs`): every draw of a material
// that casts, placed as the surface pass places it and seen from the light.
// Only depth is drawn.

// `scene_material_prelude.wgsl`'s `CelestaShadow`.
struct Shadow {
    view_projection: mat4x4f,
    params: vec4f,
};

// The start of `scene_material_prelude.wgsl`'s `Draw`.
struct Draw {
    world: mat4x4f,
};

@group(0) @binding(0)
var<uniform> shadow: Shadow;
@group(1) @binding(0)
var<uniform> draw: Draw;

// The skinned position (buffer 0).
@vertex
fn vs_caster(@location(0) position: vec4f) -> @builtin(position) vec4f {
    return shadow.view_projection * (draw.world * position);
}
