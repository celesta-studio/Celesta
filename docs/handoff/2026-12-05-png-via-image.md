# PNG stills through `image`'s `PngEncoder` (2026-12-05)

Issue #925, split from #704 by #924.

## Problem

`celesta-media-image` encoded JPEG through `image` but PNG through the `png`
crate directly, so it carried a direct `png` dependency that `image` already
brings in. The open questions were how the named `compression` levels map to
`image`'s settings, and whether `default_png_is_todays_png` (byte parity with
the old still export) has to change.

## Change

- `image` gets its `png` feature; `png` moves to `[dev-dependencies]`, where
  the tests use it as the reference encoder and decoder. `Cargo.lock` does
  not change: `image` already resolved `png` 0.18.1.
- `builtin/png` encodes with `PngEncoder::new_with_quality(.., compression,
  filter)` and `write_image`, the same call shape as the JPEG branch.

### Compression levels

`png::Encoder::set_compression(level)` sets a DEFLATE level and a filter.
`PngEncoder` calls `set_compression` with the level it maps from
`CompressionType`, then `set_filter` with its own `FilterType`, which
replaces the filter `set_compression` chose. So each named level maps to a
pair (`png_level` in `encoders.rs`):

| Setting | `CompressionType` | `FilterType` | `png` crate equivalent |
| --- | --- | --- | --- |
| `none` | `Uncompressed` | `NoFilter` | `NoCompression` |
| `fastest` | `Fast` | `Up` | `Fastest` |
| `fast` | `Fast` | `Adaptive` | `Fast` |
| `balanced` (default) | `Default` | `Adaptive` | `Balanced`, the crate default |
| `high` | `Best` | `Adaptive` | `High` |

`png` 0.18.1 has no simple level whose filter is `Up` other than `Fastest`;
`image` has no `CompressionType` for it, so `fastest` is `Fast`'s DEFLATE
(`FdeflateUltraFast`) with `Up`, which is exactly what `Fastest` sets.

Every level writes the same bytes as before. The user-facing settings, their
labels and the user guide are unchanged.

### 16-bit

`PngEncoder::write_image` takes 16-bit samples in native byte order and
swaps them to big-endian itself. `rgba16` frames are little-endian, so the
encoder swaps only on a big-endian target, which keeps the samples correct
there too.

## Tests

- `default_png_is_todays_png` is unchanged in what it checks: default
  settings give the bytes of `png::Encoder` with no `set_compression` call.
  Its reference is now the `png_crate` test helper.
- `png_takes_sixteen_bits_and_compression` no longer reads the chosen
  `png::Compression` through `Debug`. It checks bytes instead: each of the
  five levels equals the `png` crate's level of that name, `balanced` also
  equals the crate's defaults, default 16-bit equals the crate's 16-bit, and
  16-bit `fastest` equals the crate's `Fastest`.
- On the 7×5 test frame, 8-bit `fastest` written with `Adaptive` instead of
  `Up` happens to give the same bytes; the 16-bit `fastest` check catches
  that mapping mistake (checked by making it, seeing the test fail, and
  reverting).

## Checks

- `cargo test -p celesta-media-image`: 27 passed.
- `cargo test -p celesta-exporter --lib`: 274 passed (after
  `cargo build -p celesta-codec-test`, which one test needs).
- `cargo fmt --check` and `cargo clippy -p celesta-media-image --all-targets
  -- -D warnings` pass.
- No rendering change: the encoded bytes are the same, so there are no
  before/after screenshots.
