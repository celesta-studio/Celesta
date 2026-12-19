# Plugin commands refresh `.celesta/plugins/` (2026-12-20)

`celesta plugin add score` (or `celesta-studio.vrm`, or any plugin) left
`.celesta/plugins/` without the plugin's declarations, so editors reported
`Cannot find module '@celesta-plugin/score'` until the project was opened
in the desktop app, and sometimes even then.

## Cause

Two things together:

- The plugin commands (`add`, `remove`, project `install`, `update`) synced
  agent skills after a change but never touched `.celesta/`. Only
  `celesta init`, **Set Up TypeScript**, and the editor's project load
  (`refresh_project_types`) wrote plugin declarations.
- When `celesta init` or a template-stamp refresh wrote them
  (`project_types::installed_plugins`), it found registry plugins through
  `RegistryContext::current`, which reads `celesta.lock` only for a project
  in the user's `trustedProjects`. A project driven from the command line
  is usually not trusted, so the plugins it locks (`score`, `voicevox`,
  `celesta-studio.vrm`) were left out.

## Change

- `celesta_react_bridge::refresh_plugin_types(root)` rewrites
  `.celesta/plugins/` and the ambient references from
  `installed_plugins(root)` when `.celesta/version.json` exists; a project
  without TypeScript support is left alone.
- `installed_plugins` reads the lock with `RegistryContext::for_project`,
  whether or not the project is trusted, as the command-line tools do.
  Only `.d.ts` files are copied, which run nothing.
- `crates/cli/src/commands/project.rs` calls it after each successful
  `add`, `remove`, project `install`, and `update`, beside the skills sync.
  A failure is a warning and never fails the command.
- The plugins page (`en`, `ja`) says the commands refresh the declarations.

After review (#1136):

- `install_plugin_types` builds the new tree in `.celesta/.plugins.new` and
  swaps it in only once every copy succeeded, so a failed copy no longer
  leaves the project with no declarations. A plugin whose `types` names no
  file (installs do not check it) is skipped instead of failing the rest.
- Nothing is written through a symbolic link, since an untrusted project's
  `.celesta/` can now be written by a plugin command: `.celesta` itself or
  a folder on the way to `@types/celesta-plugins/index.d.ts` that is a link
  is refused, and a link where `plugins/` or that file goes is removed, not
  followed. A plugin's `types` or `ambientTypes` that is a link is skipped.
  The template copy in `install` (`tsconfig.json`, `.gitignore`,
  `node_modules`) is unchanged and still follows links, as before.
- A project with only its own plugin folders (`plugins.paths`), which
  `install` and an argument-less `update` treat as having no registry
  plugins, gets its declarations refreshed on that path too.
- `refresh_plugin_types` returns why plugins may be missing (unreadable
  user settings, `plugins.paths`, or `celesta.lock`), which the CLI prints
  as warnings instead of silently dropping global and `pluginFolders`
  plugins' declarations. A refresh that fails is a warning too; a CLI test
  pins both.

Since `installed_plugins` also feeds `celesta init` and **Set Up
TypeScript** (`install`), those now include an untrusted project's lock
plugins too.

Not changed, in the app: it does not load an untrusted project at all
(`trust_request` stops the open before `FoundPlugins::find`), and once the
project is trusted and has `celesta.config.json`, `lock_root` reads its
lock, so the editor's `refresh_typescript_support` copies the locked
plugins. The one gap left is a folder trusted only for now (no
`celesta.config.json` when it was opened) in which `celesta plugin add`
creates the config during the same app run: until the app restarts,
reopening it rewrites `.celesta/plugins/` without the lock's plugins.

## Checks

- `cargo test -p celesta-cli -p celesta-react-bridge`, including the new
  `crates/cli/tests/types.rs`: `add` and `install` fail without the change,
  and all three typed tests fail with only the CLI hook and the old
  trust-filtered lookup.
- `cargo clippy -p celesta-cli -p celesta-react-bridge --tests`: no new
  warnings.
- On a copy of an untrusted example project with `score` and `voicevox`
  locked, `celesta plugin install --offline` from this build created
  `.celesta/plugins/score/` and `.celesta/plugins/voicevox/` with every
  export the project imports.
