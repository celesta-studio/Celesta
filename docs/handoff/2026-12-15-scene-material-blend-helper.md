# Shared blend alpha handling for scene material entry points (2026-12-15)

## Scope

Issue #677. The surface and outline blend entry points
(`scene_material_entry.wgsl`, `scene_material_outline_entry.wgsl`) each
clamped the material's alpha to 0…1 and discarded below 2⁻¹⁰. No change in
output.

## Changes

- `celesta_blend` in `scene_material_prelude.wgsl` clamps the alpha and
  discards below 2⁻¹⁰. `celesta_surface_blend` and `celesta_outline_blend`
  call it after the material has run, as before, so texture samples stay in
  uniform control flow. The `celesta_` prefix is already refused in
  material code, so the name cannot clash.
- The opaque and mask entry points are left as they are: each is one line
  that differs only in the material function it calls.

## Validation on Linux

- `cargo fmt --all --check` and
  `cargo clippy --workspace --all-targets --features runtime-tests --locked -- -D warnings`
  passed.
- `cargo nextest run -p celesta-gpu-renderer`: 577 passed, 12 failed,
  2 skipped, the same 12 failures as unmodified `main` on this machine (the
  local GL backend rejects the mask entry points' `sample_mask` write, and
  one font fallback case). CI runs the renderer tests on its own adapters.
