# Instances: 99,000 opaque circles over each other

Decision: draw each kind of layer content (texture, rect, rect without
stroke or clip, path, projected plane) with its own fragment shader and
pipeline. The scene below renders in about half the time. In a few scenes a
handful of pixels differ from before by one code; see "Pixels".

## The scene

[`instances-overdraw.tsx`](../../crates/react-bridge/examples/instances-overdraw.tsx):
one `<Instances shape="circle">` of 99,000 opaque circles, 44 units across
in a 1000x1000 layout, stretched 3.84 by 2.16 to fill 3840x2160 at 30 fps.
Each frame shades about 1.3 billion pixels, the frame about 155 times
over (the circles' quads cover 1.6 billion before the frame's edges cut
them). Nearly all of the time is the GPU shading them: the main thread
waits in `GpuRenderer::submit`.

```sh
export PKG_CONFIG_PATH="$(brew --prefix ffmpeg@8)/lib/pkgconfig"
cargo build --release -p celesta-exporter
CELESTA_PLUGIN_PATH="$PWD/plugins/dist" target/release/celesta-exporter \
  --react crates/react-bridge/examples/instances-overdraw.tsx out.mp4 --to 2
```

`--to 2` exports 60 frames. "Render" below is the renderer's share of the
export as the exporter reports it; "wall" is the whole process.

## Method

Apple M4 MacBook Air (no fan), macOS 26.6.2, Node v26.15.0, release
builds. Before is `cf6dcc24`; after is this change. The two binaries are
kept side by side and run alternately with 30 s of rest before each run;
medians are shown.

## Results

The overdraw scene, 60 frames at 3840x2160, five rounds:

| | Before | After | Change |
| --- | ---: | ---: | ---: |
| Render, median (range) | 9.83 s (9.74–9.89) | 5.05 s (4.94–5.10) | −48.6% |
| Wall, median (range) | 10.12 s (10.03–10.35) | 5.35 s (5.22–5.40) | −47.1% |
| Render per frame | 164 ms | 84 ms | |

Ordinary scenes, to check that switching pipelines inside a pass costs
nothing: `celesta-bench run --frames 120 --size 1920x1080`, milliseconds
per frame, five rounds, median (range):

| Workload | Before | After | Change |
| --- | ---: | ---: | ---: |
| supernova | 25.63 (25.51–25.72) | 23.63 (23.48–23.71) | −7.8% |
| nebula | 4.870 (4.866–4.874) | 4.128 (4.119–4.158) | −15.3% |
| spectra | 3.312 (3.295–3.320) | 2.813 (2.797–2.824) | −15.1% |
| rings | 1.139 (1.137–1.140) | 0.911 (0.910–0.914) | −20.0% |
| blur | 4.825 (4.799–4.832) | 4.375 (4.330–4.383) | −9.3% |
| ribbons | 0.577 (0.570–0.587) | 0.460 (0.453–0.470) | −20.3% |
| text | 0.638 (0.634–0.641) | 0.545 (0.536–0.551) | −14.6% |
| shapes | 1.182 (1.177–1.184) | 1.062 (1.057–1.070) | −10.2% |
| masks | 1.006 (1.000–1.018) | 0.900 (0.891–0.910) | −10.5% |
| images | 0.813 (0.811–0.817) | 0.619 (0.616–0.626) | −23.9% |
| shaders | 1.540 (1.538–1.542) | 1.125 (1.101–1.130) | −27.0% |

No workload is slower. Text, images and effect scenes gain because a
texture's fragments no longer read the values a rect or a path needs. In
every round the "before" binary ran first, each after its own 30 s rest.

For scale, a Skia and Metal renderer draws an equivalent scene in about
31 ms a frame.

## Where the time goes

[`flat-varyings.md`](flat-varyings.md) followed this up and corrects two
rows below: the constant-colour variants were apparently not overdrawn at
all (with a constant alpha of 1 the GPU seems to skip hidden fragments; a
reading of the timings and of the compiled code, which has no blend), so
0.86 s is not the floor and interpolated values are not free. The first
two bullets under the table, drawn from those rows, are wrong for the same
reason: a float costs a fragment whether it is flat or interpolated, a
flat one about half as much again. It also found an interpolation that is
byte-identical, which is now used on Apple GPUs.

