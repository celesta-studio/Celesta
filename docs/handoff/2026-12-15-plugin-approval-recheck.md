# Check a plugin's approval again before it runs (2026-12-15)

Part of #691: "Approval is checked when plugins are discovered, but their
files are read again when used."

## Scope

A plugin the user allowed for its fingerprint is checked against that
fingerprint again when a content plugin's process starts (and restarts),
and before `reload_composition` starts a React bundle. The CLI's own reads
(`packages/cli`) are left to the next item, which hands Node the hash
through `CELESTA_PLUGINS`.

## Changes

- `PluginEntry::approved: Option<String>` is the fingerprint
  `InstalledPlugins::allowed_by` allowed it as. It is `None` for plugins that
  are not asked about (explicit, bundled, locked, store) and for those
  `allowed_allowing` lets run for one run.
- `PluginEntry::check_approved` fingerprints the files again and fails with
  "<directory> changed since you allowed it; reload plugins to allow it
  again" on a mismatch. Reload Plugins then shows the existing prompt, with
  its "Changed since you allowed it." note.
- `PluginProcess::start` calls it first, so neither the first start nor a
  restart runs a replaced program. A refused start is recorded as failed and
  is not tried again until the host stops the plugin, as for other failed
  starts.
- `reload_composition` checks the plugins Node loads (those with a module
  or hooks) on its background thread before spawning the bridge; a mismatch
  is the reload's error, so the preview worker keeps the old bundle.
- Every other `PluginEntry` literal sets `approved: None`.

## Checks

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --features runtime-tests --locked -- -D warnings`
- `cargo nextest run -p celesta-plugin-host -p celesta-react-bridge --locked`
  (new tests: `approval::tests::an_allowed_plugin_is_checked_again_before_it_runs`,
  `host::failure_tests::a_plugin_changed_since_it_was_allowed_is_not_started`)
- `celesta-editor` tests and the runtime group run in CI; this machine lacks
  `libxkbcommon-x11` to link the editor.
