# Media Foundation HEVC NV12 after a stream change

## Specification

Issue #1102. HEVC Video Extensions' decoder changes its output type on the
first `ReadSample` (`MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED`). The new NV12
type has no `MF_MT_YUV_MATRIX` or `MF_MT_VIDEO_CHROMA_SITING`, and the Source
Reader does not carry over the attributes `select_nv12` set, so
`NativeLayout::of` refused the type and the decode failed. The pixels are the
BT.709 limited 4:2:0 that `native_color` derives (equal to FFmpeg's).

The same file's RGBA path returned a 64x48 frame: the video processor fitted
the 64x36 display aperture into the coded-size RGB32 frame, centred, with 6
black rows above and below.

Owner decisions (2026-12-15):

- After a stream change, do not touch the decoder or the reader's type.
  Re-derive the expected color from the native type, and when the new type
  only lacks color attributes, treat the missing ones as that color. Keep
  the guard against stated values that disagree.
- Fix the RGBA letterbox in the same change by asking for the display size
  in the RGB32 output type, not by cropping.

## Implementation

`plugins/mediafoundation/src/mf/decoder.rs`:

- `Run::read`, on a type change in the NV12 path: re-reads the native type
  (`GetNativeMediaType`) and derives the expected color with `native_color`,
  as `Run::open` does. When `lacks_only_color` holds, `with_color` writes the
  expected matrix, range and chroma siting into a copy of the type
  (`CopyAllItems`). `NativeLayout::of` reads that copy. The reader's type is
  not changed. When the color cannot be derived again, the color from `open`
  is expected and nothing is filled in, as before.
- `lacks_only_color` holds when the new type lacks one of the matrix, range,
  and chroma siting, and states nothing that disagrees with them or with the
  native type's primaries. 0 (unknown) counts as missing. The transfer is not
  compared: this decoder states gamma 2.2 for a BT.709 stream, and
  `NativeLayout::of` does not read it.
- Why not set the type again: a first version set the completed type back
  with `SetCurrentMediaType` after the change. That flushes the frames the
  decoder holds. On Windows x64 an untagged H.264 file (no matrix in the
  changed type) then gave a different frame at t=0.25 (CI run 49626894090).
- `select_rgb32`: after `select_output` picks RGB32, when the type's frame
  size is not the probe's display size, it sets `MF_MT_FRAME_SIZE` to the
  display size and `MF_MT_DEFAULT_STRIDE` to match, keeping its sign. It also
  drops the sample size and apertures, then sets the type again. This happens
  before the first read, so no decoded frame is lost. The reader's own type
  is kept if it refuses.
- `tests/support/yuv_decode.rs`: `hevc_nv12_and_ten_bit_fallback_when_available`
  is still ignored on Windows aarch64, now for the decoder hang (#1105, see
  below) and no longer for #1102. `rgba_gate`
  takes its limit. It is `HEVC_RGBA_LIMIT` (6) for HEVC and `RGBA_LIMIT` (4)
  for everything else, as the owner decided. The video processor and our
  NV12-to-RGBA conversion upsample and round 4:2:0 chroma differently. On
  Windows arm64 with HEVC Video Extensions, the 64x36 file differed by max 5
  (mean 0.26) at t=1, and by max 3 at earlier times.

## Checks

- `cargo fmt --check -p celesta-codec-mediafoundation`.
- The Media Foundation code builds only for Windows, so clippy and the tests
  run in CI. `exercise` decodes at 0 to 5 s, with seeks back and prefetch,
  over both transports. At each time it compares NV12 with FFmpeg and our
  RGBA with NV12 converted to RGBA. H.264 runs on every Windows job. HEVC
  could only run on `Plugins (Windows arm64)`, because x64 runners have no
  HEVC codec. It is ignored there (#1105), so run it with `--ignored` on a
  machine with HEVC Video Extensions. The unit test `a_stream_change_type_takes_back_only_missing_color`
  covers `lacks_only_color`.

## Known issue: HEVC RGB32 decodes sometimes hang on Windows arm64

On `windows-11-arm`, a few HEVC decodes through the RGB32 path (HEVC Video
Extensions followed by the video processor) never return.

- **Where it hangs:** a fresh reader reads its first frame, which brings the
  decoder's type change. The hang is in the first `ReadSample` after the
  following seek.
- **Measured rate** (CI run 49665529839, one decode at a time, in-process):
  - RGB32 at the coded size (64x48): 2 of 800 decodes hung.
  - RGB32 at the display size (`select_rgb32`): 1 of 800 hung.
  - NV12: 0 of 160 hung.
- **Not caused by this change:** `select_rgb32` does not raise the rate.
- **Speed:** an RGB32 decode takes about 0.25 s, against about 0.02 s for
  NV12.

`hevc_nv12_and_ten_bit_fallback_when_available` makes about 40 RGB32 decodes.
It passed in runs 49659460647 (9.1 s) and 49665529839 (16.2 s); in both, NV12
matched FFmpeg exactly (max=0) at every time. It timed out in run 49670078190.
The owner chose to keep it ignored on Windows aarch64 and track the hang in
issue #1105. `plugins/.config/nextest.toml` stops the NV12 decode tests after
3 minutes, so a hang fails the test with its output instead of running to the
job's timeout. In the plugin process, the host's 60 s request deadline ends
such a decode.
