# Skipping what opaque particles hide

Decision: a long run of plain rects (an `<Instances>` layer of rects or
circles) whose opaque particles cover their canvas several times over is
drawn in a pass of its own with a depth buffer, so the GPU shades each
pixel about once instead of once per particle over it. On an RTX 4070 the
4K benchmark scene below renders in 4.00 s instead of 5.93 s, and every
pixel is the same. Off on Apple GPUs, where it was not measured.

The design is
[`2026-12-11-opaque-overdraw-design.md`](../superpowers/specs/2026-12-11-opaque-overdraw-design.md);
the code is `crates/gpu-renderer/src/occlusion.rs` and
`vs_plain_rect_core` in `layer.wgsl`.

## The scenes

- **The grid**: the scene of fframes' `render-bench/vs-remotion`
  benchmark, ported to Celesta. 3840x2160 at 30 fps, 99,000 opaque circles
  that move and change colour every frame and 1,000 changing DM Sans
  digits, in 20 panels laid out in a 1000x1000 box stretched to the frame.
  The circles are one `<Instances shape="circle">`, the digits 1,000
  `<Text>` layers. 300 frames are timed. The port is not in the tree: it
  needs DM Sans, whose licence text the tree does not have.
- **The overdraw scene**:
  [`instances-overdraw.tsx`](../../crates/react-bridge/examples/instances-overdraw.tsx),
  the 99,000 circles alone, 60 frames
  ([instances-overdraw.md](instances-overdraw.md)).

Both shade about 1.3 billion pixels a frame before this change, the frame
about 155 times over.

## Method

Intel Core i7-13700F, NVIDIA GeForce RTX 4070 (driver 621.47), Windows 11,
Node v26.15.0, release builds. Before is `b1864626`; after is this change as it stood on that commit.
The timings were not repeated after the rebase onto `d2c3018c`, which
adds one commit below this change, nor after the review fixes.
The two `celesta-exporter` binaries are kept side by side and run
alternately, before first, with 5 s of rest before each run. Medians are
shown, with the range in brackets. "Render" is the renderer's share of the
export as `CELESTA_EXPORT_TIMING=1` reports it; "wall" is the whole
process, which adds about 2 s of start-up, bundling and GPU setup.

```sh
CELESTA_PLUGIN_PATH="$PWD/plugins/dist" CELESTA_EXPORT_TIMING=1 \
  target/release/celesta-exporter --no-ui --overwrite \
  --react crates/react-bridge/examples/instances-overdraw.tsx out.mp4 --to 2 \
  --video-encoder mediafoundation/h264 --video-option rateControl=bitrate \
  --video-option bitrate=8000000 --video-option keyframeInterval=30
```

## Results

The grid, 300 frames at 3840x2160:

| Driver, encoder | Rounds | | Before | After | Change |
| --- | ---: | --- | ---: | ---: | ---: |
| Vulkan, Media Foundation H.264 (NVENC) | 5 | Render | 5.93 s (5.90–5.95) | 4.00 s (3.90–4.08) | −33% |
| | | Wall | 7.98 s (7.95–8.21) | 6.08 s (6.02–6.19) | −24% |
| Direct3D 12, Media Foundation H.264 | 3 | Render | 7.12 s (7.04–7.24) | 4.70 s (4.68–5.35) | −34% |
| | | Wall | 10.20 s (9.96–10.36) | 7.88 s (7.59–8.22) | −23% |
| Vulkan, libx264 medium at 8 Mbps | 3 | Render | 12.56 s (12.45–12.58) | 12.36 s (12.25–12.48) | −2% |
| | | Wall | 15.47 s (15.45–15.55) | 15.30 s (15.14–15.45) | −1% |

The overdraw scene, 60 frames at 3840x2160, Vulkan and Media Foundation,
five rounds:

