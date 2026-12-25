//! Times `box_downscale` as mip generation calls it: the first level alone,
//! then the whole chain down to 1x1. The hash of the output is printed too,
//! so two builds can be checked for the same bytes.
//!
//! `cargo run --release -p celesta-renderer --example mip-bench`

use celesta_renderer::resample::{Coverage, box_downscale};
use std::{
    hash::{DefaultHasher, Hasher},
    hint::black_box,
    time::Instant,
};

const RUNS: usize = 21;

fn halve(width: u32, height: u32, pixels: &[u8]) -> (u32, u32, Vec<u8>) {
    let (to_width, to_height) = ((width / 2).max(1), (height / 2).max(1));
    let next = box_downscale(width, height, pixels, to_width, to_height, Coverage::Alpha);
    (to_width, to_height, next)
}

fn chain(width: u32, height: u32, pixels: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut levels = vec![halve(width, height, pixels)];
    while let Some((width, height, pixels)) = levels.last()
        && (*width, *height) != (1, 1)
    {
        levels.push(halve(*width, *height, pixels));
    }
    levels
}

fn median_ms<T>(mut work: impl FnMut() -> T) -> f64 {
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let started = Instant::now();
            black_box(work());
            started.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[RUNS / 2]
}

fn main() {
    println!("size alpha first_ms chain_ms hash");
    for (width, height) in [(256, 256), (1920, 1080), (1200, 2400), (2889, 2285)] {
        for alpha in ["opaque", "half", "random"] {
            let mut state = 0x9e37_79b9_u32;
            let pixels: Vec<u8> = (0..width * height)
                .flat_map(|index| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    let [red, green, blue, random] = state.to_le_bytes();
                    let alpha = match alpha {
                        "opaque" => 255,
                        // The left half is clear, the right half opaque.
                        "half" => u8::from(index % width >= width / 2) * 255,
                        _ => random,
                    };
                    [red, green, blue, alpha]
                })
                .collect();
            let first = median_ms(|| halve(width, height, black_box(&pixels)));
            let whole = median_ms(|| chain(width, height, black_box(&pixels)));
            let mut hasher = DefaultHasher::new();
            for (_, _, level) in chain(width, height, &pixels) {
                hasher.write(&level);
            }
            let hash = hasher.finish();
            println!("{width}x{height} {alpha} {first:.3} {whole:.3} {hash:016x}");
        }
    }
}
