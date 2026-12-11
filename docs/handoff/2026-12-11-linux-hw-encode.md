# Linux H.264 hardware encoding

The existing standard FFmpeg plugin exposes `ffmpeg/h264_nvenc` and
`ffmpeg/h264_vaapi` on Linux. Its build enables both without needing a GPU.
NVENC loads the host's NVIDIA libraries; VA-API links libva and probes for a
runtime render device. The macOS and Windows FFmpeg builds are unchanged.

The plugin converts input to NV12 and, for VA-API, uploads it into a hardware
frame pool. Both encoders produce H.264 config and length-prefixed packets
for the existing MP4 muxer. Automatic exporter selection tries NVENC,
VA-API and the optional `ffmpeg-x264/libx264`; a named encoder stays named.

On the Tesla T4 (driver 580.196.07), an explicit NVENC Celesta export of
`examples/path-motion/film.tsx` produced eight 1920×1080 H.264 frames
(`avc1`, verified with `ffprobe`). With `CUDA_VISIBLE_DEVICES=''`, automatic
selection used x264 and produced the same frame count and dimensions.
VA-API was built and reported unavailable on this machine; hardware encoding
through VA-API was not verified.

The MIT-licensed upstream grid benchmark port and reproduction instructions
are in `examples/versus/bench/celesta/fframes-grid/`. Each completed timed
output on this host was verified as 300 H.264 frames at 3840×2160 and 30 fps
(10 seconds), after a separate three-frame warm-up.

| Pipeline | Encoder | Timed export |
| --- | --- | ---: |
| Celesta Vulkan, Tesla T4 | NVENC | 4280.270 s |
| Celesta Vulkan, Tesla T4 | libx264 | 4149.711 s |
| fframes tiny-skia CPU | libx264 | 355.819 s |
| fframes Skia/Vulkan, Tesla T4 | libx264 | 53.043 s |
| Remotion + FFmpeg | libx264 | No result: upstream 600 s timeout (240 frames rendered, 165 encoded) |
| Remotion + MediaBunny | WebCodecs | No result: H.264 with `prefer-hardware` unavailable in Chrome under Xvfb |

The Celesta runs reused the debug benchmark binary, fframes was built in
release mode, and the jobs overlapped. These are observed export times, not
an isolated speed comparison. An earlier fframes Skia/Vulkan run took
71.543 s. The encoders did not produce the same actual bitrate: the completed
Celesta NVENC and x264 files averaged 33.15 and 10.32 Mbps, respectively,
against the configured 8 Mbps target.

Checks on Linux: exporter unit tests (279), plugin-host tests (291), standard
FFmpeg encoder tests (16), standard FFmpeg process tests (8), standard FFmpeg
export tests (19), and x264 export tests (9). Exporter,
plugin-host and both FFmpeg plugin packages passed Clippy. The exporter CLI
integration suite passed all 75 tests with the debug `celesta-codec-test`
fixture beside Cargo's test executable and with a private Xvfb display.
No macOS/Windows or visual checks were performed.
