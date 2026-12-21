# Reuse unfitted raster textures across display sizes

Unfitted rasters return the same source pixels at different requested sizes.
Use one GPU texture per asset revision and animation frame in that case,
including its existing texture dimensions and mipmap mode. Continue to use
the requested size for draw geometry. Keep the display dimensions in the key
for fitted rasters and SVGs, where they can change the produced pixels even
when the texture dimensions match.

The GPU renderer regression test checks shared textures with independent
display sizes, distinct fitted raster and SVG textures at the same pixel
dimensions, reuse within one animation frame but not across frames, and
invalidation on file overwrite.

## Full GPU export comparison

Tesla T4, Vulkan, packaged FFmpeg 0.12.1 plugin with `ffmpeg/h264_nvenc`,
release builds, and `CELESTA_EXPORT_TIMING=1`. Baseline: `3e0b2645`. One
serial export per build/workload; wall time is from `/usr/bin/time -p`.
Bug etymology used cached real VOICEVOX narration and the supplied music;
both it and Delta used `--loudness streaming`.

| Composition | Frames | Wall: main → branch | Render: main → branch | Parity |
| --- | ---: | ---: | ---: | --- |
| Bug etymology | 3,873 | 71.16 → 30.36 s | 54.00 → 13.42 s | Byte-identical MP4 |
| Delta `film-0.11.0.tsx` | 1,800 | 18.89 → 13.59 s | 5.82 → 5.52 s | Byte-identical MP4 |
| Fframes `grid.tsx` (full composition, 8 Mbps, 30-frame GOP) | 303 | 41.15 → 41.05 s | 38.42 → 38.37 s | Byte-identical MP4 |

Bug etymology's zero-based logbook frame 1040 was extracted from both files;
the two PNGs were also byte-identical. Delta and Fframes did not regress in
these runs; the measurements are not repeated enough to establish small
speedups.

`cargo fmt --all --check` and
`cargo clippy --locked -p celesta-gpu-renderer --all-targets -- -D warnings`
passed. With Vulkan required, `cargo test --locked -p celesta-gpu-renderer`
passed the new cache test and 592 other tests (3 ignored). Two existing tests
failed: the font fallback test reported an extra missing 🎉 glyph and the 3D
blur test returned RGBA [254, 0, 0, 254] instead of [255, 0, 0, 255].
Both failures reproduced with the renderer source restored to main.
