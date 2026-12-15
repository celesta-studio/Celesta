# Editor saves keep a file changed elsewhere (2026-12-15)

Issue #1023.

## Specification

When a file the editor is saving changes on disk between the read and the
write (an external editor or an agent writes it while the edit is computed
or the staged files are written), the save is refused and the outside
change is kept. The error names the file that changed, with the message
undo already uses ("<path> changed outside Celesta"), and is reported where
the failed save was reported before. A refused save records no history
entry. With several files, a change to any of them refuses the whole save,
so no file is written.

A write that lands between the final check and the rename is not caught.

## Implementation

`write_files` in `crates/editor/src/edit_history.rs` takes a `FileWrite` per
file, carrying the text the file was read with. After every staged file is
written and before the first publish, it reads every file again and returns
`HistoryError::ChangedOutside` for the first one that differs. The staged
files are removed when they drop. `write_recorded`, `write_all_recorded` and
undo or redo (`Pending::apply`) pass the texts they read. Undo and redo keep
their earlier check, so a changed file still refuses before a read-only one.

## Checks

- `cargo fmt --all --check`
- `cargo clippy -p celesta-editor --all-targets --locked -- -D warnings`
- `cargo nextest run -p celesta-editor --locked`, including the new tests in
  `edit_history`: a write during the edit, a file created during the edit, a
  change to the second of two files, and a save that undoes and redoes.
