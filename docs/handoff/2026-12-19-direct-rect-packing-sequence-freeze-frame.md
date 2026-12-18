# Direct rect packing inside Sequence and FreezeFrame

## Scope

Enable direct `PackedRect` collection inside `<Sequence>` and `<FreezeFrame>` during GPU video export (`packedRects: true`) while preserving output parity and keeping direct packing disabled inside masks and `<Static>` subtrees. CPU export (`submit_frame`, `packedRects: false`) is unchanged and out of scope.

## Root cause

`childSequenceContext()` and `childFreezeContext()` in `packages/react/src/render.ts` constructed new `WalkContext` objects field-by-field and omitted `rectChunks`. As a result, `<Rect>` children inside any `<Sequence>` or `<FreezeFrame>` fell back to allocating full `Layer` objects that `packRects()` had to inspect and repack after walking the tree, missing the direct-packing path introduced in PR #1109.

## Changes

- `packages/react/src/render.ts`: spread `...context` in `childSequenceContext()` and `childFreezeContext()` so `rectChunks` (along with the rest of the inherited `WalkContext` fields) is preserved into `<Sequence>` and `<FreezeFrame>` subtrees while overriding timing, range, `frozen`, `idPrefix`, `mediaTime`, and `subtitles` as before.
- `packages/react/test/packed-rects.test.mts`: added Vitest unit tests verifying that:
  - direct `appendRect()` runs for `<Rect>` children inside `<Sequence>`, nested `<Sequence>`, `<FreezeFrame>`, nested `<FreezeFrame>`, and mixed `<Sequence>`/`<FreezeFrame>` trees (including short runs under 32 rects) without populating intermediate `Layer` objects prior to `packRects()`, with wire-identical output to `packRects(compact.scene)`;
  - direct `appendRect()` remains disabled inside `mask` and `<Static>` subtrees even when wrapped in `<Sequence>` or `<FreezeFrame>`, with wire-identical output.
- `packages/cli/test/compact-transforms.test.mts`: extended the packed-rect CLI integration test to cover `<Sequence>` and `<FreezeFrame>` rect runs.

## Measurements (Tesla T4, Vulkan hardware)

Measured on NVIDIA Tesla T4 (`vulkan (hardware) · Tesla T4`, driver 580.196.07) using release `celesta` CLI + `celesta-test-codec` (lossless `.ctst` container), 30 frames (`--from 0.100 --to 1.100`, 1920x1080 @ 30fps) after a 3-frame warm-up, on `examples/large-scene/index.tsx` (1,100 animated rects + 1,100 text layers, font substituted with bundled `IBMPlexMono-Regular.ttf`) wrapped in `<Sequence>` or `<FreezeFrame>`:

| Composition (30 frames) | Before (`main`) render | After render | Render delta | Before wall | After wall | Output parity (`.ctst` SHA-256) |
| --- | --- | --- | --- | --- | --- | --- |
| `<Sequence>` | `18.35 s` | `15.85 s` | `-2.50 s` (`-13.6%`) | `20.22 s` | `17.75 s` | Byte-identical (`5a6c80c0ae01d6d8...`) |
| `<FreezeFrame>` | `18.84 s` | `16.31 s` | `-2.53 s` (`-13.4%`) | `20.71 s` | `18.18 s` | Byte-identical (`ad1f17f67a5dc43e...`) |

Frame 3 PNG still exports (`--frame 3`) of the `<Sequence>` scene before and after are also byte-identical (`15218f5c6109de85...`).

## Validation

- `pnpm run build:runtime` (19/19 tasks succeeded)
- `pnpm --filter @celesta.studio/react test` (55 files, 460 tests passed)
- `pnpm --filter @celesta.studio/cli test` (32 files, 228 tests passed)
- `pnpm run lint` (passed)
- `cargo test -p celesta-react-bridge --lib` (138 tests passed)
