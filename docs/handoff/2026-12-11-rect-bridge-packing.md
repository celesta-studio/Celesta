# Compact Rect runs for hardware GPU video export

## Scope

Reduce the cost of sending a large React scene with one `<Rect>` per circle
without changing its scene or pixels. This branch starts from main at
`de17a764`; it does not require #1009 or the GPU early-rejection patch.

The hardware video exporter opts in per frame. The CLI packs runs of at
least 32 compact, translation-only, centered, full-opacity solid rects.
It keeps their IDs, positions, sizes, corner radii, and color strings in
JSON tuples; the bridge restores their original painter order before
resolving statics. Mixed layers, strokes, masks and static definitions
keep ordinary encoding. An older runtime can ignore the request. The
editor and software export do not opt in.

The React `Rect` component also skips an unused props copy for undashed
shapes. Theme resolution, the dashed outline path and React reconciliation
are unchanged. No composition API changed.

## Where the time went

In a production V8 CPU profile of 17 bridge frames (including five warm-up
frames), 4.68 s of samples were attributed to settle. The `Rect` component
and its descendants accounted for 2.13 s; other hooks/component evaluation
0.62 s; host props comparison 0.27 s; other host updates 0.05 s; and font
collection 0.07 s. Other settle work, including reconciliation and commit
traversal, accounted for 1.65 s. Host-instance allocation itself accounted for
only 7 ms over the run. First-mount-only work is not representative of the
per-frame cost. GC was sampled separately (2.21 s across stages).

The JS walk accounted for 2.22 s, all but 2 ms inside layer construction.
Transform extraction and compaction accounted for 0.48 s and effect
extraction 0.40 s. These are sampled CPU times across the run, not
per-frame wall times; allocations can also induce GC outside these stacks.

## Reproducing the hardware comparison

Build both worktrees' JS runtimes (`pnpm run build:runtime`). Then, from
this worktree:

```sh
cargo build --release -p celesta-bench --example rect-bridge-profile
export NODE_ENV=production
bin=target/release/examples/rect-bridge-profile
entry=crates/react-bridge/examples/rects-overdraw.tsx
RECT_CLI=/path/to/main/packages/cli/dist/cli.js "$bin" "$entry" 20
RECT_PACKED=1 "$bin" "$entry" 20
```

The harness uses Vulkan, refuses software adapters, and pipelines frame
evaluation, decode, render and YUV420p readback. It excludes video encoding
and accepts an optional raw output path for bytewise comparisons.

## T4 results

Three pairs of sequential 20-frame runs on the Tesla T4 (driver
580.196.07), with the order reversed in the first and last pairs and no
concurrent tests or builds. The workload is 3840×2160 with 99,000
rectangles. Baseline wall times: 13.375, 13.198, 12.947 s. Packed wall
times: 11.614, 11.190, 11.255 s. Earlier runs shared the CPU with builds
or tests and are not included.

| Measurement | Main | Packed |
| --- | ---: | ---: |
| Pipeline wall, median | 13.198 s | 11.255 s |
| React settle | 344.5 ms | 293.4 ms |
| JS scene walk | 147.8 ms | 149.0 ms |
| JSON stringify | 62.1 ms | 24.5 ms |
| UTF-8 and pipe write | 27.8 ms | 8.6 ms |
| Rust frame decode, including unpacking | 171.3 ms | 73.4 ms |

Per-stage values are medians of run medians after five warm-up frames,
from local timing probes in the built JS and the Rust harness. Packing
runs occurs between the JS walk and stringify probes. These stages
overlap and do not sum to wall time. Wire payload fell from approximately
19.46 MB in baseline profiling to 6.59 MB. The measured wall improvement
was 14.7%; this is not a video-encoding benchmark.

## Validation

- The first eight 4K frames have byte-identical YUV420p readback (SHA-256
  `14a56f2ab6ffe6105f98167597a786f794cba2fd7baa31ffef7dff0637e452b3`).
  Before/after captures of frame zero accompany the handoff.
- React and CLI Vitest: 420 and 215 tests passed, respectively.
- Rust React bridge: 134 unit and 50 runtime tests passed. The runtime
  parity test exercises multiple runs, nested groups, intervening layers,
  and static subtree reuse.
- Exporter: 278 unit, 75 integration and 30 runtime tests passed. Local
  Cargo 1.100 required copying the built test codec beside the test binaries
  in its new build layout; no repository configuration changed.
