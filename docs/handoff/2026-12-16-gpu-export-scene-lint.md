# Reduce GPU export scene lint and React frame overhead (2026-12-16)

The `fframes-grid` benchmark draws 99,000 circles before 1,000 digits. The
previous lint checked every circle at every text anchor, taking 20.82 s across
30 frames. Bucketing fixed most of that cost and left React frame production
on the critical path. The packed wire path and lint bucketing are used for
hardware export, not software export.

Scene lint builds canvas buckets lazily as text is encountered, and only
on hardware frames with at least 64 text layers. A short-circuiting count
walks group children without evaluating transforms or counting masks;
frames below the threshold go straight to the linear scan. The cutoff is
just above the roughly 50-text crossover measured in PR review for small
shapes, so shape-heavy frames with just a caption don't build the grid.
The grid uses each backdrop's existing inverse transform to conservatively
reject tiles, then merges tile and wide/unbounded candidates in draw order.
Coverage and clipping still use the exact predicates, and anchors outside the
grid use the linear scan. The lint's coverage model is unchanged: rounded
rects use the same local box as before, translucent fills composite in draw
order, and a covering unknown backdrop suppresses the measurement. Unit tests
compare ordered coverage against a linear scan and check full event parity.

The Node CPU profile put time in React element creation, `Circle` and `Rect`,
reconciliation, and garbage collection. The simple shape paths now pass their
fresh props to the JSX runtime instead of asking `createElement` to copy them
again. The host reconciler checks for changed values before enumerating a
second set of prop keys. `settleTree` still collects fonts and rerenders when
the fonts or refs change.

For packed video frames the scene walk emits rows for simple solid centered
rects without building full layers. The packer walks the retained layers,
joins adjacent rows (including eligible fallback layers), and emits the same
run offsets and retained-tree paths. Short runs still serialize as layers.
Mask layers and static definitions keep their existing representation. The
Rust bridge deserializes the same rows straight into layers and adopts the
run's vector when it fills an otherwise empty group.

## Tesla T4 benchmark

All release runs used hardware Vulkan and `ffmpeg/h264_nvenc`. Each ran a
three-frame warm-up (0.000–0.100 s) and then exported frames 3–32
(0.100–1.100 s) at 3840×2160 / 30 fps.

| Release build | Wall | `CELESTA_EXPORT_TIMING=1` render |
| --- | ---: | ---: |
| `main` (`35d6ed68`) | 26.82 s | 23.91 s |
| Scene lint only | 23.92 s | 20.87 s |
| Scene lint + React + bridge | 19.12 s | 16.14 s |

The final wall time was 28.7% lower than `main` and 20.1% lower than the
lint-only run. The MP4, all 30 decoded frame hashes (manifest SHA-256
`93c9825a5e2c1c0850a95d159ed5733e0f87a6dc22f23d233c1b46c5112042c2`), and
all 1,000 ordered `low_contrast_text` warnings matched `main` exactly.

After adding the threshold, the full grid took 16.95 s wall / 14.56 s render
in a repeat run with the same frame hashes and ordered warnings. A matching
99,000-circle scene with only two digits took 16.75 s wall / 14.25 s render
before and 16.73 s wall / 14.30 s render after, with identical frame hashes
and two identical warnings. In a separate release-mode lint-only benchmark
with 99,000 10 px circles and two texts (100 samples per mode), hardware lint
fell from 58.09 ms to 10.53 ms per frame (median); the ungated linear reference
was 9.05 ms in the latter run. The threshold avoids the grid-build cost, not
the text-count pass, and the full exports are single-run measurements.

Separate instrumented runs measured the following elapsed times summed over
30 frames. Threads overlap; the rows are not additive. Final `renderAt`
includes packing, which was counted separately in the two earlier runs.

| Stage | `main` | Lint only | Final |
| --- | ---: | ---: | ---: |
| Scene lint | 20.82 s | 3.23 s | 3.27 s |
| Node settle | 16.34 s | 15.42 s | 12.62 s |
| Node scene walk and statics | 5.94 s | 4.93 s | 2.65 s |
| Node packing pass | 1.07 s | 0.70 s | 0.01 s |
| Node `renderAt` | 22.29 s | 20.36 s | 15.27 s |
| Node stringify + pipe writes | 1.66 s | 0.62 s | 0.65 s |
| Rust decode | 1.64 s | 1.24 s | 1.39 s |

The final run still sent 99,000 packed rows per frame and the same number of
wire bytes. With the final Node runtime held fixed, a separate instrumented
run with the old Rust decoder took 1.59 s in decode vs. 1.39 s with the new
one. These are single-run measurements, not an estimate of variance.

## Validation

- `pnpm run build:runtime`: 19/19 tasks. Vitest: React 458, Shapes 69,
  CLI 226; no failures. `pnpm run lint` exited 0 with existing warnings.
- `cargo test -p celesta-react-bridge -p celesta-exporter --lib` (under
  `xvfb-run` with the lossless test codec built): 287 exporter and 137 bridge
  tests passed. With `runtime-tests` enabled, the two crates also passed
  75 exporter integration, 30 exporter runtime, and 50 bridge runtime tests.
  Workspace Clippy, Rust formatting, and `git diff --check` passed.
- The lint-only workspace test run found two unrelated failures in the
  unchanged GPU renderer, both reproducible in isolation: an extra missing
  glyph (`🎉`) and a blurred pixel of `[254, 0, 0, 254]` instead of
  `[255, 0, 0, 255]`. The full workspace test suite was not rerun for the
  React and bridge changes.
