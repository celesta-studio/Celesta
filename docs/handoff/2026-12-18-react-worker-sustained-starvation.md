# Scale React workers only under sustained starvation

The Windows RTX 4070 rerun of `833ffc5b8` found that a single roughly
500 ms cold-path wait around frame 60 of Delta 0.11.0 triggered the
adaptive pool. That wait also occurred with one worker; starting extra
workers did not fix it and made the export about 2.4 s slower than main.

Each sampled frame now votes only when it spends more than a quarter of its own
render interval waiting for React. Scaling requires at least three votes
in four frames and at least 100 ms of total wait. The first frame is still
excluded. Explicit worker counts are unchanged. With
`CELESTA_EXPORT_TIMING=1`, the exporter reports where it scales and how
many workers it used. A unit test verifies that one 500 ms wait among
three 1 ms waits cannot trigger scaling. The original half-interval
threshold missed sustained waits of about 46% on the Windows grid export;
the quarter-interval threshold accepts them. A regression test verifies
that four frames each waiting 45 ms of a 100 ms interval trigger scaling.

See [the threshold follow-up](2026-12-18-react-worker-wait-threshold.md)
for measurements using the quarter-interval threshold.

## Full release exports on Tesla T4 with the original half-interval threshold

Linux/Vulkan and NVENC. Delta used H.264 + AAC and a warm score cache
(two runs per configuration). Grid used 8 Mbps and a 30-frame GOP, with
no audio (one run per configuration).

| Composition | Build / workers | Wall | Render |
| --- | --- | ---: | ---: |
| Delta 0.11.0 (1800 frames) | main `9947f690` | 13.23–13.39 s | 5.55–5.56 s |
| Delta 0.11.0 (1800 frames) | branch, 1 | 13.24–13.69 s | 5.60–5.70 s |
| Delta 0.11.0 (1800 frames) | branch, default | 13.46–14.05 s | 5.72–5.95 s |
| fframes-grid (303 frames) | main `9947f690` | 181.46 s | 178.33 s |
| fframes-grid (303 frames) | branch, 1 | 174.11 s | 171.04 s |
| fframes-grid (303 frames) | branch, default | 58.97 s | 55.73 s |

Both default Delta runs reported `React workers used: 1`, without any
scaling decisions. Grid reported `React workers scaling from 1 to 4 after
frame offset 4` and finished about 68% faster than main. All MP4s were
byte-identical within each composition. The new build was not benchmarked
on Windows.

Local exporter checks: 293 unit tests and 33 runtime tests passed.
Targeted Clippy with `-D warnings` and workspace formatting passed.
