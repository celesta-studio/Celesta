# Check a plugin's approval again before it runs (2026-12-15)

Part of #691: "Approval is checked when plugins are discovered, but their
files are read again when used."

## Scope

A plugin the user allowed for its fingerprint is checked against that
fingerprint again when a content plugin's process starts (and restarts),
before any React runtime (Node) starts with it, and before a media plugin's
process starts. The CLI's own reads (`packages/cli`) are left to the next
item, which hands Node the hash through `CELESTA_PLUGINS`.

Not covered: the fingerprint hashes only the files the manifest names
(`executable`, `module`, `types`, `hooks`, `ambientTypes` and the manifest
itself). Other files those load, such as JavaScript that `module` imports,
can still change without the check noticing. Tracked on #691.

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
- `RuntimePlugins::approved` lists the plugins `InstalledPlugins::runtime`
  hands Node that have a module or hooks and an `approved` fingerprint (the
  first of each id, as `runtime_entries` passes them).
  `RuntimePlugins::check_approved` checks each.
- `ReactBridge::spawn_with_options` calls it before it starts Node and fails
  with `ReactBridgeError::PluginChanged`. Every runtime the editor, exporter
  and MCP server start goes through it: `reload_composition`, the preview
  worker's `ensure_react_bridge` (respawned when `ReactPreviewContext`
  changes, such as toggling interactive mode), `react_audio`, `occurrences`
  and `component_schema`. A failed reload keeps the old bundle as before; a
  failed preview spawn is remembered on its `ReactPreviewBridge` and not
  retried until the context changes.
- `RuntimePlugins`, `ReactPreviewContext`, `MediaPlugin` and
  `MediaDiscovery` are `PartialEq` only now, since they hold `PluginEntry`
  values, which are not `Eq`.
- `MediaPlugin::approved: Option<PluginEntry>` is the entry when it has an
  `approved` fingerprint. `media_registry` (exporter) wraps each plugin's
  `MediaProcess::factory` so that the check runs every time the factory
  starts a process (decode, describe, export), and a mismatch is
  `MediaError::CodecUnavailable`. The editor (`use_media`), the MCP server
  and the exporter CLI all build their registry with it. Media programs
  beside Celesta are bundled and carry none.
- Every other `PluginEntry` literal sets `approved: None`.

## Checks

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --features runtime-tests --locked -- -D warnings`
- `cargo nextest run -p celesta-plugin-host -p celesta-react-bridge -p celesta-exporter --locked`
  (after `cargo build -p celesta-codec-test`; new tests:
  `approval::tests::an_allowed_plugin_is_checked_again_before_it_runs`,
  `host::failure_tests::a_plugin_changed_since_it_was_allowed_is_not_started`,
  `tests::a_plugin_changed_since_it_was_allowed_stops_the_runtime_from_starting`
  in react-bridge,
  `media::tests::a_media_plugin_changed_since_it_was_allowed_is_not_started`
  in exporter)
- `celesta-editor` tests and the runtime group run in CI; this machine lacks
  `libxkbcommon-x11` to link the editor.
