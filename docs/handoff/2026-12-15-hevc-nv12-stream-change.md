# Media Foundation HEVC NV12 after a stream change

## Specification

Issue #1102. HEVC Video Extensions' decoder changes its output type on the
first `ReadSample` (`MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED`). The new NV12
type has no `MF_MT_YUV_MATRIX` or `MF_MT_VIDEO_CHROMA_SITING`, and the Source
Reader does not carry over the attributes `select_nv12` set, so
`NativeLayout::of` refused the type and the decode failed. The pixels are the
BT.709 limited 4:2:0 that `native_color` chose (equal to FFmpeg's). The owner
chose the investigation's candidate 1: after such a change, set the colour
again and read the type back.

## Implementation

- `plugins/mediafoundation/src/mf/decoder.rs`: `set_nv12_color` holds what
  `select_nv12` did after `select_output` (set `color_attributes`,
  `SetCurrentMediaType`, `GetCurrentMediaType`). On a type change in the NV12
  path, `Run::read` calls it when `lacks_only_color` holds, before
  `Layout::of` and `NativeLayout::of`.
- `lacks_only_color` holds when the new type lacks one of the matrix, range,
  and chroma siting and states nothing that disagrees with them or with the
  native type's primaries. 0 (unknown) counts as missing. The transfer is not
  compared: this decoder states gamma 2.2 for a BT.709 stream, and
  `NativeLayout::of` does not read it. A type with nothing missing (H.264's
  decoder keeps the colour) is used as given; a type with a disagreeing value
  is not overwritten and is refused as before.
- `tests/support/yuv_decode.rs`: the Windows aarch64 `ignore` from #1101 on
  `hevc_nv12_and_ten_bit_fallback_when_available` is gone.

Not changed: the RGBA path of the same file returns 64x48 with letterbox
bars (the aperture is not cropped); that is a separate issue.

## Checks

- `cargo fmt --check -p celesta-codec-mediafoundation`.
- The Media Foundation code builds only for Windows, so clippy and tests run
  in CI: `Plugins (Windows arm64)` runs the HEVC test (Windows x64 runners
  have no HEVC codec and skip it), and every Windows job runs the unit test
  `a_stream_change_type_takes_back_only_missing_color`.
