# Variable font weights in the native renderer (#776)

This re-lands #923 on `main`. #923 was merged into the Renovate branch of
#520, which #1121 (cosmic-text 0.19) later replaced without it.

The native renderer shapes and rasterizes a named variable font at the
requested `fontWeight`. `matched_weight` still selects a face within the
family first. For a face with a `wght` axis, it returns the requested weight
clamped to that axis's range, and cosmic-text 0.19 draws that instance.
Static faces keep CSS nearest-weight matching; stylesheet families and their
private copies keep matching their `@font-face` descriptors. No other
variable axes are supported.

`cap_and_x_height` reads metrics from cosmic-text's `Font::metrics()`, which
follows the face's variation coordinates, instead of swash's default-instance
metrics, so measured cap and x heights follow the weight too.

Weights are not quantized: e.g. 437 remains 437 where the axis supports it.
Animations using many distinct values can still incur cosmic-text font
matching and cache costs.

## Fixture

`crates/renderer/tests/fixtures/CelestaVariableTest.ttf` is a renamed subset of
[Montserrat from Google Fonts](https://github.com/google/fonts/tree/main/ofl/montserrat)
under the SIL Open Font License 1.1 (see the adjacent license). The source
`Montserrat[wght].ttf` has SHA-256
`0f7b311b2f3279e4eef9b2f968bcdbab6e28f4daeb1f049f4f278a902bcd82f7`.
FontTools restricts its only axis, `wght`, to 200–800 and keeps the characters
in `CELESTA 0123456789`.

## Validation

- Without the `fonts.rs` change, the four new `font_tests` variable-weight
  tests fail on `main` (every glyph is drawn at the face's declared weight,
  200). Without the `shaping.rs` metrics change,
  `variable_weight_changes_measured_x_height` still fails. With both, they
  pass.
- `cargo fmt --all -- --check` and
  `cargo clippy -p celesta-renderer --all-targets -- -D warnings` pass.
- `cargo nextest run -p celesta-renderer`: everything passes except
  `does_not_report_glyphs_the_family_has_or_emoji` and
  `svg_text_draws_with_a_system_font`, which fail identically on `main` in an
  environment without the expected system fonts.
