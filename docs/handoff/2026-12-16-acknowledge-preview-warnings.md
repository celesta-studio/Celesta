# Acknowledging preview warnings (2026-12-16)

## Specification

Design: `docs/superpowers/specs/2026-12-16-acknowledge-preview-warnings-design.md`.

- The warnings strip over the preview has a × button. It acknowledges every
  warning shown and closes the strip.
- The strip comes back only for a warning not acknowledged, lists only
  unacknowledged warnings, and adds a muted "N acknowledged" line.
- The status bar's ⚠ and the Problems tab's count leave acknowledged
  warnings out.
- Problems lists every preview warning; acknowledged ones are muted and
  headed "Preview warning · acknowledged". **Show acknowledged warnings
  again** forgets every acknowledgement.
- Info-level plugin notices (a VRM model's terms that do not restrict the
  video) are preview *notes*: listed in Problems as "Preview note" with the
  info icon, never in the strip or the counts.
- Acknowledgements live in memory and are not saved. Reopening the same
  project (`replace_contents` with the same `source_path`: Reload Plugins, a
  plugin allowed or set up) carries them over; another project starts
  without them.
- A plugin warning is recognized per model: another model with the same
  terms is warned about again.
- A press on the strip does not reach the canvas under it (selecting a
  layer, adding an element, pinning a comment).
- Exports are unchanged: `PluginNotice`'s `Display` keeps the `note: `
  prefix for the exporter's report.

## Implementation

- `crates/editor/src/problems.rs`: `PreviewWarning { text, key }`;
  `Problems` keeps `preview_notes` and an `acknowledged_warnings` key set.
  `warnings_summary()` replaces `summarize_warnings` and returns the listed
  unacknowledged warnings, how many more, and how many acknowledged.
- `crates/editor/src/preview.rs`: `plugin_diagnostics` splits a frame's
  plugin notices. A warning's key is its plugin, every notice its model
  reported, and its message, without the layer path, so the same model's
  notice from a moved or second layer stays acknowledged. Other preview
  warnings are keyed by their text; an unresolved-components warning is one
  entry with its names sorted, each once, on lines of their own
  (`with_component_names`), so a new name brings the whole warning back and
  the same names in another order do not.
- `crates/gpu-renderer/src/mesh.rs`: `PluginNotice::model_notices` is every
  notice the model reported, and a render lists a notice once per model so
  told rather than once per plugin and message. Not the model's files: a
  VRM layer's files include its motions, which do not change the terms,
  while the avatar's name, version, and authors head its notices. Two
  avatars whose notices are the same word for word count as one. The
  exporter still prints each plugin and message once per export.
- `crates/editor/src/lifecycle.rs`: `replace_contents` moves the
  acknowledgements (`Problems::take_acknowledgements_from`) when the same
  project reopens.
- `crates/editor/src/viewer.rs`: the strip's × button; it shows while
  `has_unacknowledged_preview_warnings()`. The React Preview dock box
  (`panels.rs`) shows the same summary under the same condition, without a
  × button.
- `crates/editor/src/problems_panel.rs`: muted acknowledged warnings, the
  "Show acknowledged warnings again" button, and the notes.
- User guide: "Preview warnings" in `01-(getting-started)/04-preview.md`
  and a sentence in `06-(more)/05-(plugins)/01-plugins.md`, en and ja.

## Checks

- `cargo test -p celesta-editor` (new tests in `problems.rs` and
  `preview.rs`) and `cargo test -p celesta-gpu-renderer plugin_notices`.
- `cargo clippy -p celesta-editor -p celesta-gpu-renderer -p celesta-exporter --all-targets -- -D warnings`.
- Screenshots of a VRM scene before and after, in the pull request.
