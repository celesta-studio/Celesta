# Skipping what opaque particles hide, and a benchmark against fframes and Remotion (2026-12-11)

The task: measure the branch of
[celesta-studio/Celesta#1011](https://github.com/celesta-studio/Celesta/pull/1011)
(`b1864626`) with the Remotion comparison benchmark of
[fframes](https://github.com/dmtrKovalenko/fframes)
(`render-bench/vs-remotion`), then improve what can be improved on NVIDIA
and Radeon GPUs on Windows. Celesta was expected to be about five times
slower than fframes.

On the machine at hand (RTX 4070, Windows 11) it was not slower: Celesta
exported the benchmark's scene in 7.84 s, fframes with Skia on the GPU in
26.27 s. Its time was the GPU shading 99,000 opaque circles over each
other, which this task removed: 6.19 s after. The numbers are in
[`docs/performance/opaque-occlusion.md`](../performance/opaque-occlusion.md).

## Specification

- Run fframes' benchmark script on this machine with Celesta added to it,
  and fframes and Remotion beside it.
- Find where Celesta's time goes.
- Skip the pixels that opaque particles hide, as
  [the design](../superpowers/specs/2026-12-11-opaque-overdraw-design.md)
  proposed, without changing any pixel.
- Scenes without such particles must not get slower.

## The benchmark

fframes at `de31c7c`. Its `run.mjs` and `report.mjs` were patched outside
this tree to take `--celesta <checkout>` and `--only <engines>`, with two
engines that run `celesta-exporter` on a port of the script's scene: one
with `mediafoundation/h264` (`rateControl=bitrate bitrate=8000000
keyframeInterval=30`), one with `ffmpeg-x264/libx264` (`preset=medium
rateControl=vbr bitrate=8000000`). Each runs the exporter twice, a
three-frame warm-up and the 300 timed frames, and times the whole second
process. The port draws the circles as one `<Instances shape="circle">`
and the digits as 1,000 `<Text>` layers; frame 3 was checked by eye
against the script's own.

Neither the patch nor the port is in the tree: the port needs
`DMSans-Regular.ttf`, and the tree has no copy of its licence. At the time
of writing the port is the untracked
`crates/react-bridge/examples/circles-grid.tsx` with
`crates/react-bridge/examples/fonts/`.

fframes was built on Windows against a shared FFmpeg 9.0 build (its
`ffmpeg-next` needs one); Remotion ran with the installed Chrome. Off
macOS the script encodes fframes' and Remotion + FFmpeg's video with
libx264.

## What was found

Timers in the exporter's loop and in `GpuRenderer::submit` (removed
again), the benchmark's scene, Vulkan, Media Foundation: of 19.5 ms a
frame, the main thread waited about 10 ms for the GPU to finish an earlier
frame and spent 7 ms in `prepare_draws`; React's share was nothing. With
the circles a tenth of their size the GPU wait disappeared, so the wait
was the circles' overdraw. Without the circles the export took about 10 ms
a frame, which is the hardware encoder.

## Implementation

- **`occlusion.rs`** (new). `occludes` decides whether a run qualifies: at
  least 1,024 instances (`OCCLUDED_RUN`), cores covering the canvas four
  times over (`OCCLUDED_COVER`), and ending within the frame's first 2^22
  instances (`OCCLUDED_INSTANCE_LIMIT`). `prepare_draws` also requires the
  run to lie within the instances `instance_values` binds
  (`instance_values_size`, 932,067 of them at the usual limit), since the
  cores read their instances there. `DepthTargets` keeps one
  `Depth32Float` texture per canvas size while frames use it.
  `draw_occluded` encodes the pass: the cores, then the quads.
- **`layer.wgsl`.** `vs_main`'s body is now `layer_vertex`.
  `vs_plain_rect_occluded` is `vs_main` at the instance's depth,
  `(index + 1) / 2^24`. `vs_plain_rect_core` draws a rect's core, an
  octagon inside the pixels its fill covers whole, without a vertex
  buffer: 18 vertices per instance, read from `instance_values`, last
  instance first. An instance that is translucent, faded, painted with a
  gradient, or too small gets a core without area. Both use
  `fs_plain_rect` and source-over blending, as the ordinary draw does.
- **`pipeline.rs`.** `PipelineKind::PlainRectCores` (depth test `Greater`,
  depth write) and `PlainRectOccluded` (depth test `Greater`, no write).
  The renderer turns the passes off where `draws_occluded_runs`
  (`occlusion.rs`) says so: on Apple GPUs.
- **`instances.rs`.** `write_instances` returns about how many pixels the
  cores of the layer's opaque particles cover (`Particle::core_area`).
- **`plan.rs`, `prepare.rs`.** `GpuDraw::occluded`. A qualifying
  `Instances` layer becomes a draw of its own with it set; `push_draw`
  joins nothing to such a draw.
- **`encode.rs`, `compositor.rs`.** A canvas's pass is split around an
  occluded draw, which gets a pass with the depth attachment, the colour
  loaded. `canvas_pipelines` asks for the two pipelines when a frame has
  such a draw.
- **`renderer.rs`.** `GpuRenderer::occlusion`, false on Apple GPUs, and
  `depth_targets`.

Why the pixels do not change is in the comment above
`vs_plain_rect_core`: a core fragment's alpha is exactly 1, so blending it
writes its fill whatever was there, and the quads then blend, in order,
only the fragments drawn after the topmost core of each pixel.

No composition API or user-facing behaviour changed, so the user guide,
the Celesta Agent Skill and the example scenes are untouched.

## Tests

In `crates/gpu-renderer/src/tests/instances.rs`, each rendering 3,000
particles (sides of 3 to 40 pixels, turned, every seventh translucent, one
not a number) with the depth buffer and without it and requiring the same
bytes:

- `occluded_particles_draw_the_pixels_of_painters_order`: circles, rects
  and rounded rects between a backdrop and a translucent layer.
- `occluded_particles_follow_a_stretched_turned_flipped_parent`: under
  parents that stretch, turn and mirror, which shear the particles.
- `occluded_particles_draw_onto_a_groups_canvas`: in a frame composited
  through canvases, on the root canvas and on a faded group's.
- `occluded_particles_draw_through_a_fitted_preview_viewport`: into
  targets the scene is shrunk and enlarged to fit.
- `two_occluded_runs_draw_around_translucent_layers`: two runs on one
  canvas with translucent layers under, between and over them, each of
  which changes the frame when removed.

And what keeps the ordinary path:

- `the_cores_of_an_occluded_run_cover_most_of_it`: the frame of the
  cores alone covers at least 80% of the pixels the run does, so the
  cores cannot stop being drawn unnoticed.
- `few_or_small_or_translucent_particles_draw_without_a_depth_buffer`:
  too few, clipped, too small, translucent, or faded.
- `particles_past_the_storage_binding_draw_without_a_depth_buffer`: a run
  past the instances `instance_values` binds.

On an adapter that draws no occluded runs (Apple GPUs) these return early
and print a line starting with `skipping`.

With the core's inset set to zero the first three fail (919 to 2,125
pixels differ), so they do test the geometry.

