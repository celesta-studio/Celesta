# Detect sustained React waits below half a frame interval

In the owner's Windows RTX 4070 re-benchmark of `5c1957848`, fframes-grid
spent about 46% of each frame interval waiting on React. The previous
50% per-frame cutoff missed that sustained wait and never scaled.

The cutoff is now strictly more than 25% of each frame's interval. Three
of four frames must still clear it, and their sample must still contain
at least 100 ms of total wait. Explicit worker counts are unchanged. The
new regression test verifies that four 45 ms waits in 100 ms intervals
trigger scaling; the single-cold-frame test still rejects one 500 ms
outlier.

## Full release exports on Tesla T4

Linux/Vulkan and NVENC, with the same settings as the previous
[benchmark](2026-12-18-react-worker-sustained-starvation.md).

| Composition | Default run | Wall | Render | Timing decision |
| --- | ---: | ---: | ---: | --- |
| Delta 0.11.0 (1800 frames) | 1 | 13.47 s | 5.91 s | 1 worker, no scaling |
| Delta 0.11.0 (1800 frames) | 2 | 13.45 s | 5.80 s | 1 worker, no scaling |
| fframes-grid (303 frames) | 1 | 61.15 s | 58.10 s | 1 → 4 at offset 4 |
| fframes-grid (303 frames) | 2 | 60.47 s | 56.58 s | 1 → 4 at offset 4 |
| fframes-grid (303 frames) | 3 | 57.65 s | 54.64 s | 1 → 4 at offset 4 |

Local exporter tests overlapped part of the first two grid runs. All
five MP4s matched the corresponding main (`9947f690`) exports byte for
byte. The updated build was not benchmarked on Windows.

Local checks: 294 exporter unit tests and 33 runtime tests passed.
Targeted Clippy with `-D warnings` and workspace formatting passed.
