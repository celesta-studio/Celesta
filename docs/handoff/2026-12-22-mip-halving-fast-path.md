# Halve mip levels without the general box average

`box_downscale` (`crates/renderer/src/resample.rs`) walks a computed span and
divides in `u64` for every output pixel. When both sides halve exactly and the
coverage is `Coverage::Alpha`, it now averages 2x2 blocks directly (`halve`).
Every other call, including any level with an odd side or a side of 1, keeps
the general code (`average_spans`). The output bytes do not change. The three
mip generators stay separate (#701).

## Why the bytes are equal

For four pixels, with alpha sum `A` and weighted color sum `C`:

- `A = 1020` (opaque): `C = 255 S`, and `floor((255 S + 510) / 1020)` is
  `floor((S + 2) / 4)`.
- `A = 0`: the general code yields transparent black, as does the fast path.
- Otherwise the formula is the same, `(C + A / 2) / A`, in `u32`; `C + A / 2`
  is at most 260,610.

Tests compare the two paths on every opaque channel sum, on every alpha sum
with 256 colors, and over whole mip chains for 169 sizes (sides from 1 to 100,
odd ones included) with opaque, clear, mixed, near-extreme, and random alpha.

## Timing

`crates/renderer/examples/mip-bench.rs` prints the median of 21 runs for the
first level and the whole chain, with a hash of the chain. The table is from a
harness that built main's and the branch's `resample.rs` as two release crates
and alternated them in one process, 41 runs each, on a shared 4-CPU VM
(Ryzen 9 5900X, x86_64) with other work running. The values are main's time
over the branch's, for this function alone, not for a render.

| Size | Level | Opaque | Clear | Half clear | Random alpha |
| --- | --- | ---: | ---: | ---: | ---: |
| 256x256 | first / chain | 3.30 / 3.29 | 5.04 / 5.03 | 3.81 / 3.83 | 1.73 / 1.76 |
| 1920x1080 | first / chain | 3.24 / 3.12 | 5.04 / 4.78 | 3.78 / 3.64 | 1.75 / 1.74 |
| 1200x2400 | first / chain | 3.18 / 3.11 | 4.53 / 4.61 | 3.67 / 3.56 | 1.75 / 1.75 |
| 2889x2285 (odd) | first / chain | 1.05 / 1.20 | 1.14 / 1.34 | 1.09 / 1.26 | 1.05 / 1.13 |

An odd first level takes the general path, so there only the later even
levels gain. macOS arm64 has not been measured. To compare there, from a clean
checkout of the branch:

```sh
bench() { cargo build --release -p celesta-renderer --example mip-bench && cp target/release/examples/mip-bench "/tmp/mip-$1"; }
bench branch
git checkout origin/main -- crates/renderer/src/resample.rs && bench main
git checkout HEAD -- crates/renderer/src/resample.rs
for i in 1 2 3; do for b in main branch; do echo "== $b"; "/tmp/mip-$b"; done; done
```

The hashes must match between the two.

## Checks

- `cargo fmt --all --check` and
  `cargo clippy --workspace --all-targets --features runtime-tests --locked -- -D warnings`
  passed.
- `CELESTA_REQUIRE_GPU=1 cargo nextest run --locked -p celesta-renderer -p celesta-gpu-renderer -p celesta-mcp`
  (lavapipe): 960 passed, 1 failed, 3 skipped. The failure,
  `svg_text_draws_with_a_system_font`, needs a Latin system font this machine
  lacks; it fails the same way with main's `resample.rs`.
- The new tests fail when the rounding, the clear case, or the even-size
  condition of the fast path is broken.
