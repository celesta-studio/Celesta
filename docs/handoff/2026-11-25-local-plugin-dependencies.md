# Dependencies a project's own plugin folders satisfy (2026-11-25)

## Problem

A project could declare only registry plugins in `plugins.dependencies`. A
dependency on a plugin the project builds into one of its own folders
(`plugins.paths`), such as `examples/delta`'s `flag` and `turntable`, made
`celesta plugin install` fail (`no plugin named flag in the registry`), and
left the lock out of date for the editor and the exporter (`celesta.lock does
not match celesta.config.json for flag`), which then stopped the export.

```json
{
  "plugins": {
    "dependencies": { "code": "0.10.0", "flag": "0.1.0" },
    "paths": ["./plugins"]
  }
}
```

## Specification

1. **Resolution.** `lock_project` reads the project's folders first
   (`local_dependencies`: `project_plugin_paths` searched as discovery does,
   manifests only, nothing runs). A dependency whose plugin there (the one
   that takes the id) has a version within the requirement is locked from its
   folder; only the rest are resolved from the registry. A project's own
   plugin therefore wins over a registry plugin with the same id: the project
   folder is the project's explicit choice, locking needs no network for it,
   and a registry plugin published later under the same id cannot take its
   place. A dependency neither has fails with `ProjectError::NotFound`
   (`flag is not in the registry, and plugins/flag holds version 0.2.0, which
   ^0.1.0 does not allow`, or `…, and no plugin folder of the project
   (plugins.paths) holds it`); `--json` gives it `plugin_not_found`.
2. **Lock format.** Such dependencies are a new top-level `local` map, written
   between `celesta` and `plugins` and left out when empty, so locks without
   them keep their bytes:

   ```json
   "local": {
     "flag": { "path": "plugins/flag", "version": "0.1.0" }
   },
   ```

   `path` is the plugin folder relative to the project root with `/` between
   parts; `LocalPlugin::directory` refuses one that does not stay inside the
   root by its text. No hashes and no `celesta` range are recorded: these
   folders are often per-machine build output, and discovery checks the
   manifest's own range. `format` stays 1. An older Celesta keeps `local` as
   an unknown key (and writes it back), but reports its ids as not locked.
3. **Lock check.** `check_lock` takes a dependency as locked when `plugins` or
   `local` has it within its requirement, and an id in either that is no
   dependency as an orphan (`Lockfile::contains`, `Lockfile::version`).
4. **Discovery.** `StoreSearch` adds each `local` folder as a
   `PluginSource::Project` search path unless a project folder already covers
   it (the folder itself or its parent), so command-line tools, which do not
   search `plugins.paths`, find it, and the editor reads it once.
   `settle_local` reports a locked folder with no plugin, another id, or
   another version as `DiscoveryError::LockUnsatisfied` (`there is no plugin
   in plugins/flag`, `plugins/flag holds version 0.2.0; run `celesta plugin
   install` to lock it`). For `find_for_project` that is
   `LockProblem::Unsatisfied`, so the exporter and the MCP server stop before
   rendering, unless an explicit folder supplies the id; the editor lists it in
   Problems. A plugin found there at another version still runs, as a project
   plugin without a lock would.
5. **Approval is unchanged.** A locally locked plugin is a project plugin: it
   waits for the user's approval in the app, and the command-line tools run it
   once it is allowed there or with `--allow-plugin <id>` (otherwise its import
   fails with the usual "waits for your approval" error). Unlike a store
   folder it has no install-time hash to stand in for that question.
6. **Other operations.** `install_locked` has nothing to install for `local`
   entries. `remove_dependency` removes the id from `local` too, and
   `plan_update` skips ids a project folder satisfies. `celesta plugin update`
   prints `locked flag 0.1.0 from plugins/flag`. The React runtime's
   missing-plugin hint (`packages/cli/src/plugins.ts`) reads `local` and says
   `celesta.lock takes it from the project folder plugins/flag, but no plugin
   there can run; build it there …`.

## Implementation

| Path | Change |
| --- | --- |
| `crates/plugin-host/src/lock.rs` | `Lockfile::local`, `LocalPlugin` (`directory`), `contains`, `version`. |
| `crates/plugin-host/src/lock_check.rs` | `check_lock` counts `local`. |
| `crates/plugin-host/src/registry.rs`, `manifest.rs` | `LocalFolder`, the extra search paths in `StoreSearch::around`, and `settle_local`, called after `settle` in `discover_in_with`. |
| `crates/registry-client/src/project.rs` | `local_dependencies`, the split in `lock_project`, `ProjectError::NotFound`. |
| `crates/registry-client/src/edit.rs` | `remove_dependency` and `plan_update`. |
| `crates/cli/src/commands/project.rs`, `json.rs` | `changes` names local entries; `NotFound` is `plugin_not_found`. |
| `packages/cli/src/plugins.ts` | `ProjectPlugins.local` and its hint. |
| `examples/delta/celesta.config.json`, `celesta.lock`, `README.md` | `flag` and `turntable` declared and locked from `plugins/`. |
| `packages/website/content/{en,ja}/docs/05-(more)/05-plugins.md`, `skills/celesta/references/{plugins,errors}.md` | "Dependencies a project brings", the lock's `local`, and the new messages. |

## Checks

Run in this worktree on macOS (Apple M4), with `PKG_CONFIG_PATH` pointing at
Homebrew's `ffmpeg@8`.

| Command | Result |
| --- | --- |
| `cargo test -p celesta-plugin-host -p celesta-registry-client -p celesta-cli -p celesta-editor -p celesta-exporter --locked --no-fail-fast` | 1745 passed, 1 failed: the timing check `a_process_left_holding_stderr_does_not_delay_the_diagnostic` (`media.rs`, unchanged here), which passed when rerun alone. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed. |
| `cargo fmt --all -- --check`, `git diff --check` | Passed. |
| `pnpm run test` in `packages/cli` (after `pnpm run build:runtime`) | 139 passed. |
| `pnpm run check` in `packages/website` | No issues (only the existing OGP warnings). |

End to end, with `HOME` set to a scratch folder so the user's store and
settings were untouched: a project declaring `flag` `0.1.0` with
`plugins.paths: ["./plugins"]`, and `flag` built there by
`scripts/plugins/build.mts`.

- `celesta plugin install` wrote a lock with `local.flag` (`plugins/flag`,
  `0.1.0`) and empty `plugins`, without the network; `install --locked
  --offline` said `celesta.lock is satisfied`.
- `celesta-exporter --react --allow-plugin flag ./film.tsx --frame 10` drew
  the flag from the plugin's process, with no `--plugin-dir`.
- Without `--allow-plugin`, the import failed with the usual "waits for your
  approval" error.
- With `plugins/flag` moved away, the export stopped before starting:
  `the project's locked plugins are not installed: flag 0.1.0 (there is no
  plugin in plugins/flag)`.

Not checked: the desktop app's GUI, `examples/delta` itself (its lock was
written by hand in the format above; its plugins were not built), the
first-party plugins' workspace, and Linux and Windows.

## Known gaps

- `celesta plugin add <id>` still asks the registry first, so a project
  plugin is added by editing `plugins.dependencies` and running `celesta
  plugin install`.
- The Plugins tab's **This project** section lists registry entries only; a
  locally locked plugin appears with the project's folder plugins.
- `install --json` reports only registry entries.
