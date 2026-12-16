# Cancelling a React export that waits on Node (2026-12-15)

Issue #1021.

## Problem

`ExportCancellation::cancel` killed an export's plugin and codec processes,
but the React runtime was spawned without `SpawnOptions::stop`. An export
waiting on Node (a `prepare()` waiting on a remote API, or a frame that
does not answer) kept running until Node answered. Under MCP, the export
holds the render lock, so the next `render_frames` or `export_video` waited
too.

## Changes

- `ExportCancellation` holds a `RuntimeStop`. `cancel()` stops it along with
  the plugin kill switch. `ReactRuntimeOptions::spawn` takes the
  cancellation and passes the stop to every React export, check, stills,
  and subtitle run. `describe_react_entry` passes a fresh cancellation.
- A spawn that a cancel interrupted fails as `ExportError::Cancelled`
  through `ExportCancellation::settle`. Subtitle-only exports settle
  frame errors the same way. Video exports, stills, and checks
  already settled them.
- A single `RuntimeStop` watches one runtime at a time. An export runs only
  one runtime at a time, so this is enough.

## Checks

- `crates/exporter/tests/runtime/cancel.rs` covers both the `prepare()`
  wait and the frame wait. In each case the entry writes its runtime's pid
  and then hangs. The cancel must end the export within 10 s as
  `Cancelled`, the runtime process must be gone, and the directory must hold
  no staged output. Without the stop, both tests time out.
- `crates/mcp/tests/runtime/export.rs`,
  `export_video_cancel_ends_a_hanging_prepare_and_frees_the_gpu`, cancels
  `export_video` while `prepare()` hangs. It then expects the runtime to
  exit and the next `render_frames` to succeed.
