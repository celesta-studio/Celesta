# Linux H.264 hardware encoding

The existing standard FFmpeg plugin exposes `ffmpeg/h264_nvenc` and
`ffmpeg/h264_vaapi` on Linux. Its build enables both without needing a GPU.
NVENC loads the host's NVIDIA libraries; VA-API links libva and probes for a
runtime render device. The macOS and Windows FFmpeg builds are unchanged.

The plugin converts input to NV12 and, for VA-API, uploads it into a hardware
frame pool. Both encoders produce H.264 config and length-prefixed packets
for the existing MP4 muxer. Automatic exporter selection prefers NVENC,
then the optional `ffmpeg-x264/libx264`, and considers VA-API only if neither
is available. A named encoder stays named.

On the Tesla T4 (driver 580.196.07), an explicit NVENC Celesta export of
`examples/path-motion/film.tsx` produced eight 1920×1080 H.264 frames
(`avc1`, verified with `ffprobe`). With `CUDA_VISIBLE_DEVICES=''`, automatic
selection used x264 and produced the same frame count and dimensions.
VA-API was built and reported unavailable on this machine; hardware encoding
through VA-API was not verified.

The Ubuntu 22.04 release builder's libva 2.14 and libdrm are bundled in the
Linux CLI tarball and registry ZIP. This libva cannot initialize a driver that
exposes only a newer driver ABI, and a newer system driver may also need a
newer libdrm. A driver with a compatible ABI outside the Debian/Ubuntu
search path can be located with `LIBVA_DRIVERS_PATH` (e.g. `/usr/lib64/dri`
on Fedora or `/usr/lib/dri` on Arch). This does not change the ABI, and
`LD_LIBRARY_PATH` does not replace the bundled libva because the plugin uses
DT_RPATH. Building a newer libva from source would also require changes to
package provenance and license collection, which currently require
distribution-owned binaries, and to the runtime library handling.

The MIT-licensed upstream grid benchmark port and reproduction instructions
are in `examples/versus/bench/celesta/fframes-grid/`. The three timed rows
below used optimized release builds on the same eight-vCPU Linux host,
serially (fframes, NVENC, x264), with no competing benchmark jobs. Each MP4
was verified as 300 H.264 frames at 3840×2160 and 30 fps (10 seconds), with
no audio, after a separate three-frame warm-up.

| Pipeline | Encoder | Timed export |
| --- | --- | ---: |
| Celesta Vulkan, Tesla T4 | NVENC | 218.083 s |
| Celesta Vulkan, Tesla T4 | libx264 | 226.826 s |
| fframes Skia/Vulkan, Tesla T4 | libx264 | 47.774 s |
| Remotion + FFmpeg | libx264 | No result: upstream 600 s timeout (240 frames rendered, 165 encoded) |
| Remotion + MediaBunny | WebCodecs | No result: H.264 with `prefer-hardware` unavailable in Chrome under Xvfb |

The earlier debug/overlapping results are superseded. The Remotion failures
are from a separate earlier attempt, not timed comparison rows. The Celesta
NVENC and x264 files averaged 33.15 and 10.32 Mbps, respectively, against the
same configured 8 Mbps target.

Celesta was 4.6–4.7× slower than fframes on this host, with NVENC only 3.9%
faster than x264 by export throughput. `CELESTA_EXPORT_TIMING=1` measured
216.76 s (NVENC) and 223.89 s (x264) from evaluator setup through the last
frame handed to the encoder; this is not a GPU-only timer.

Separate 30-frame release profiles of the same scene used temporary timers.
These are accumulated elapsed seconds on overlapping threads, not additive
shares of wall time:

| Profile interval (30 frames) | NVENC | x264 |
| --- | ---: | ---: |
| CPU-side scene lint, including text contrast | 19.51 s | 19.84 s |
| Wait for React frame response (Node evaluation and transfer included) | 16.53 s | 18.59 s |
| Decode response into a scene | 4.19 s | 3.62 s |
| Export thread waiting for a decoded scene | 2.18 s | 2.06 s |
| CPU renderer submit (includes any readback wait) | 1.02 s | 1.04 s |
| GPU completion and buffer mapping wait (readback worker) | 3.13 s | 3.18 s |
| Readback worker unpack/copy | 0.09 s | 0.09 s |
| Host encoder submission calls (not codec worker execution) | 0.10 s | 0.10 s |

Scene lint walks the layers and checks preceding backdrops at each digit's
anchor. It was the largest measured cost on the export thread, while the React
producer was also busy: V8 samples showed garbage collection, element creation,
layer building and frame serialization. Disabling only text contrast in a
local NVENC diagnostic produced a byte-identical MP4 but changed 30-frame
export time only from 24.52 s to 24.29 s; removing that work exposed the React
frame supply cost rather than yielding a proportional wall-clock speedup.
GPU completion/mapping and encoder submission did not dominate. These timers
do not split GPU execution from map latency, nor time the codec worker in
isolation. No performance changes or profiling instrumentation were kept.

Checks on Linux: exporter unit tests (279), plugin-host tests (291), standard
FFmpeg encoder tests (16), standard FFmpeg process tests (8), standard FFmpeg
export tests (19), and x264 export tests (9). Exporter,
plugin-host and both FFmpeg plugin packages passed Clippy. The exporter CLI
integration suite passed all 75 tests with the debug `celesta-codec-test`
fixture beside Cargo's test executable and with a private Xvfb display.
No macOS/Windows or visual checks were performed.
