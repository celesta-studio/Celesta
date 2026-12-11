# Per-instance values without `flat` on Apple GPUs (2026-12-11)

Follows [the pipeline per kind of content](2026-12-11-instances-overdraw.md),
which found that a fragment pays for every `@interpolate(flat)` value it
reads and left the cause open. The measurements are in
[`docs/performance/flat-varyings.md`](../performance/flat-varyings.md).

## Specification

- Find why a flat value costs a fragment so much on an Apple GPU, what the
  cost scales with, and whether it can be cut without changing a pixel.
- Adopt an alternative only if it is faster and byte-identical on every
  `celesta-bench` workload and on the overdraw scene's stills.

## What was found

- The cost is per fragment and per float read, whatever the location
  count, the type (`u32` or `f32`), or the size of the vertex output.
- An interpolated float costs about two thirds of a flat one, a float read
  from a storage buffer about half.
- On the M4, the default (perspective-correct) interpolation returns a
  value that is equal at every vertex bit for bit. `@interpolate(linear)`
  does not, which is why it changed pixels before.
- A fragment shader whose alpha is the constant 1 is not overdrawn at all
  on this GPU even with blending on, so the earlier "constant colour"
  floor was not the cost of shading every fragment.
- Why the GPU's flat read is slower than its interpolation is not
  established. `xctrace` records a Metal System Trace from the command
  line, but the counter sets and shader timeline that would show it are
  options of the Instruments window.

## Implementation

`layer_shader_source` (`crates/gpu-renderer/src/pipeline.rs`) builds the
layer shader's source for an adapter. For an Apple GPU on Metal
(`Backend::Metal` and an adapter name starting with "Apple") it drops
`@interpolate(flat)` from every float varying of `layer.wgsl`, line by
line; integer varyings keep it. Every other adapter gets the file as
written. `layer.wgsl` itself still marks the values `flat`, so a new
per-instance float varying only needs the mark to be handled on both
paths.

Not built: reading the pass-through values (`rect`, `fill`, opacity) from
the instance buffer bound as a storage buffer. It is also byte-identical
and would add about 4 points on the overdraw scene; see the note.

## Checks

- `cargo test -p celesta-gpu-renderer` (485 passed, on an Apple M4)
- `cargo clippy -p celesta-gpu-renderer --all-targets -- -D warnings`
- `cargo fmt --all -- --check`
- Dumps of all 14 bench workloads and frames 0, 29 and 59 of the overdraw
  scene: byte-identical to `ae6963e9`.
- Overdraw scene, 60 frames at 3840x2160: 5.00 s to 4.45 s render (medians
  of five alternating rounds).