| | Before | After | Change |
| --- | ---: | ---: | ---: |
| Render | 0.98 s (0.97–0.99) | 0.72 s (0.71–0.74) | −27% |
| Render per frame | 16.3 ms | 12.0 ms | |
| Wall | 2.97 s (2.95–3.01) | 2.71 s (2.69–2.73) | −9% |

With libx264 the export waits for the encoder (about 41 ms a frame at 4K),
so drawing faster changes nothing.

## Where the time goes

The grid with Vulkan and Media Foundation, from timers added to the
exporter's loop and to `GpuRenderer::submit` and taken out again; seconds
over the 300 frames, the range of four runs each:

| | Before | After |
| --- | ---: | ---: |
| Render, as reported | 5.84–6.00 | 3.85–4.03 |
| `prepare_draws` (CPU) | 2.1–2.5 | 2.5–2.6 |
| Waiting for the GPU to finish the frame three back | 2.65–2.97 | 0.00 |
| Waiting in `encode_frame` | 0.5 | 0.85–0.95 |
| Waiting for the scene from React | 0.02 | 0.02–0.03 |

- Before, the GPU was the limit: about 19.5 ms a frame, and the main
  thread waited for it.
- After, it is not: the main thread no longer waits for a frame to be
  drawn. What is left is `prepare_draws` (about 8 ms a frame here: 99,000
  particles and 1,000 text layers) and the encoder.
- The encoder's own limit: the grid without its circles renders in about
  3.0 s, with the main thread waiting 1.9 s in `encode_frame`. Media
  Foundation's hardware H.264 encoder takes about 10 ms a 4K frame on this
  machine, so 3.0 s is the least this export can take whatever is drawn.
- With the circles a tenth of their size (no overdraw to speak of) the
  grid rendered in 3.85 s before this change. That is where it is now.

## Pixels

Nothing changes. Checked before against after, on the change as first
written; the checks were not repeated after the review fixes, of which
one gives more scaled or turned circles a core (the parity tests were):

- Frames 3, 150 and 302 of the grid and frames 0, 29 and 59 of the
  overdraw scene, as 3840x2160 PNGs: byte-identical.
- The grid's two MP4s from Media Foundation decode to the same 300 frames
  (`ffmpeg -f framemd5`).
- `celesta-bench run --frames 10 --size 1920x1080 --dump DIR`, the last
  frame of all 14 workloads: byte-identical.
- The tests named in
  [the handoff note](../handoff/2026-12-11-opaque-occlusion.md) render
  piles of particles with the depth buffer and without it and require the
  same bytes, on Vulkan and on Direct3D 12.

## Scenes that never qualify

`celesta-bench run --frames 120 --size 1920x1080`, milliseconds per frame,
three rounds, before first, median (range):

| Workload | Before | After | Change |
| --- | ---: | ---: | ---: |
| supernova | 7.958 (7.844–8.488) | 7.946 (7.716–8.156) | −0.2% |
| nebula | 4.626 (4.430–4.812) | 4.587 (4.441–4.755) | −0.8% |
| spectra | 3.055 (2.961–3.175) | 2.979 (2.977–3.332) | −2.5% |
| rings | 2.084 (2.031–2.108) | 2.117 (2.006–2.187) | +1.6% |
| blur | 1.874 (1.856–2.045) | 1.958 (1.899–2.063) | +4.5% |
| ribbons | 1.893 (1.823–2.000) | 1.898 (1.811–1.983) | +0.3% |
| text | 1.997 (1.907–2.099) | 1.940 (1.919–1.985) | −2.9% |
| shapes | 1.816 (1.751–1.863) | 1.886 (1.680–1.990) | +3.9% |
| masks | 1.777 (1.748–1.888) | 1.846 (1.773–1.918) | +3.9% |
| images | 1.807 (1.776–1.832) | 1.914 (1.876–1.996) | +5.9% |
| shaders | 1.838 (1.809–1.851) | 1.854 (1.786–1.904) | +0.9% |
| shader-chain | 1.863 (1.784–2.037) | 1.911 (1.807–1.922) | +2.6% |
| shader-nest | 1.779 (1.763–1.945) | 1.847 (1.830–2.023) | +3.8% |
| color-filters | 1.880 (1.760–1.885) | 1.869 (1.745–1.907) | −0.6% |

