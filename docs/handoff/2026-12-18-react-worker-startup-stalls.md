# Keep React worker startup off the frame delivery path

The fixed round-robin pool blocked on frame 1 while the second Node process
loaded the entry and prepared it. On the Windows RTX 4070, the owner measured
about 1.6 s for that first wait in Delta 0.11.0, where render and encode, not
React, limited throughput.

Explicit worker counts now start additional runtimes as soon as a hardware
adapter is selected, ahead of device, pipeline, and encoder setup. The default
starts with one and scales when at least three of four frames spend more
than a quarter of their own render interval waiting on React, with at least 100 ms
of total wait. The first frame is excluded. Each ready
worker claims the next offset; the renderer folds results in frame order,
with a total window of twice the worker count. Workers still run their own
`prepare()`. Scene lint still runs on the consumer.

See [the sustained starvation follow-up](2026-12-18-react-worker-sustained-starvation.md)
for the Windows cold-frame regression and newer T4 results.

## Full release exports on Tesla T4 before the sustained-starvation change

Linux/Vulkan and NVENC, serial benchmark runs. Delta used the same warm score
cache, H.264 + AAC (two runs per configuration); grid used 8 Mbps and a 30-frame
GOP, with no audio (one run per configuration).

| Composition | Frames | Build / workers | Wall | Render |
| --- | ---: | --- | ---: | ---: |
| Delta film 0.11.0 | 1800 | main `9947f690` | 13.24–13.77 s | 5.63–5.72 s |
| Delta film 0.11.0 | 1800 | branch, 1 | 13.99–14.58 s | 5.74–5.89 s |
| Delta film 0.11.0 | 1800 | branch, default | 13.53–14.30 s | 5.83–5.87 s |
| fframes-grid | 303 | main `9947f690` | 181.14 s | 178.13 s |
| fframes-grid | 303 | branch, 1 | 175.61 s | 172.51 s |
| fframes-grid | 303 | branch, default | 58.26 s | 55.13 s |

All six Delta MP4s were byte-identical, as were all three grid MP4s.
`ffprobe` confirmed 1800 H.264 frames with AAC for Delta and 303 H.264
frames at 3840×2160 for grid.

The exporter runtime test holds the secondary runtime in `prepare()` until
the primary has evaluated a frame the old round-robin schedule could not
reach. It compares the complete frames and warnings to the one-worker export.
