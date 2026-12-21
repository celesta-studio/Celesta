# NV12 encoder handoff

Target #3 from the bug-etymology T4 profile: remove a host copy from GPU
export without changing the encoded video. Texture reuse, the audio tail,
and CPU export are separate.

The Linux FFmpeg plugin's NVENC encoder now wraps its owned packed NV12
input in a read-only, reference-counted FFmpeg buffer. The Y and interleaved
UV planes use the packed strides reported by FFmpeg. NVENC copies only the
active bytes of each row when uploading to its input surface. The Rust
allocation lives until FFmpeg releases its last reference, independently of
when Celesta reclaims the shared-memory slot. Other encoders and NVENC inputs
continue to use the existing frame pool and conversion paths.

The GPU readback, host-to-ring copy, and ring-to-plugin copy are unchanged.
For a 1080×1920 NV12 export this removes the copy of 3,110,400 bytes per
frame from the plugin-owned input to a second buffer (12.05 GB of frame
payload over 3,873 frames).

## Diagnostic

Temporary timers around the unmodified host's ring placement, request send,
window drain (`make_room`), and mux flush accounted for **2.633 s**, **1.379 s**,
**1.709 s**, and **0.002 s**, respectively, over all 3,873 bug-etymology frames.
Every frame used a ring slot. These are main-path scope totals, not the cost
of the separate plugin copy. This diagnostic used the packaged 0.12.1
plugin during build activity; the timers were not shipped.

## GPU exports

Tesla T4 (driver 580.196.07), headless NVIDIA Vulkan. A common release
exporter/runtime ran the main (`3e0b2645`) and branch plugin binaries, both
built in release mode against the same FFmpeg 8.1.4 libraries. The serial
runs forced `ffmpeg/h264_nvenc` and set `CELESTA_EXPORT_TIMING=1`.
Bug etymology (`1f8542d`) used the supplied music, cached VOICEVOX CPU
engine narration, and `--loudness streaming`. The grid used a three-frame
warm-up for each binary, then frames 3–302 at 8 Mbps and a 30-frame GOP.

| Workload | Main wall | Branch wall | Main render | Branch render |
| --- | ---: | ---: | ---: | ---: |
| Bug etymology, 3,873 frames (run 1) | 74.46 s | 74.22 s | 58.04 s | 57.82 s |
| Bug etymology, 3,873 frames (run 2) | 76.80 s | 76.16 s | 59.74 s | 58.69 s |
| Delta 0.11.0, 1,800 frames | 19.21 s | 14.05 s | 6.20 s | 5.72 s |
| fframes-grid, 300 frames | 44.04 s | 42.37 s | 41.25 s | 39.71 s |

Bug etymology ran in main/branch/branch/main order. Mean wall time fell by
0.44 s and mean render time by 0.64 s. This is a small observed difference
across two runs per binary, not an isolated measure of the eliminated copy.
Delta and grid are single comparison runs, not speedup estimates.

For each scene, the full MP4 files were byte-identical across corresponding
runs. `ffmpeg -c copy -f streamhash -hash sha256` also matched the H.264
and AAC streams (grid had no audio). NVENC was deterministic for the
repeated bug-etymology runs, so no libx264 comparison was needed.

## Rust checks

With the standard FFmpeg 8.1.4 pkg-config prefix, run from `plugins/`:

```sh
cargo test --locked --release -p celesta-codec-ffmpeg -- --test-threads=2
cargo clippy --locked --release -p celesta-codec-ffmpeg --all-targets -- -D warnings
cargo fmt --check -p celesta-codec-ffmpeg
```

The ownership test checks both original plane pointers and packed strides
after the original frame is dropped, while a second FFmpeg reference is
still alive.
