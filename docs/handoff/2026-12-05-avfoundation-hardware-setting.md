# The `hardware` setting of `avfoundation/h264` and `avfoundation/hevc` (2026-12-05)

Issue #302 (hardware encoders), its macOS part. The issue's progress note of
2026-12-05 left macOS without a way to choose between the media engine and
software encoding; Media Foundation's encoders already have `hardware`
(`docs/handoff/2026-11-10-media-windows.md`). Linux (VAAPI, NVENC) is not
part of this change.

## Specification

- `avfoundation/h264` and `avfoundation/hevc` take `hardware`, a boolean,
  advanced, labelled "Hardware encoder", default `true`, last in their
  schemas (after `bFrames` for H.264, after `bitDepth` for HEVC), as
  Media Foundation's. `avfoundation/prores` does not take it, and its
  session is opened as before (no encoder specification).
- `hardware=true` passes `{EnableHardwareAcceleratedVideoEncoder: true}`
  as the session's encoder specification: the media engine when the Mac has
  one for the codec, VideoToolbox's software encoder otherwise (a virtual
  Mac, or a busy engine). This is VideoToolbox's default since macOS 10.15,
  so `hardware=true` exports are unchanged.
- `hardware=false` passes `{EnableHardwareAcceleratedVideoEncoder: false}`:
  never the media engine. When `VTCopyVideoEncoderList` lists no software
  encoder of the codec type (`kVTVideoEncoderList_IsHardwareAccelerated`
  absent or false), opening fails with `component_unavailable` and
  `VideoToolbox has no software HEVC encoder on this Mac; turn Hardware on`
  (or H.264). `describe` is unchanged: a component is available when any
  encoder of its codec type is listed.
- VideoToolbox's software H.264 encoder (`com.apple.videotoolbox.videoencoder.h264`)
  has no `kVTCompressionPropertyKey_Quality`: setting it answers
  `kVTPropertyNotSupportedErr` (-12900). That refusal is now
  `InvalidSettings { key: "rateControl" }` (`invalid_option`):
  `VideoToolbox's software H.264 encoder has no constant quality mode;
  choose Average bitrate, or turn Hardware on`, or, with `hardware=true` (a
  Mac with no media engine), `VideoToolbox's H.264 encoder on this Mac has
  no constant quality mode; choose Average bitrate`. Before this change
  such a Mac failed with `VTSessionSetProperty(Quality) failed: -12900`.
  The software HEVC encoder (`…videoencoder.hevc.vcp`) takes `Quality`,
  `AverageBitRate`, and Main 10.
- No fallback from software to hardware or the other way round is added,
  and no warning: `hardware=true` falling back is VideoToolbox's own
  choice, as Media Foundation's candidate order is.

## Implementation

- `components.rs`: `hardware_setting()`, `hardware(settings)`,
  `ListedEncoder { codec_type, hardware }`, `encoder_for` (the open-time
  check above), and `no_constant_quality`; all build and are tested on every
  system.
- `apple.rs`: `video_encoders()` reads `kVTVideoEncoderList_IsHardwareAccelerated`
  too (a CFBoolean, read as a CFNumber as well); `video_encoder_types()`
  keeps its callers (`describe`).
- `video.rs`: `encoder_specification(hardware)` is given to
  `VTCompressionSessionCreate` for H.264 and HEVC; `configure` takes the
  codec and `hardware` to name a refused `Quality`.

## Encoders on the Mac measured (Apple M4, macOS 26)

`VTCopyVideoEncoderList`: `avc1` `…ave.avc` (hardware) and `…h264`
(software); `hvc1` `…ave.hevc` (hardware) and `…hevc.vcp` (software);
ProRes 4444 and 422 HQ both ways. Supported properties
(`VTSessionCopySupportedPropertyDictionary`): software H.264 has
`AverageBitRate` and `DataRateLimits` but no `Quality` or
`ConstantBitRate`; software HEVC has `Quality` and `AverageBitRate`.

## Checks

- In `plugins/`, after `cargo build --workspace --locked` (the export
  tests start the built `celesta-codec-ffmpeg-x264`): `cargo test -p
  celesta-codec-avfoundation --locked` (all 96 passed), `cargo clippy -p
  celesta-codec-avfoundation --all-targets --locked -- -D warnings`, and
  `cargo fmt -p celesta-codec-avfoundation --check`: passed.
