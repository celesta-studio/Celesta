# Edit React keyframes in the inspector

## Specification

In interactive mode, show an animated numeric property's keyframes with their
local frame, value, and incoming easing. Let the user jump to a key, add at the
playhead with the preview's current value, edit frame/value/easing, and delete
any key except the last. Each write is one undoable change to the TSX file.

## Implementation

- `source-edit::KeyframeTrack` recognizes literal scalar `keyframes()` from
  Celesta React. It follows single-use local const bindings and uses the source
  report's candidate clocks without guessing when multiple clocks fit.
  Edits touch the key objects or fields and their separators, not the whole
  array. Moves preserve key order, and values and times round-trip without
  inspector rounding.
- The editor shows the list in the property's existing section and uses a
  dialog to edit one key. Shared components use the existing **Shared value**
  scope; no per-scene lifting is attempted. The write re-resolves the track
  from disk, checks the resulting TSX, and uses the existing undo/reload path.
- This does not convert static values into animations or replace the
  `interpolate()` workflow. Object-valued tracks, drift, and custom easing
  functions remain source-only. An existing cut can be edited or deleted;
  adding or moving a key to an occupied frame is not supported.

## Checks

- `cargo test --locked -p celesta-source-edit -p celesta-editor` exercises source
  edits, frame ambiguity, and the editor's stale-track guard.
- `cargo build --locked -p celesta-editor`,
  `cargo clippy --locked --workspace --all-targets --features runtime-tests -- -D warnings`,
  `cargo fmt --all -- --check`, `pnpm run build:runtime`, and `pnpm run test:runtime`.
- A full `cargo test --workspace --features runtime-tests` run stopped in
  `celesta-codec-test` because Cargo ran its integration test from a build
  output directory without the codec executable; CI prebuilds targets and
  uses nextest instead.
