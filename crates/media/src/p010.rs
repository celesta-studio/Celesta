use crate::{DecodedColor, DecodedPrimaries, DecodedTransfer};

const WHITE: f32 = 203.0;
const DEFAULT_PEAK: f32 = 1000.0;
const BT2020_LUMINANCE: [f32; 3] = [0.2627, 0.6780, 0.0593];
const BT709_LUMINANCE: [f32; 3] = [0.2126, 0.7152, 0.0722];
const BT2020_TO_BT709: [[f32; 3]; 3] = [
    [1.660_491, -0.587_641_1, -0.072_849_86],
    [-0.124_550_5, 1.132_899_9, -0.008_349_42],
    [-0.018_150_76, -0.100_578_9, 1.118_729_6],
];

/// Color transform for nonlinear RGB reconstructed from a P010 frame.
pub struct P010Color {
    color: DecodedColor,
    points: Option<[[f32; 4]; 8]>,
}

impl P010Color {
    pub fn new(color: DecodedColor) -> Self {
        let peak = color
            .peak_luminance
            .map_or(DEFAULT_PEAK, |nits| nits as f32);
        let points = (matches!(color.transfer, DecodedTransfer::Pq | DecodedTransfer::Hlg)
            && peak > WHITE)
            .then(|| control_points((peak / WHITE).log2().min(6.0)));
        Self { color, points }
    }

    /// RWTMO control points: linear light, log2 gain, slope, and uniform padding.
    pub fn control_points(&self) -> Option<[[f32; 4]; 8]> {
        self.points
    }

    pub(crate) fn map(&self, rgb: [f64; 3]) -> [f64; 3] {
        let rgb = rgb.map(|c| c.clamp(0., 1.));
        let wide = self.color.primaries == DecodedPrimaries::Bt2020;
        if !wide && self.color.transfer == DecodedTransfer::Sdr {
            return rgb;
        }
        let mut linear = rgb.map(|signal| {
            let signal = signal as f32;
            match self.color.transfer {
                DecodedTransfer::Pq => pq_eotf(signal) / WHITE,
                DecodedTransfer::Hlg => hlg_inverse_oetf(signal),
                DecodedTransfer::Sdr | DecodedTransfer::Srgb => srgb_eotf(signal),
            }
        });
        if self.color.transfer == DecodedTransfer::Hlg {
            let luminance = if wide {
                BT2020_LUMINANCE
            } else {
                BT709_LUMINANCE
            };
            let scale = dot(luminance, linear).powf(0.2) * DEFAULT_PEAK / WHITE;
            linear = linear.map(|c| c * scale);
        }
        if let Some(points) = &self.points {
            let gain = gain(points, linear[0].max(linear[1]).max(linear[2]));
            linear = linear.map(|c| c * gain);
        }
        if wide {
            linear = BT2020_TO_BT709.map(|row| dot(row, linear));
        }
        linear.map(|c| f64::from(srgb_oetf(c.clamp(0., 1.))))
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

// SMPTE ST 2094-50 Annex C, using the same eight points as the FFmpeg plugin.
fn control_points(headroom: f32) -> [[f32; 4]; 8] {
    let ratio = (headroom / (DEFAULT_PEAK / WHITE).log2()).min(1.0);
    let (x_knee, y_knee) = (1.0, 1.0 - 0.5 * ratio);
    let (x_max, y_max) = (headroom.exp2(), 1.0);
    let kappa = 0.65;
    let x_mid = (1.0 - kappa) * x_knee + kappa * (x_knee * y_max / y_knee);
    let y_mid = (1.0 - kappa) * y_knee + kappa * y_max;
    let (x_a, y_a) = (x_knee - 2.0 * x_mid + x_max, y_knee - 2.0 * y_mid + y_max);
    let (x_b, y_b) = (2.0 * x_mid - 2.0 * x_knee, 2.0 * y_mid - 2.0 * y_knee);
    std::array::from_fn(|index| {
        let t = index as f32 / 7.0;
        let x = x_knee + t * (x_b + t * x_a);
        let y = y_knee + t * (y_b + t * y_a);
        let m = (2.0 * y_a * t + y_b) / (2.0 * x_a * t + x_b);
        [
            x,
            (y / x).log2(),
            (x * m - y) / (std::f32::consts::LN_2 * x * y),
            0.0,
        ]
    })
}

fn gain(points: &[[f32; 4]; 8], x: f32) -> f32 {
    if x <= 1.0 {
        return points[0][1].exp2();
    }
    if x >= points[7][0] {
        return x.recip();
    }
    let i = points.partition_point(|point| point[0] <= x) - 1;
    let [x0, y0, m0, _] = points[i];
    let [x1, y1, m1, _] = points[i + 1];
    let h = x1 - x0;
    let (m0, m1) = (m0 * h, m1 * h);
    let c3 = 2.0 * y0 + m0 - 2.0 * y1 + m1;
    let c2 = -3.0 * y0 + 3.0 * y1 - 2.0 * m0 - m1;
    let t = (x - x0) / h;
    (((c3 * t + c2) * t + m0) * t + y0).exp2()
}

fn pq_eotf(signal: f32) -> f32 {
    const M1: f64 = 2610.0 / 16384.0;
    const M2: f64 = 2523.0 / 4096.0 * 128.0;
    const C1: f64 = 3424.0 / 4096.0;
    const C2: f64 = 2413.0 / 4096.0 * 32.0;
    const C3: f64 = 2392.0 / 4096.0 * 32.0;
    let p = f64::from(signal).powf(1.0 / M2);
    (10_000.0 * ((p - C1).max(0.0) / (C2 - C3 * p)).powf(1.0 / M1)) as f32
}

fn hlg_inverse_oetf(signal: f32) -> f32 {
    const A: f32 = 0.178_832_77;
    const B: f32 = 0.284_668_92;
    const C: f32 = 0.559_910_7;
    if signal <= 0.5 {
        signal * signal / 3.0
    } else {
        (((signal - C) / A).exp() + B) / 12.0
    }
}

fn srgb_eotf(signal: f32) -> f32 {
    if signal <= 0.040_45 {
        signal / 12.92
    } else {
        ((signal + 0.055) / 1.055).powf(2.4)
    }
}

fn srgb_oetf(linear: f32) -> f32 {
    if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}
