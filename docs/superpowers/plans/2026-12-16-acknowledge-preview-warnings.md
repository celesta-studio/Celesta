# Acknowledging preview warnings Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let the user close the preview warnings strip; warnings not seen before bring it back, and the Problems tab keeps every warning readable.

**Architecture:** `Problems` (`crates/editor/src/problems.rs`) gains preview notes, keyed preview warnings, and a set of acknowledged keys; all rules live there and are unit-tested. The preview worker (`crates/editor/src/preview.rs`) splits info-level plugin notices into notes and keys warning-level ones without the layer path. The strip, the React Preview dock box, the Problems tab, and the counts read the new `Problems` API.

**Tech Stack:** Rust, GPUI (`gpui-kit`), `cargo test -p celesta-editor`.

**Spec:** `docs/superpowers/specs/2026-12-16-acknowledge-preview-warnings-design.md`

## Global Constraints

- Acknowledgements are not saved: they live in `EditorView::problems` for as long as the view runs.
- Export reports are unchanged (`PluginNotice`'s `Display`, `note: ` prefix, stays as it is).
- Rendering change: attach before/after screenshots of the same scene (AGENTS.md).
- User guide in `packages/website/content/{en,ja}/` and the handoff note in `docs/handoff/2026-12-16-acknowledge-preview-warnings.md`.

## Review Focus

- A preview reload with the same warnings after acknowledging: the strip stays closed (Task 1 test `acknowledged_warnings_stay_acknowledged_across_reloads`).
- A new warning while others are acknowledged: only the new one is listed and counted (Task 1 `a_new_warning_is_not_acknowledged`).
- The same VRM notice on a layer at another path: still acknowledged (Task 2 `plugin_warning_key_leaves_out_the_layer`).
- A warning that disappears and comes back: still acknowledged (Task 1 reload test covers it by resetting warnings to empty in between).
- Forgetting acknowledgements: everything is listed and counted again (Task 1 `forgetting_acknowledgements_lists_every_warning_again`).

---

### Task 1: Preview warnings, notes, and acknowledgements in `Problems`

**Files:**
- Modify: `crates/editor/src/problems.rs` (types, `Problems` fields and methods, `summarize_warnings`, tests)

**Interfaces:**
- Produces:
  - `pub(crate) struct PreviewWarning { pub(crate) text: String, pub(crate) key: String }` with `PreviewWarning::new(text: impl Into<String>) -> Self` (key = text) and `PreviewWarning::keyed(text, key) -> Self`.
  - `Problems::set_preview_warnings(&mut self, Vec<PreviewWarning>)`, `preview_warnings(&self) -> &[PreviewWarning]`.
  - `Problems::set_preview_notes(&mut self, Vec<String>)`, `preview_notes(&self) -> &[String]`.
  - `Problems::is_acknowledged(&self, &PreviewWarning) -> bool`.
  - `Problems::unacknowledged_preview_warnings(&self) -> Vec<&PreviewWarning>`.
  - `Problems::acknowledge_preview_warnings(&mut self)` — every current warning's key.
  - `Problems::has_acknowledged_preview_warnings(&self) -> bool` — any current warning acknowledged.
  - `Problems::forget_acknowledged_preview_warnings(&mut self)`.
  - `warning_count()` counts unacknowledged preview warnings only; notes never count.
  - `summarize_warnings(&Problems) -> WarningsSummary<'_>` with fields `shown: Vec<&str>` (first `SUMMARY_WARNING_LIMIT` unacknowledged), `hidden: usize` (other unacknowledged), `acknowledged: usize` (current warnings acknowledged).

- [ ] **Step 1: Write the failing tests** in `problems.rs`'s test module (update the existing ones that call `set_preview_warnings` with strings):
  - `notes_are_neither_warnings_nor_logged`: notes set → `warning_count() == 0`, `preview_notes()` returns them, history empty.
  - `acknowledging_hides_every_current_warning`: two warnings, acknowledge → `unacknowledged_preview_warnings()` empty, `warning_count() == 0`, `has_acknowledged_preview_warnings()`.
  - `acknowledged_warnings_stay_acknowledged_across_reloads`: acknowledge, set `[]`, set the same two again → still none unacknowledged.
  - `a_new_warning_is_not_acknowledged`: acknowledge `[a]`, set `[a, b]` → unacknowledged is `[b]`, `warning_count() == 1`.
  - `warnings_are_acknowledged_by_key`: acknowledge `keyed("x (layer 1): t", "x: t")`, set `keyed("x (layer 2): t", "x: t")` → acknowledged.
  - `forgetting_acknowledgements_lists_every_warning_again`.
  - `summary_lists_unacknowledged_warnings_and_counts_the_rest`: five warnings, one acknowledged → `shown.len() == 3`, `hidden == 1`, `acknowledged == 1`.
- [ ] **Step 2:** `cargo test -p celesta-editor problems::` — fails to compile.
- [ ] **Step 3:** Implement. Acknowledged keys are a `HashSet<String>` field on `Problems`.
- [ ] **Step 4:** `cargo test -p celesta-editor problems::` — passes (callers in other files fixed in Tasks 2–3; run after them if compile blocks).

### Task 2: Split plugin notices in the preview worker

**Files:**
- Modify: `crates/editor/src/preview.rs` (`PreviewResult`, the render loop around `plugin_notices()`), `crates/editor/src/background.rs` (`show_preview_result`), `crates/editor/src/refresh.rs` (clears)

**Interfaces:**
- Consumes: `PreviewWarning`, `Problems::set_preview_notes`.
- Produces: `PreviewResult { warnings: Vec<PreviewWarning>, notes: Vec<String>, .. }`; `fn plugin_diagnostics(notices: &[PluginNotice]) -> (Vec<PreviewWarning>, Vec<String>)`.

- [ ] **Step 1: Failing tests** (in `preview.rs` tests or `crates/editor/src/tests.rs`): `plugin_info_notices_are_notes` (text `"vrm (layer a): Contact: x"`, no `note: ` prefix), `plugin_warning_key_leaves_out_the_layer` (two notices on layers `a` and `b` with the same plugin and message share the key `"vrm: Avatar use: only the author"`, texts keep `(layer …)`).
- [ ] **Step 2:** run, fails.
- [ ] **Step 3:** Implement; every other warning becomes `PreviewWarning::new(text)`. `background.rs` sets both; `refresh.rs` clears both.
- [ ] **Step 4:** `cargo test -p celesta-editor` passes.

### Task 3: The strip, the dock box, the Problems tab

**Files:**
- Modify: `crates/editor/src/viewer.rs` (`viewer_panel`, `preview_warnings_strip`, `preview_warnings_summary`), `crates/editor/src/panels.rs` (React Preview box), `crates/editor/src/problems_panel.rs` (`problems_panel`)

- [ ] **Step 1:** The strip shows when there is any unacknowledged warning. Its first row: the summary lines, with a ghost `xsmall` icon button (`IconName::Close`, tooltip "Acknowledge") at the top right calling `acknowledge_preview_warnings()`. Below the listed lines: "N more", then "N acknowledged" (muted), then `Show in Problems`.
- [ ] **Step 2:** The React Preview dock box shows under the same condition with the same summary (no close button there: closing belongs to the strip).
- [ ] **Step 3:** Problems tab, Active section: each preview warning as today; an acknowledged one uses a muted icon and a heading "Preview warning · acknowledged". Notes listed after them with the info icon and heading "Preview note". When `has_acknowledged_preview_warnings()`, a ghost button "Show acknowledged warnings again" after them.
- [ ] **Step 4:** `cargo clippy -p celesta-editor --all-targets -- -D warnings` and `cargo test -p celesta-editor` pass.
- [ ] **Step 5:** Run the editor on a project with a VRM layer; screenshot before (main) and after: strip visible, closed, Problems tab.

### Task 4: Docs

- [ ] User guide: find the page describing the Problems tab / preview warnings in `packages/website/content/en/` and `ja/`, add the acknowledge behavior.
- [ ] `docs/handoff/2026-12-16-acknowledge-preview-warnings.md`: spec, implementation, checks.
- [ ] Commit.