## Checks

- `cargo fmt --all -- --check`
- `cargo clippy -p celesta-gpu-renderer --all-targets -- -D warnings`
- `cargo test -p celesta-gpu-renderer`: 496 passed, 1 failed, 2 ignored, after the rebase onto `d2c3018c`.
  After the review fixes that followed, only `tests::instances` and the
  unit tests of `occlusion.rs` were run again, on Vulkan and DX12.
  The failure is `tests::transform_3d::blurs_inside_a_plane_in_output_pixels`
  (`[254, 0, 0, 254]` where it expects `[255, 0, 0, 255]`), which fails
  the same way at `b1864626` on this GPU and draws no particles.
- The seven tests above also pass with `CELESTA_TEST_DRIVER=dx12`.
- `cargo test -p celesta-exporter` (after `cargo build -p celesta-codec-test`):
  275 unit tests passed. The 74 integration tests passed with
  `--test-threads=1` (104 s). Run in parallel under `cargo test` they
  hang on this machine; see below.
- Pixels and timings before against after: see the performance note.
  [`before.png`](2026-12-11-opaque-occlusion/before.png) and
  [`after.png`](2026-12-11-opaque-occlusion/after.png) are frame 29 of
  `instances-overdraw.tsx` at `b1864626` and after, scaled from 3840x2160
  to 960x540; the full-size frames are byte-identical.

## The exporter's integration tests hang under `cargo test` here

`cargo test -p celesta-exporter --test integration` did not finish on this
machine (RTX 4070): 41 to 48 of its 74 tests pass within a minute and the
rest never do, the process keeping one core busy for over an hour. It
hangs the same way at `b1864626`, so it is not this change. Each of the
unfinished tests passes alone in 1 to 5 seconds, and all 74 pass with
`--test-threads=1`.

This is the stall of
[mika-f/Celesta#152](https://github.com/mika-f/Celesta/pull/152) (`027ca38b`):
many wgpu devices alive in one process stall the NVIDIA driver. The GPU
renderer's tests take a process-wide lock for it (`GpuLockGuard` in
`crates/gpu-renderer/src/tests.rs`) and the plugins' tests a `gpu()` mutex
([2026-11-06-plugin-gpu-test-lock.md](2026-11-06-plugin-gpu-test-lock.md)),
but `crates/exporter/tests/integration/` has neither: every test builds
its own `Exporter` on a parallel thread. CI does not see it because
nextest runs each test in its own process. Not fixed here.

## The same change in #1012

[celesta-studio/Celesta#1012](https://github.com/celesta-studio/Celesta/pull/1012)
implements the same design from `2ebd69e8`, before #1011 merged. It
differs in what qualifies and in how it is built in:

- It takes runs without rotation or per-particle sizes, under an
  axis-aligned parent, with every particle opaque, of at least 4,096
  instances covering eight canvases; frames that composite and fitted
  targets keep the ordinary path. Here those all qualify when their cores
  cover enough.
- It adds the depth attachment to the frame's one pass and a
  `LayerWithDepth` pipeline for the other draws, and binds the instances
  to the cores through a bind group of its own. Here the run gets a pass
  of its own and the cores read #1011's `instance_values`.
- It is on for Apple GPUs, unverified. Here it is off there.

`two_occluded_runs_draw_around_translucent_layers` here has the shape of
its parity test (two qualifying runs with translucent draws between and
above them).

## Not done

- **Radeon.** No Radeon GPU was available. Nothing in the change is
  specific to a vendor, but it was neither timed nor checked for pixels
  there.
- **Apple GPUs.** The path is off there (`GpuRenderer::occlusion`). The
  design was written for an M4, where the same scene takes 84 ms a frame,
  so it is worth measuring; turning it on is
  `draws_occluded_runs` in `occlusion.rs`.
- **`cargo test --workspace`** was not run; only the GPU renderer's and
  the exporter's tests were.
- **The CPU side.** After this change the benchmark's scene is limited by
  `prepare_draws` (about 8 ms a frame: 99,000 particles, 1,000 text
  layers) and the hardware encoder (about 10 ms a 4K frame). Writing the
  particles on several threads was tried and made the export slower (see
  the performance note); it is not in the tree.
- **The exporter's start-up.** About 2 s of every export on this machine
  is starting the process, bundling the composition and setting up the
  GPU, a third of the benchmark's time after this change.
