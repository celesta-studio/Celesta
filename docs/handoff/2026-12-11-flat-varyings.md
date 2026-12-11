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
  from a storage buffer about a third.
- In the GPU's compiled code a flat `vec4` is four instructions of their
  own kind, shorter than the interpolating ones, yet slower to run.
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
layer shader's source for an adapter and declares
`INSTANCE_VALUES_FROM_BUFFER` in front of it. For an Apple GPU on Metal
(`Backend::Metal` and an adapter name starting with "Apple"):

- it drops `@interpolate(flat)` from every float varying of `layer.wgsl`,
  line by line; integer varyings keep it;
- the constant is `true`, and `fs_plain_rect` reads `rect`, `fill` and the
  opacity from `instance_values` by the instance's index.

Every other adapter gets the file as written, with the constant `false`.
`layer.wgsl` itself still marks the values `flat`, so a new per-instance
float varying only needs the mark to be handled on both paths.

`instance_values` is the frame's instance buffer, now created with
`STORAGE` as well and bound at binding 3 of the clips' bind group, which
is rebuilt when the instance buffer grows (`prepare.rs`). `vs_main` passes
`@builtin(instance_index)` on as `VertexOutput.instance`. Both exist on
every adapter.

The binding holds at most the device's `max_storage_buffer_binding_size`
(`instance_values_size` in `draw.rs`), half of the largest instance buffer
by default. `prepare_draws` turns a `PlainRect` draw that reaches past it
into `DrawContent::PlainRectVaryings` (`fs_plain_rect_varyings`) on the
adapters that read the buffer, so the frame's instance limit is unchanged.

The Metal toolchain's `applegpu-nt` compiles a metallib and a pipeline
script to the GPU's code for a named GPU; the note shows how it was used
to compare what flat, linear and perspective inputs compile to.

Not built: the vertex-computed values (the inverse matrix, its
translation, the coverage cap) from the buffer too, about 0.4 s more on
the overdraw scene. They would have to be computed on the CPU to the bits
the vertex shader produces under Metal's fast math.

## Checks

- `cargo test -p celesta-gpu-renderer` (488 passed, on an Apple M4)
- `cargo clippy -p celesta-gpu-renderer --all-targets -- -D warnings`
- `cargo fmt --all -- --check`
- Dumps of all 14 bench workloads and frames 0, 29 and 59 of the overdraw
  scene: byte-identical to `ae6963e9`, and again after rebasing onto
  `2ebd69e8`.
- Overdraw scene, 60 frames at 3840x2160: 4.99 s to 4.27 s render (medians
  of five alternating rounds).