The small workloads sit at this machine's floor of about 1.8 ms a frame
and vary by several percent from run to run. The ones that looked slower
were run again with 300 frames, eight rounds, after first:

| Workload | Before | After | Change |
| --- | ---: | ---: | ---: |
| images | 1.852 (1.755–2.152) | 1.843 (1.763–1.876) | −0.5% |
| blur | 2.012 (1.869–2.458) | 1.950 (1.852–2.719) | −3.1% |
| shapes | 1.837 (1.762–2.417) | 1.831 (1.756–2.724) | −0.3% |
| masks | 1.844 (1.725–2.030) | 1.819 (1.736–2.035) | −1.4% |
| shader-nest | 1.840 (1.778–1.968) | 1.839 (1.766–1.960) | −0.1% |
| rings | 2.069 (1.972–2.136) | 2.025 (1.961–2.127) | −2.1% |

No workload is slower. A frame without a qualifying run has no depth
buffer, no extra pass and no extra pipeline.

## Against fframes and Remotion

fframes' `render-bench/vs-remotion/run.mjs`, with an engine added that
runs `celesta-exporter` on the port of its scene: one complete 300-frame
3840x2160 H.264 MP4 export each, 8 Mbps, on the machine above. One run
each, except the Celesta rows, which were run before and after.

| Pipeline | Encoder | Complete MP4 export |
| --- | --- | ---: |
| Celesta, after | Media Foundation H.264 (NVENC) | 6.19 s |
| Celesta, before | Media Foundation H.264 (NVENC) | 7.84 s |
| Celesta, before and after | libx264 medium | 14.8–16.2 s |
| fframes, Skia GPU (Vulkan) | libx264 medium | 26.27 s |
| fframes, CPU | libx264 medium | 101.10 s |
| Remotion + FFmpeg, 18 tabs | libx264 medium | 231.29 s |
| Remotion + MediaBunny | WebCodecs H.264 | 259.48 s |

The rows are not like for like:

- Celesta's time is the whole `celesta-exporter` process, started once for
  a three-frame warm-up and again for the timed export, so it includes
  about 2 s of start-up, bundling and GPU setup. The others are timed
  inside a process that has already warmed up.
- Off macOS the script gives fframes and Remotion + FFmpeg libx264, not a
  hardware encoder, so those rows are mostly encoding. Celesta's first two
  rows use the GPU's encoder.
- Celesta draws the circles as one `<Instances>` layer; Remotion renders
  100,000 keyed components.

## Not taken: writing the particles' instances on several threads

`prepare_draws` writes 14 MB of instances a frame for 99,000 particles
and measures their bounds, about 4 ms a frame together. Doing both on
rayon's threads took `prepare_draws` from 2.6 s to 2.0 s over the 300
frames, and the export got slower: 5.0–5.25 s of render against 4.4–4.8 s
in four alternating rounds of one sitting (a slower one than the tables
above), the main thread waiting about a second longer in `encode_frame`. The writes did not get faster past two threads. Why the
encoder falls behind was not established (the threads compete with the
encoder plugin's process and the React bridge for cores, at a guess). The
code is not in the tree.

## Limits of what was measured

- One machine and one GPU. No Radeon was available: the change uses
  nothing specific to a vendor (a `Depth32Float` attachment, a depth test,
  and a storage buffer read in a vertex shader), but neither its speed nor
  its pixels were checked there, nor on Intel or Apple GPUs.
- The fframes and Remotion rows are single runs.
- Timings of an export depend on the encoder: with libx264 this change
  does not show.
