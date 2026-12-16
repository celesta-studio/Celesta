// Prepended to the shaders that draw one triangle over the whole target
// (`average.wgsl`, `effect.wgsl`, `mask.wgsl`, `native_preview.wgsl`,
// `quantize.wgsl`, `scene.wgsl`, `shader_entry.wgsl`, `yuv420p.wgsl`). Its
// names start with `celesta`, which a custom shader, assembled with
// `shader_entry.wgsl`, cannot declare.

// Vertex `index` of a triangle covering the whole target, in clip space.
fn celesta_fullscreen_position(index: u32) -> vec4<f32> {
    let positions = array(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(positions[index], 0.0, 1.0);
}

// Rec. 709 luma, as CSS `saturate()` and `grayscale()` use. On
// sRGB-encoded values, as the masks and built-in filters apply it.
const CELESTA_LUMA = vec3<f32>(0.2126, 0.7152, 0.0722);
