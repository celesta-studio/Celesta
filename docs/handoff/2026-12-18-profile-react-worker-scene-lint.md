# Profile and tune GPU React frame workers

The scene-lint offload preserved diagnostics and MP4 bytes but saved only
1.43 s of wall time on fframes-grid. Compare stages on main (`96e9b826`)
and the initial offload (`17a50e7e`) and check whether more React workers
help without regressing Delta 0.11.0.

## Stage measurements

Separate instrumented release builds, one serial run each on the same
eight-vCPU Xeon / Tesla T4 with Vulkan, NVENC, and the same React runtime.
Both exported all 303 frames at 3840×2160 and scaled to four workers
after frame offset 4. Worker times are elapsed time per completed frame
(sum over workers divided by 303); the times overlap with the consumer
and readback threads. The bridge receive timer measures time waiting for
and receiving the Node response, not Node CPU time in isolation.

| Stage | Main | Initial offload |
| --- | ---: | ---: |
| Wall / render | 57.44 / 53.76 s | 55.75 / 52.16 s |
| Consumer wait for the next ordered frame | 4.20 s | 34.77 s |
| Consumer lint (walk and aggregation / aggregation only) | 33.42 s | 0.24 s |
| Renderer submit and drain incl. readback wait | 11.51 s | 12.51 s |
| Of which: consumer waiting for readback | 0.040 s | 0.037 s |
| Readback thread (GPU completion, mapping and copy) | 15.21 s | 13.40 s |
| Consumer encoder feed (incl. associated mux flushing) | 0.69 s | 0.82 s |
| Worker bridge receive | 590.46 ms/frame | 472.44 ms/frame |
| Worker decode | 52.46 ms/frame | 51.52 ms/frame |
| Worker lint | — | 117.68 ms/frame |

The consumer's 33.18 s lint saving mostly turned into another 30.57 s of
waiting for frames. That does not imply 30.57 s of serialized lint on the
workers: bypassing only their walk in a diagnostic build cut render from
52.16 to 50.36 s and wait from 34.77 to 33.59 s. It also removed the
diagnostics and was not kept. More frame-production capacity made a
larger difference: explicit six workers rendered in 42.65 s, versus
42.92 s with eight. Main with explicit six still rendered in 51.12 s.

[PR #1123's owner measurements](https://github.com/celesta-studio/Celesta/pull/1123#issuecomment-7838764831)
used Windows, an i7-13700F, RTX 4070, and Media Foundation H.264. They
report 43.15 s render with four fixed workers at `5c1957848`, versus
42.84 s in the [later benchmark](https://github.com/celesta-studio/Celesta/pull/1123#issuecomment-7840284741)
at `f66bff91b`. The latter's grid source and lint algorithm match our
main, but it's not the same host or encoder. The public benchmark
comments do not show the exact 25.8 s lint sample or its timer scope;
the one-worker run quotes about 64 ms per frame instead. Stage time on
the consumer is not the expected wall-clock saving when the producer
cannot supply frames any faster.

## Adaptive cap

Leave the starvation trigger alone and allow up to the available logical
CPU count minus two, clamped to 1–6. On this host that raises the cap from
four to six; explicit counts and software exports are unchanged. The
bounded window and all ordering and diagnostics logic are unchanged.
The exporter unit test checks the new CPU budget, and the CLI help,
English/Japanese guides and agent skill document the cap.

| Default export | Main mean wall / render | Initial offload mean wall / render | Tuned mean wall / render |
| --- | ---: | ---: | ---: |
| fframes-grid | 57.18 / 53.90 s | 55.75 / 52.40 s | 48.26 / 44.97 s |
| Delta 0.11.0 | 14.39 / 5.77 s | 14.62 / 5.76 s | 14.17 / 5.63 s |

The prior means are from three runs each. The tuned means are from two
serial release runs each: grid scaled to six at offset 4 in both runs
(48.78 and 47.73 s wall); Delta stayed at one worker (14.30 and 14.03 s
wall). Both tuned runs for each composition matched main's MP4 with
`cmp` and its ordered `quality`, `codedWarnings` and `warnings` JSON
arrays with `diff`. The MP4 hashes remain unchanged. No Windows
re-benchmark was run.

With GPU required under Xvfb, `cargo test --locked -p celesta-exporter
--features runtime-tests` passed 296 unit, 75 CLI integration, and 33 runtime
tests. Exporter Clippy with all targets, runtime tests, and `-D warnings`
passed, as did workspace formatting and the staged diff check.
