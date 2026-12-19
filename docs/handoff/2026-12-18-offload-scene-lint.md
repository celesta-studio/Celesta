# Offload scene lint on hardware React video exports

This follows [PR #1123](https://github.com/celesta-studio/Celesta/pull/1123),
where the scene lint walk was the largest remaining cost on the export's
consumer thread for fframes-grid. Move that walk to the existing React
frame workers. Preserve export bytes and the content, order and
deduplication of diagnostics, without slowing down Delta 0.11.0.

The Rust side of each React worker reads the decoded scene with the
existing hardware lint settings. It sends only the frame-local blank
flags and ordered text findings with the frame, not the walk's backdrop
index. The bounded frame window still limits outstanding work. The
consumer processes the findings in composition frame order, so text
movement across adjacent frames, duplicate layer IDs and worst-ratio
ties are settled in the same order as before. Appending companion
project fonts still happens on the consumer and cannot change the
layer walk, which does not read fonts.

Software React exports retain the consumer-side walk with their
existing settings. The JSON project, stills and quality-check paths
still call the same synchronous lint API. The React wire protocol and
the order in which frames reach the renderer and encoder are unchanged.

The Rust regression tests cover out-of-order findings, the blank
thumbnail, opacity changes and repeated layer IDs. The existing React
worker integration test also compares full contrast diagnostics from
one and two workers across a range that starts after frame zero.

## Tesla T4 exports

Compared release builds of main (`96e9b826`) and this change, serially with
three runs each in alternating order. Both used the same built React runtime,
Vulkan on the Tesla T4 (580.196.07), the 0.12.1 Linux FFmpeg plugin
(`ffmpeg/mp4`, `ffmpeg/h264_nvenc`), and default adaptive React workers.
Grid exported all 303 frames at 3840×2160 with the upstream DMSans font,
`bitrate=8000000`, `keyframeInterval=30`, and no audio. Delta exported the
1800-frame `film` composition with AAC, `--loudness streaming`, and a warm
score cache. Wall time is from process start; render time is from
`CELESTA_EXPORT_TIMING=1`.

| Composition | Main wall (s) | Worker lint wall (s) | Main render (s) | Worker lint render (s) |
| --- | ---: | ---: | ---: | ---: |
| fframes-grid | 57.18 | 55.75 | 53.90 | 52.40 |
| Delta 0.11.0 | 14.39 | 14.62 | 5.77 | 5.76 |

Values are means of three. Grid scaled from one to four workers at offset
4 in every run. Delta stayed at one; the render time was unchanged and
the +0.23 s difference in mean wall time was within its observed run-to-run
spread (14.03–14.80 s on main, 13.88–15.01 s with worker lint).

Each of the six pairs matched byte-for-byte (`cmp`) and had no diff in
the ordered JSON `quality`, `codedWarnings` and `warnings` arrays. Grid
reported 1,000 low-contrast issues and Delta reported one. The SHA-256 was
the same across all six exports of each composition:

- Grid: `d7aa90458bb0d1bbcfaf07f9afb64cc9e57560f479f52776951196a26cf1d0c5`
- Delta: `edc0e2492b27cdb85c74bd795b7546ce337f2caddefff9534c6ddca0b3c8ea98`

## Checks

- Tesla T4: `cargo test --locked -p celesta-exporter --features runtime-tests`
  with the built runtime and test codec, under Xvfb, with
  `CELESTA_REQUIRE_GPU=1`: 295 unit, 75 CLI integration and 33 runtime tests passed.
- `cargo check --locked -p celesta-exporter --all-targets --features runtime-tests`
  and `cargo clippy --locked -p celesta-exporter --all-targets --features runtime-tests -- -D warnings`
  completed successfully.
- `cargo fmt --all --check` and `git diff --check` completed successfully.
- `pnpm run build:runtime`: 19 of 19 tasks completed. `pnpm run lint` exited
  successfully with warnings in unchanged files.
