# React GPU export audio mix

Shorten post-render audio processing without changing the mix, loudness, or
encoded streams. The final graph still decides which clips and errors count.

- GPU React video prefetches local, unmuted frame-reported sources through a
  separate decoder backend when the output encodes audio. The export's kill
  switch owns a child group so abandoning prefetch leaves other codecs alone.
  Remote and companion-only sources, and in-process decoder registries, stay
  on the synchronous path.
- The cached mixer reuses matching stereo buffers or deferred decode errors
  by resolved path. Its static-rate/static-volume path avoids reducing a
  rational time every sample; animated and unsupported cases keep the
  original arithmetic.
- The shared loudness meter overlaps integrated loudness with true peak.
  Limiter setup skips the initial peak scan when integrated loudness exists.
  Chunked peak interpolation pads the source and keeps the original tap
  order for each frame.

## Checks

- Media: 157 tests passed. Exporter: 298 unit, 75 integration, and 33
  runtime tests passed. Plugin host: 299 tests passed. Integration used
  headless Vulkan (lavapipe) with a private `XDG_RUNTIME_DIR`.
- Targeted Clippy with all targets, `runtime-tests`, and `-D warnings`,
  workspace rustfmt, and the release exporter build completed.
- Bug Etymology, Tesla T4/Vulkan, `film.tsx`, `--loudness streaming`,
  `--video-encoder ffmpeg/h264_nvenc`: from the first measured baseline to
  the final build, render went from 56.27 s to 54.15 s, post-render mix from
  10.50 s to 3.98 s, and wall time from 77.08 s to 66.25 s. Render varied
  across runs; an earlier pair was 63.69/71.14 s render and 16.05/3.94 s mix.
- Both the first baseline and final output measured −14.02 LUFS, −1 dBTP,
  and +4.52 dB gain. `ffprobe` matched (129.100000 s, 3,873 H.264 frames,
  6,053 AAC frames), as did the SHA-256 stream hashes:
  - Video: `e13208a34e212baec37d267bfc55dfd2e0e16c48dc4ef50f76bd0fbb2e4566d4`
  - Audio: `20d19546e84e904e17c861a2d200e411f86d3b403e47bf96504db3a2ab4882e7`
