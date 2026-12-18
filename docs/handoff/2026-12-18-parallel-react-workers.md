# Parallel React workers for GPU video export

React frame evaluation was serial even though the Rust evaluator, hardware
renderer, GPU readback and encoder overlapped. This change parallelizes
React frame evaluation only for hardware video exports. The default starts
with one worker and scales when rendering waits on React, up to half the
available logical CPUs (at most four). `--react-workers N` (or `ExportOptions::react_workers`) overrides
it; one worker uses the same sequential frame requests as before. No more
workers are started than there are frames. Software rendering, stills,
preview, and audio-only exports keep one runtime.

The export reuses the metadata bridge as its first worker. Each additional
worker loads the same entry, properties, selected composition, plugins and
companion project, and independently runs `prepare()`. Each has its own
bridge caches and claims the next available frame only once it is ready.
Explicitly requested workers start when the hardware adapter is selected,
overlapping device, pipeline, and encoder initialization. Workers can submit
their next request before decoding the current response. A bounded window
limits all outstanding work; the renderer reorders by frame index, including
the audio and subtitle descriptors. Clock and
random API warnings are merged once per export. Cancellation ends all
active bridges, including those waiting in `prepare()`; an export error
stops just its render's pool.

See [the startup regression follow-up](2026-12-18-react-worker-startup-stalls.md)
for full-export results with demand-based scheduling.

## Validation

The runtime tests compare ordered frames and nondeterminism warnings from
one and two workers over a nonzero export range, verify the number of
runtimes used, and exercise cancelling multiple bridges. The exporter and
React bridge suites passed with `--features runtime-tests` under Xvfb on the
T4 (587 tests); targeted Clippy and formatting checks passed.

### Tesla T4: initial fixed-assignment implementation

Release builds on a Tesla T4 (Vulkan, driver 580.196.07) and eight Xeon
8259CL vCPUs, exporting the [fframes-grid example](../../examples/versus/bench/celesta/fframes-grid/)
with `ffmpeg/h264_nvenc` (8 Mbps target, 30-frame GOP, no audio).
Each configuration exported three warm-up frames and then a measured
range of 30 frames (0.100–1.100 s) at 3840×2160 and 30 fps. One run
per configuration, with no concurrent exports.

| Release build | React workers | Wall | Render | Export fps (wall) |
| --- | ---: | ---: | ---: | ---: |
| `main` (`9947f690`) | 1 | 20.41 s | 17.82 s | 1.47 |
| With workers, `--react-workers 2` | 2 | 12.89 s | 10.35 s | 2.33 |
| With workers, default | 4 | 9.40 s | 6.79 s | 3.19 |

The default took 54% less wall time in this run. All three exports had
byte-identical MP4s, identical decoded hashes for all 30 frames (framemd5
manifest SHA-256 `93c9825a5e2c1c0850a95d159ed5733e0f87a6dc22f23d233c1b46c5112042c2`),
and the same 1,000 ordered low-contrast warnings. `ffprobe` confirmed
30 H.264 frames at 3840×2160 and 30 fps (one second).
