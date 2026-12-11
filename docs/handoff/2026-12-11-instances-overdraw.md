# A pipeline per kind of layer content (2026-12-11)

99,000 opaque circles stretched over a 4K frame took about 165 ms a frame
in the GPU renderer, nearly all of it the GPU shading pixels. This task
made the scene reproducible, found where the time goes, and cut it to
about 84 ms by drawing each kind of content with its own fragment shader.
The numbers are in
[`docs/performance/instances-overdraw.md`](../performance/instances-overdraw.md).

## Specification

- A scene of our own that reproduces the load:
  [`instances-overdraw.tsx`](../../crates/react-bridge/examples/instances-overdraw.tsx).
- Fragment shaders split by what a draw holds. `discard` stays only where a
  projected plane needs it.
- Find what the rest of the time is spent on.
- Design, but do not build without a design, a way to skip pixels that
  opaque particles hide:
  [the design](../superpowers/specs/2026-12-11-opaque-overdraw-design.md).
- GPU and CPU output stay in step, and
  `crates/gpu-renderer/src/tests/instances.rs` keeps passing.

## What was decided

Three designs were measured (render time of 60 frames of the overdraw
scene, medians of three alternating rounds):

| Design | Render | Pixels against before |
| --- | ---: | --- |
| Before | 9.82 s | — |
| A: one shader for everything flat, `discard` only for planes | 7.50 s | identical everywhere |
| B: one shader per kind of content | 5.06 s | a few pixels one code off in some scenes |
| C: B, with per-instance values interpolated instead of flat | 4.03 s | hundreds of pixels one code off |

Metal compiles shaders with fast math, so the same expression inside a
different entry point can round differently in the last bit; after the
readback's dither that is at most one code in a pixel here and there. Only
A is byte-identical on every workload. The owner chose **B** on
2026-12-11, accepting those differences. C was not taken and its code is
not in the tree.

## Implementation

- **`layer.wgsl`.** `layer_color` is split into `texture_color`,
  `rect_color`, `plain_rect_color` (a rect with no stroke) and
  `path_color`. Entry points: `fs_texture`, `fs_rect`, `fs_plain_rect`
  (no stroke, no clip), `fs_path`, `fs_plane` (the old `fs_main`: any
  kind, perspective derivatives, `discard`), `fs_blend` (any flat kind,
  no `discard`) and `fs_blend_plane` (the old `fs_blend`).
- **`pipeline.rs`.** `DrawContent { Texture, Rect, PlainRect, Path, Plane }`
  and `PipelineKind { Layer(DrawContent), Blit, Blend, BlendPlane }`.
  The renderer builds the canvas format's five `Layer` pipelines when it
  is created (about 2.5 ms more setup with a warm shader cache); the
  blends and other formats are made on first use.
- **`layer.rs`, `instances.rs`.** `draw_content()` names a layer's kind: a
  rect without stroke or clip is `PlainRect`, a projected canvas is
  `Plane`, an `Instances` layer is `PlainRect` unless clipped (`Rect`) or
  images (`Texture`).
- **`prepare.rs`.** `push_draw` joins consecutive draws of the same
  texture and kind as before. A `Rect` run and a `PlainRect` run join as
  `Rect`, so interleaved rects do not become a draw each, unless either
  run has 256 instances or more (`PLAIN_RECT_RUN`): a long plain run is
  worth its own pipeline.
- **`compositor.rs`, `encode.rs`.** A pass sets the pipeline again only
  when a draw's kind differs from the previous draw's.
  `canvas_pipelines` collects the kinds a frame's steps need so they exist
  before the pass begins.
- **Tests** in `crates/gpu-renderer/src/tests/instances.rs`:
  `plain_rects_shade_alike_through_either_rect_pipeline`,
  `rects_of_both_kinds_share_a_draw_unless_a_run_is_long`,
  `a_lone_rect_without_stroke_or_clip_is_a_plain_rect`,
  `a_one_tile_path_stays_out_of_a_rect_draw` and
  `clipped_image_instances_match_the_cpu_renderer`.
- **A particle left out** (a value that is not finite) is written as the
  kind its layer's draw shades, so an image layer's is a texture instance.

No composition API or user-facing behaviour changed, so the user guide and
the Celesta Agent Skill are untouched.

## Checks

- `cargo clippy -p celesta-gpu-renderer --all-targets -- -D warnings`
- `cargo test -p celesta-gpu-renderer` (486 passed, 2 ignored)
- `cargo fmt --all -- --check` and `cargo test --workspace` (3,818 passed,
  2 ignored)
- Frames 0, 29 and 59 of the overdraw scene at 3840x2160: byte-identical
  before and after.
- `celesta-bench run --frames 10 --dump DIR` (each workload's last frame),
  before against after: see the table in the performance note.
- Timings: separate binaries of `cf6dcc24` and of this change, run
  alternately with 30 s rests, medians of five rounds. (The comparison of
  designs above was an earlier sitting of three rounds.)

## Limits of what was checked

- The cause of the remaining time was found by removing parts of the
  shader and timing each variant, not with Xcode's GPU profiler or a Metal
  System Trace: the session could not drive those tools.
- Everything was measured on one Apple M4 (Metal). Other backends compile
  the shaders without Metal's fast math; neither the timings nor the
  one-code differences were checked there.
