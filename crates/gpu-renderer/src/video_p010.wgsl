struct Params {
    shape: vec4<u32>,
    color: vec4<u32>,
    points: array<vec4<f32>, 8>,
}
@group(0) @binding(0) var luma: texture_2d<u32>;
@group(0) @binding(1) var chroma: texture_2d<u32>;
@group(0) @binding(3) var output: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(4) var<uniform> params: Params;

fn cubic(d: f32) -> f32 {
    if d < 1.0 { return 1.4*d*d*d - 2.4*d*d + 1.0; }
    if d < 2.0 { return -0.6*d*d*d + 3.0*d*d - 4.8*d + 2.4; }
    return 0.0;
}

fn uv_at(x: u32, y: u32) -> vec2<f32> {
    let h = i32((params.shape.y + 1u) / 2u);
    let taps = clamp(h - 2, 1, 5);
    let position = f32(y) * 0.5 - 0.25;
    let first = i32(position - (f32(taps) - 2.0) * 0.5);
    var sum = 0.0;
    var uv = vec2<f32>(0.0);
    for (var i = 0; i < taps; i++) {
        let row = first + i;
        let weight = cubic(abs(position - f32(row)));
        let p = vec2<i32>(i32(x / 2u), clamp(row, 0, h - 1));
        uv += weight * vec2<f32>(textureLoad(chroma, p, 0).rg >> vec2<u32>(6u));
        sum += weight;
    }
    return uv / sum;
}

fn gain(x: f32) -> f32 {
    if x <= 1.0 { return exp2(params.points[0].y); }
    if x >= params.points[7].x { return 1.0 / x; }
    var i = 0u;
    for (; i < 6u && x >= params.points[i + 1u].x; i++) {}
    let left = params.points[i];
    let right = params.points[i + 1u];
    let h = right.x - left.x;
    let m0 = left.z * h;
    let m1 = right.z * h;
    let c3 = 2.0 * left.y + m0 - 2.0 * right.y + m1;
    let c2 = -3.0 * left.y + 3.0 * right.y - 2.0 * m0 - m1;
    let t = (x - left.x) / h;
    return exp2(((c3 * t + c2) * t + m0) * t + left.y);
}

fn decode(signal: vec3<f32>, transfer: u32) -> vec3<f32> {
    if transfer == 2u {
        let p = pow(signal, vec3<f32>(32.0 / 2523.0));
        let n = max(p - 3424.0 / 4096.0, vec3<f32>(0.0));
        let d = 2413.0 / 128.0 - (2392.0 / 128.0) * p;
        return (10000.0 / 203.0) * pow(n / d, vec3<f32>(16384.0 / 2610.0));
    }
    if transfer == 3u {
        let scene = select(
            (exp((signal - 0.5599107) / 0.17883277) + 0.28466892) / 12.0,
            signal * signal / 3.0,
            signal <= vec3<f32>(0.5),
        );
        let coefficients = select(
            vec3<f32>(0.2126, 0.7152, 0.0722),
            vec3<f32>(0.2627, 0.6780, 0.0593),
            params.shape.z != 0u,
        );
        return scene * (pow(dot(coefficients, scene), 0.2) * (1000.0 / 203.0));
    }
    return select(
        pow((signal + 0.055) / 1.055, vec3<f32>(2.4)),
        signal / 12.92,
        signal <= vec3<f32>(0.04045),
    );
}

fn to_srgb(signal: vec3<f32>) -> vec3<f32> {
    let wide = params.shape.z != 0u;
    let transfer = params.color.z;
    if !wide && transfer == 0u { return signal; }
    var linear = decode(signal, transfer);
    if params.shape.w != 0u {
        linear *= gain(max(linear.x, max(linear.y, linear.z)));
    }
    if wide {
        linear = vec3<f32>(
            dot(vec3<f32>(1.660491, -0.5876411, -0.07284986), linear),
            dot(vec3<f32>(-0.1245505, 1.1328999, -0.00834942), linear),
            dot(vec3<f32>(-0.01815076, -0.1005789, 1.1187296), linear),
        );
    }
    linear = clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(
        1.055 * pow(linear, vec3<f32>(1.0 / 2.4)) - 0.055,
        linear * 12.92,
        linear <= vec3<f32>(0.0031308),
    );
}

@compute @workgroup_size(8,8)
fn convert(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= params.shape.xy) { return; }
    var kr = 0.299;
    var kb = 0.114;
    switch params.color.x {
        case 1u: { kr = 0.2126; kb = 0.0722; }
        case 2u: { kr = 0.2627; kb = 0.0593; }
        default: {}
    }
    let p = vec2<i32>(id.xy);
    let luma_code = f32(textureLoad(luma, p, 0).r >> 6u);
    let full = params.color.y != 0u;
    let y = select((luma_code - 64.0) / 876.0, luma_code / 1023.0, full);
    let uv = (uv_at(id.x, id.y) - 512.0) / select(896.0, 1023.0, full);
    let r = y + 2.0 * (1.0 - kr) * uv.y;
    let b = y + 2.0 * (1.0 - kb) * uv.x;
    let g = (y - kr * r - kb * b) / (1.0 - kr - kb);
    let signal = clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0));
    textureStore(output, p, vec4<f32>(round(to_srgb(signal) * 255.0) / 255.0, 1.0));
}