- `cargo test -p celesta-codec-avfoundation --lib --test encoders` in
  `plugins/`: passed. New: `components::tests::hardware_is_on_unless_turned_off`,
  `hardware_off_needs_a_software_encoder`,
  `no_constant_quality_points_at_rate_control`, `settings_follow_the_decisions`
  (the keys and defaults); `apple::tests::every_mac_lists_a_software_h264_encoder`;
  `video::tests::hardware_picks_the_encoder`, which asks the open session
  `UsingHardwareAcceleratedVideoEncoder`: false with `hardware=false`, and
  with `hardware=true` true exactly when the Mac lists a hardware encoder;
  `tests/encoders.rs`' `software_encoders_keep_bt709_codes` (H.264 at a
  bitrate, HEVC 8- and 10-bit, decoded by libavcodec: BT.709 tags, a flat
  red within 3 8-bit codes, where the media engine keeps 2) and
  `software_h264_refuses_constant_quality_as_a_setting`.

## Measurements

Release builds of `celesta-exporter` and of `plugins/ffmpeg`,
`plugins/ffmpeg-x264`, and `plugins/avfoundation` (`node
scripts/plugins/build.mts … --out <scratch>/dist`, `CELESTA_PLUGIN_PATH`
holding only that folder), every export through `--muxer ffmpeg/mp4`. 300
frames (`--from 0 --to 10`) of `examples/supernova/film.tsx` (1920x1080,
30 fps, no sound), and for 4K a scratch copy (its `<Composition>`
3840x2160, `<Film />` in a `<Group scale={2}>`; not committed). Bitrate
exports used 8000000 at 1080p and 30000000 at 4K. Wall time including
start-up, three interleaved rounds, median; PSNR of frame 90 against the
exporter's `--frame 90` PNG, decoded as BT.709 limited (`ffmpeg` 8:
`select='eq(n\,90)',scale=in_color_matrix=bt709:in_range=tv,format=rgb24`
and `psnr`'s `average`). Apple M4, macOS 26.

| Export | 1080p time (s) | 1080p size (bytes) | 1080p PSNR (dB) | 4K time (s) | 4K size (bytes) | 4K PSNR (dB) |
| --- | --- | --- | --- | --- | --- | --- |
| `ffmpeg-x264/libx264` (defaults) | 14.0 (14.4, 13.5) | 39,058,231 | 33.39 | 89.4 (128.8, 49.9) | 110,937,538 | 35.54 |
| `avfoundation/h264` (defaults) | 12.5 (13.6, 11.3, 12.5) | 41,548,814 | 33.20 | 34.5 (30.3, 43.0, 34.5) | 118,368,961 | 35.38 |
| `avfoundation/h264` bitrate | 9.6 (10.1, 9.4, 9.6) | 10,164,123 | 31.45 | 27.7 (18.6, 27.7, 32.3) | 37,925,004 | 33.68 |
| `avfoundation/h264` bitrate, `hardware=false` | 9.8 (9.0, 9.8, 11.0) | 10,387,464 | 30.75 | 46.0 (26.6, 85.4, 46.0) | 39,522,175 | 32.74 |
| `avfoundation/hevc` (defaults) | 10.6 (10.6, 9.9, 11.5) | 33,099,380 | 33.19 | 31.5 (30.6, 46.0, 31.5) | 97,361,087 | 35.42 |
| `avfoundation/hevc` `hardware=false` | 108.1 (108.1, 112.7, 99.1) | 29,425,814 | 33.09 | 356.5 (355.5, 414.8, 356.5) | 86,094,877 | 35.18 |

The first round's x264 exports failed and were not looked into (their
error output was overwritten by the later rounds, which succeeded), so x264
has two runs. The times are noisy, the 4K ones most (x264 49.9–128.8 s):
other work on the Mac was not stopped. What holds across rounds: software
HEVC took about ten times the media engine's time, and longer than x264,
for files about 11% smaller at 0.1–0.2 dB lower PSNR; software H.264 at
the media engine's bitrate took about as long at 1080p and longer at 4K
(1.4–3.1 times per round), 2–4% larger at 0.7–0.9 dB lower PSNR. The guide
gives these rounded. The 1080p wall times are close partly because start-up
(bundling the React entry, starting the plugins) is a large part of them.

## Not done

- Linux hardware encoders (VAAPI, NVENC): out of scope here.
- `avfoundation/prores` has no `hardware` setting; VideoToolbox still
  chooses (the M4 lists both hardware and software ProRes encoders).
- No warning when `hardware=true` falls back to software: the protocol
  has no encoder warning, and VideoToolbox does not say why it chose.
