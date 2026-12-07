# GPU rendering cost and performance optimization

## What is cheap vs expensive per frame

| Cheap | Expensive (minimize per frame) |
| --- | --- |
| Thousands of flat or animated-gradient `<Rect>` and `<Circle>` layers | Per-layer `blur`, `glow`, `shadow`, or custom `shader` (each isolates to an offscreen GPU target with multi-pass filtering) |
| Animating `x`, `y`, `scale`, `rotation`, and `opacity` | Non-`'normal'` `blendMode` on many individual layers (each copies and blends against the backdrop) |
| `<Text>`, `<Image>`, and SVG layers whose string, style, and drawn scale stay constant (cached as GPU textures) | Mutating `<Text>` strings, gradient fill colors, or continuously zooming text scale every frame (re-rasterizes text when scale changes by >~9%) |
| Tens of `<Path>` layers batching multi-segment line art | Thousands of individual `<Path>` layers rebuilt on CPU every frame, or hundreds of `<Rect>`s faking a curve |

## High-impact optimizations

1. **Wrap unchanging subtrees in `<Static deps={[…]}>`** ([react-core.md](react-core.md#static-unchanging-subtrees)): `100,000` static layers drop from `~85+ ms/frame` to `~7 ms/frame`. Move or fade the whole static block via an outer `<Group>`.
2. **Batch particles and repeating marks into `<Instances>`** (or `<PatternBackground>`): `100,000` particles in one `<Instances>` layer cost `~10 ms/frame` vs `~180 ms/frame` as separate `<Rect>`s. Reuse module-level `Float32Array`/`Uint8Array` buffers in place.
3. **Hoist effects and blend modes onto a single `<Group>`:** Applying one `glow` or `blendMode="add"` to a `<Group>` of 30 elements runs one GPU pass instead of 30.
4. **Fake small point glows with radial-gradient `<Rect>`s:** A `40×40` radial gradient fading `#FFE8C0 → #FFE8C000` animated via `opacity`/`scale` avoids offscreen `glow` passes completely.
5. **Merge strokes sharing width/color into a single `<Path>`** using multiple `moveTo` subpaths.

## Isolating slow timeline spans

`stats.renderFps` in `--json` measures `min(render speed, encoder speed)`. To benchmark GPU rendering without encoder bottlenecks, sample short `--from`/`--to` windows using fast encoding (e.g. hardware H.264 or `--video-encoder ffmpeg-x264/libx264 --video-option preset=ultrafast`):

```sh
for t in 0 10 20 30; do
  Celesta-export --json --overwrite --from $t --to $((t + 4)) --react film.tsx /tmp/bench.mp4
done
```

Render a contact sheet of the slowest window to spot dense per-layer effects or unbatched geometry.
