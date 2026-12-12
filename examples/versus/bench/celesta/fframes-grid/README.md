# fframes vs-remotion grid in Celesta

This ports the [fframes vs-remotion scene](https://github.com/dmtrKovalenko/fframes/tree/de31c7c93977161632dc8ce595e6535da1c909ee/render-bench/vs-remotion)
under its MIT license (see [LICENSE](LICENSE)). It is separate from the NEBULA
benchmark. Copy that revision's `media/DMSans-Regular.ttf` next to `grid.tsx`;
the font is not redistributed here.

From the repository root on Linux, build the React runtime and both native
FFmpeg plugin variants. Use the separate FFmpeg prefixes from the
[build guide](../../../../../packages/website/content/en/docs/06-(more)/03-build-from-source.md).
With `ffprobe` on PATH and a working NVIDIA Vulkan/NVENC driver:

```sh
npm exec --yes --package="$(node -p 'require("./package.json").packageManager')" -- pnpm run build:runtime
node scripts/plugins/build.mts plugins/ffmpeg plugins/ffmpeg-x264
export CELESTA_PLUGIN_PATH="$PWD/plugins/dist"
cargo run --release --locked -p celesta-exporter --example fframes-grid-bench -- nvenc "$HOME/celesta-grid-results"
cargo run --release --locked -p celesta-exporter --example fframes-grid-bench -- x264 "$HOME/celesta-grid-results"
```

The two modes use the same GPU renderer and composition: 99,000 circles and
1,000 changing digits across 20 panels. Each does a separate three-frame
warm-up, then exports frames 3–302 as 4K H.264 MP4 at 30 fps, with no audio,
an 8 Mbps target and a 30-frame GOP. The measured interval starts when the
React runtime reports composition metadata (after startup and bundling) and
ends when the finished MP4 is published. It includes graphics and encoder
setup, rendering, conversion, encoding, muxing and writes. Output validation
with `ffprobe` is outside the interval. Browser and renderer implementations
have different caches and rasterization behavior; matching the scene and
bitrate is not a claim of identical decoded images or quality.

Run the upstream benchmark on the same host for a comparison. Keep the runs
serial, use release builds, and report each renderer, encoder, and GPU/CPU.

## Serial Linux release results

Tesla T4 (driver 580.196.07), eight Intel Xeon Platinum 8259CL vCPUs.
The runs did not overlap. All three outputs were verified as 300 H.264 frames
at 3840×2160 and 30 fps (10 seconds), with no audio.

| Pipeline | Encoder | Timed export |
| --- | --- | ---: |
| fframes Skia/Vulkan | libx264 | 47.774 s |
| Celesta Vulkan | NVENC | 218.083 s |
| Celesta Vulkan | libx264 | 226.826 s |

Celesta was 4.6–4.7× slower on this workload. A separate 30-frame release
profile found that CPU-side scene lint and React frame production/decoding
were the dominant costs and overlapped. GPU completion and buffer mapping
took about 3.2 s on the readback worker; copying the mapped pixels and
submitting frames to the encoder each took about 0.1 s. These are overlapping
stage totals, not an additive breakdown or isolated codec timings. See the
[handoff note](../../../../../docs/handoff/2026-12-11-linux-hw-encode.md)
for the stage table and diagnostic run. No performance changes were made.