Variants of the fragment shader, each timed on the same 60 frames (render
seconds, stroke-free rect pipeline unless noted). The first two rows are
medians of three alternating rounds; the others are single runs in one
sitting:

| Fragment shader | Render |
| --- | ---: |
| Before: one shader for every kind, with `discard` | 9.82 s |
| Rect without stroke or clip (this change) | 5.06 s |
| The same without the coverage steps | 5.08 s |
| Only the corner branch of the distance | 5.00 s |
| Only the straight-edge branch of the distance | 4.65 s |
| A plain circle edge from the scene position | 4.72 s |
| Scene position through the instance's inverse matrix, no distance | 3.93 s |
| Four flat `vec4`s summed | 5.05 s |
| Fill and opacity (two flat values) | 2.0–2.2 s |
| Fill alone (one flat `vec4`) | 1.77 s |
| Reading `position`, `uv` or the interpolated scene position | ~0.9 s |
| A constant colour | 0.86 s |

- A constant colour is the floor: rasterizing and blending 77 billion
  fragments takes 0.86 s.
- Interpolated values are free. Every **flat** value a fragment reads costs
  about 0.2 s per float over these fragments: one `vec4` adds 0.9 s, four
  add 4.2 s. That is the gap between "the simplest circle" and "a constant
  colour": the simplest circle still reads the instance's matrix, size and
  fill, all flat.
- The arithmetic (the distance, the coverage steps, the derivative-free
  footprint) is about 1 s of the 5.
- The old shader read about thirteen flat `vec4`s whatever it drew, since
  the texture, path, stroke, clip and gradient branches all stay live in
  one entry point. The rect-only shader reads what a rect needs.
- Taking `discard` out of the old shader for everything but projected
  planes took it from 9.82 s to 7.50 s.

This was found by cutting the shader down and timing each cut, not with
Xcode's GPU profiler or a Metal System Trace, which the session that did
this work could not drive. Why a flat value costs this much on this GPU
(per-fragment fetches from the provoking vertex's outputs rather than
values carried per primitive, at a guess) is not established.

### Not taken: interpolated instead of flat

Declaring the per-instance values `@interpolate(linear)` (they are equal
at all four corners, but `linear` interpolation does not return that value
bit for bit on this GPU; the default interpolation does, see
[`flat-varyings.md`](flat-varyings.md)) took the
scene from 5.06 s to 4.03–4.11 s. It changed hundreds of pixels by one
code in `supernova`, so it was left out. Skipping what opaque particles
hide is the larger remaining gain; see
[the design](../superpowers/specs/2026-12-11-opaque-overdraw-design.md).

## Pixels

Metal compiles shaders with fast math, so an expression can round
differently in a different entry point. `celesta-bench run --frames 10 --dump DIR` at
1920x1080 saves each workload's last frame; frame 10, before against
after:

| Workload | Differing pixels | Largest difference |
| --- | ---: | ---: |
| blur, color-filters, images, masks, shader-chain, shader-nest, shaders, spectra, text | 0 | — |
| nebula | 2 | 1 code |
| ribbons | 2 | 1 code |
| rings | 2 | 1 code |
| shapes | 7 | 1 code |
| supernova | 8 | 1 code |

A frame has 2,073,600 pixels. Frames 0, 29 and 59 of the overdraw scene
at 3840x2160 are byte-identical. Two runs of the same binary are
byte-identical, so the differences come from the shaders, not from noise.

Which shader a plain rect gets depends on its neighbours: it is drawn as
a stroked or clipped rect is when it shares a draw with one, and a run of
256 or more gets a draw of its own (`PLAIN_RECT_RUN` in `prepare.rs`). So
a rect that does not change can move by one code from one frame to the
next when a neighbour gains or loses a stroke or a clip, or its run
crosses 256.

A single shader for every flat kind, with `discard` kept only for
projected planes, is byte-identical everywhere and renders the scene in
7.50 s; it was the fallback had the differences not been acceptable.
