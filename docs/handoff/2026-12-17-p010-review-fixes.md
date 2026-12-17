# P010 review fixes (PR #1110)

- Keep decoded frame color tags authoritative, filling missing primaries,
  transfer, and matrix from the probed stream. For legacy HDR conversion,
  apply the stream matrix only to untagged frames before FFmpeg's RGB
  conversion. HDR sources whose probed pixel format is not eligible for
  P010 go directly to legacy conversion.
- For Final-quality rendering at half size or smaller, convert decoded
  YUV to RGBA on the GPU and build lower levels using the same integer box
  spans and rounding as the CPU mip builder for opaque video. The existing
  CPU resize remains for sources exceeding the device's texture limit.
- Cover container-only PQ in 10-bit and 8-bit HEVC fixtures, half-size
  P010 and NV12 against CPU-mip references, and P010 offer filtering for
  a protocol-2 process that does not advertise P010 support.

Validate on Linux using `cargo test -p celesta-media --locked`,
`cargo test -p celesta-gpu-renderer --locked -- video_yuv`, and
`cargo test --manifest-path plugins/ffmpeg/Cargo.toml --locked --test yuv_decode`
with FFmpeg 8.1 development libraries on `PKG_CONFIG_PATH`. The ignored
`benchmark_p010_decode_render` test renders at half the source size in
Final quality; feed a 3840×2160 PQ clip and toggle `CELESTA_DECODE_YUV`
between 1 (P010) and 0 (RGBA8).
