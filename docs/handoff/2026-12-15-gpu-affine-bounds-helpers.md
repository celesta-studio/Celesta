# Shared affine and bounds helpers in the GPU renderer (2026-12-15)

Part of #701 ("Shared affine and bounds helpers").

## Specification

Three helpers replace blocks that were copied across `crates/gpu-renderer`:

- `Affine::apply(x, y)` (`transform.rs`) places a point:
  `(a * x + c * y + tx, b * x + d * y + ty)`.
- `Affine::scale_axes(x, y)` (`transform.rs`) multiplies `a` and `b` by `x`
  and `c` and `d` by `y`, as placing a texture of one size at another does.
- `PixelBounds::of_points` (`bounds.rs`) boxes four points with the same
  `fold(f32::INFINITY, f32::min)` / `fold(f32::NEG_INFINITY, f32::max)` the
  copies used.

Users:

- Corners to `PixelBounds`: `Particle::quad` (`instances.rs`),
  `PreparedLayer::quad` (`layer.rs`), `PendingPath::shape_box` (`path.rs`) and
  `TextPlacement::bounds` (`text.rs`). `PreparedLayer::quad_corners_between`
  uses `apply` too.
- Axis scale: the image, PSD, video, plugin and scene layers in `prepare.rs`
  and `PreparedInstances::image_fields` (`instances.rs`).

## Implementation notes

The output is bit for bit the same. The helpers keep each expression's
operand order, Rust does not contract `a * x + c * y` into a fused multiply-add,
and each call site passes its corners in the order it used before, so the
min/max folds see the same values in the same order. The image layer in
`prepare.rs` computed its factor once per entry; it now computes it once, which
gives the same `f32`.

## Checks

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --features runtime-tests --locked -- -D warnings`
- `cargo nextest run -p celesta-gpu-renderer --locked`: no existing test
  changed. On the Linux machine used, the same 12 tests fail with and without
  the change (the GL backend rejects a scene material shader, and a font
  fallback test depends on the installed fonts); CI runs the full suite.
