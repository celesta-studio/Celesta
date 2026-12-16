# The React runtime looks plugins up instead of discovering them (2026-12-15)

## Scope

Issue #691, "The CLI repeats the host's plugin discovery with weaker rules".
`packages/cli/src/plugins.ts` searched the plugin folders Celesta had already
checked a second time, with weaker rules (no check of `executable`, `types`,
or `components`; an unparsable manifest skipped silently; symbolic-link
plugin folders not followed). Celesta now passes the plugins it found, and
the runtime only looks them up. This also removes the limit on plugin folders
whose path contains `;`, `:`, or `"` (#652).

The approval fingerprint is not passed yet: it can be added to each entry
once the approval re-check (#1096) lands.

## Changes

- `RuntimePlugins` (crates/plugin-host) has `plugins`, the value of
  `CELESTA_PLUGINS` (`PLUGINS_ENV`), and `waiting_imports`. `env()` sets
  `CELESTA_PLUGINS` and `CELESTA_WAITING_PLUGIN_IMPORTS`; Celesta no longer
  sets `CELESTA_PLUGIN_PATH` or `CELESTA_WAITING_PLUGIN_PATH` for the runtime.
- `CELESTA_PLUGINS` is one JSON object:

  ```json
  {
    "plugins": { "<id>": { "directory": "<abs>", "module": "<abs>", "hooks": "<abs>", "dependencies": ["<id>"] } },
    "waiting": { "<id>": { … } }
  }
  ```

  `plugins` may run; `waiting` waits for the user's approval. `module` and
  `hooks` are present only when the manifest names them. All paths are
  absolute; the first plugin with an id wins. A path that is not Unicode is
  written lossily (Node reads paths as strings anyway).
- `InstalledPlugins::runtime_path`, `path_list`, and `breaks_path_list` are
  gone, and discovery no longer skips a folder whose path contains the
  path-list separator or a quote.
- `plugins.ts`: `runtimePlugins()` parses `CELESTA_PLUGINS` when it is set.
  Without it (`celesta-react-render` run on its own, a published bin), it
  falls back to `findPlugins` over `CELESTA_PLUGIN_PATH` and
  `CELESTA_WAITING_PLUGIN_PATH`. The fallback now follows a linked plugin
  folder (`stat` on each entry) as Celesta's `Path::is_dir` does. The
  fallback keeps its checks, so its tests stay.

## Checks

- `cargo fmt --all --check`
- `cargo clippy -p celesta-plugin-host -p celesta-editor -p celesta-react-bridge --all-targets --features runtime-tests --locked -- -D warnings`
- `cargo nextest run -p celesta-plugin-host -p celesta-react-bridge --features runtime-tests`
- `cargo nextest run -p celesta-exporter -p celesta-mcp --features runtime-tests -E 'test(/plugin|waiting|stand_in|allow/)'`
- `pnpm run lint`, `pnpm run test:runtime`
