# `UserSettings::save` through `tempfile` (2026-12-15)

Part of #691.

## Scope

`UserSettings::save` (`crates/plugin-host/src/settings.rs`) wrote a temporary
file with a name fixed per process (`settings.json.<pid>.tmp`) through its own
`write_private` helper, then renamed it. It removed the temporary file only
when the rename failed, so a failed write (a full disk) left it behind, and it
did not `sync_all` before the rename.

## Changes

- `save` makes the temporary file with
  `tempfile::Builder::new().tempfile_in(folder)`, writes, calls
  `as_file().sync_all()`, then `persist(path)`. `tempfile` creates the file
  0600 on Unix whatever the umask, and removes it when it is dropped, so a
  failed write, sync, or rename leaves nothing in the folder.
- `write_private` is gone; `save` was its only caller.
- `tempfile` moves from a dev-dependency to a dependency of plugin-host. The
  workspace's `StagedFile` (`crates/remote`) is not used: it sets 0o666 on
  purpose, and plugin-host should not depend on `celesta-remote`.

## Checks

- `saved_settings_are_the_users_alone` (Unix) still checks the file is 0600
  and its folder 0700.
- `a_failed_save_leaves_no_temporary_file` makes the rename fail (a folder
  that is not empty in the file's place) and checks the folder holds nothing
  else afterwards.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
  --features runtime-tests --locked -- -D warnings`, and
  `cargo nextest run -p celesta-plugin-host --locked` pass on Linux.
