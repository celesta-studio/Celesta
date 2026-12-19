@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var destination: texture_storage_2d<rgba8unorm, write>;

@compute @workgroup_size(8, 8)
fn downsample(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(destination);
    if (any(id.xy >= size)) {
        return;
    }
    let previous = textureDimensions(source);
    let start = id.xy * previous / size;
    let end = (id.xy + vec2(1u)) * previous / size;
    var sum = vec3(0u);
    for (var y = start.y; y < end.y; y++) {
        for (var x = start.x; x < end.x; x++) {
            sum += vec3<u32>(round(textureLoad(source, vec2<i32>(i32(x), i32(y)), 0).rgb * 255.0));
        }
    }
    let count = (end.x - start.x) * (end.y - start.y);
    let rgb = (sum + vec3(count / 2u)) / vec3(count);
    textureStore(destination, id.xy, vec4(vec3<f32>(rgb) / 255.0, 1.0));
}
