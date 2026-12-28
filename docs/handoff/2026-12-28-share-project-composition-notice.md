# Share the project's duration, frame count and Composition notice

Five exporter entry points (video, `describe_project`, subtitles, stills and
`--check`) each computed a JSON project's effective duration and frame count
and sent `ExportProgress::Composition`. They now call `report_project`
(`crates/exporter/src/exporter.rs`), which returns the duration and the frame
count. Its React counterpart is `report_composition` (`react_entry.rs`).

Behavior does not change: the duration, then the frame count, is computed
before the notice, so an error in either still sends none, and each caller
sends the notice at the same point as before.

Checked with the exporter's unit and runtime tests, Clippy and rustfmt.
