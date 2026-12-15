# Avoid double preparation on `render_preview` scene errors and cache `render` readback resources (2026-12-15)

## Scope

Addresses the "`render_preview` prepares a failing frame twice" checklist item
from `celesta-studio/Celesta#701`, including caching `GpuRenderer::render`'s
offscreen RGBA texture and `MAP_READ` buffer by size.

## Changes

- **`crates/gpu-renderer/src/renderer.rs`**:
  - On macOS, `GpuRenderer::render_preview` now returns `Err(error)` immediately
    when `bridge.render(self, scene)` fails with `error.is_scene_error()`, and
    only falls back to `self.render(scene)` for bridge or GPU failures.
  - `GpuRenderer::render` reuses a size-keyed `render_readback: Option<RenderReadback>`
    cache (mirroring `encode_frame`'s `target_canvas`) instead of allocating a
    fresh scene-sized RGBA texture and `MAP_READ` buffer on every call. On poll
    or unpack errors, the cached buffer is unmapped before returning so later
    renders can reuse it.
- **`crates/gpu-renderer/src/readback.rs`**:
  - Added `RenderReadback` (holding the cached `Rgba8Unorm` texture, view,
    `MAP_READ` buffer, and `ReadbackLayout`), replacing the one-off
    `rgba_texture` helper.
- **`crates/gpu-renderer/src/tests.rs`** and **`crates/gpu-renderer/src/tests/readback.rs`**:
  - Added `render_preview_does_not_prepare_a_scene_error_twice` (macOS):
    verifies a missing-asset scene error increments `texture_generation` once,
    does not touch `render_readback`, and keeps `native_preview` intact.
    Confirmed failing before the fix (`left: 2, right: 1`) and passing after.
  - Added `render_preview_falls_back_after_a_bridge_error` (macOS): verifies a
    non-scene `NativePreview` bridge error (`0x0` even-dimension scene) still
    falls back to `render()` and returns `InvalidSurfaceSize`.
  - Added `render_caches_readback_texture_and_buffer_by_size`: verifies
    `render()` reuses both the texture and `MAP_READ` buffer across same-size
    frames, reallocates both on resize, and reuses the resized pair thereafter.

## Validation on macOS

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets --features runtime-tests --locked -- -D warnings`:
  passed with no warnings.
- `cargo test -p celesta-gpu-renderer --locked`: 593 passed, 0 failed, 2 ignored
  (`cargo-nextest` is not installed in this local environment).
- `git diff --check`: passed.
