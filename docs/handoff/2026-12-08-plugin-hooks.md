# Plugin hooks and the bundler hook (2026-12-08)

Issue: #961. Design: [`2026-12-08-plugin-hooks-design.md`](2026-12-08-plugin-hooks-design.md).

A plugin can name a hooks module in `plugin.json` (`"hooks"`). Its default
export, made with `definePlugin` from the new `@celesta.studio/plugin-kit`, has a
`bundler` hook that receives the esbuild options the CLI is about to bundle
an entry with and returns the options to use. A plugin can also ship
ambient declarations (`"ambientTypes"`) that a declaring project's TypeScript
support includes.

## What changed

- **`packages/plugin-kit` (`@celesta.studio/plugin-kit`).** `definePlugin`,
  `PluginHooks`, `BundlerHook`, `BundlerContext`, `KNOWN_HOOKS`, and the
  esbuild types a hook needs (`BuildOptions`, `EsbuildPlugin`, `PluginBuild`,
  `Loader`, `OnLoadArgs`, `OnLoadResult`, `OnResolveArgs`, `OnResolveResult`).
  Unlike the other `@celesta.studio/*` packages it is not private: it is
  meant for plugin authors, and is to be published to npm with Celesta's
  releases. The CLI depends on it, so it is staged into the project
  TypeScript support (without an `@celesta/plugin-kit` alias, a name that
  never existed). `esbuild` is a peer dependency for its types; the support
  stages the CLI's own esbuild declarations.
- **`scripts/plugins/build.mts` and `manifest.mts`.** `hooks` is checked with
  `tsc` against the project types and built into `js/hooks.mjs` with
  everything but Node's built-in modules bundled in, after the module (whose
  build replaces `js/`). `ambientTypes` must be a `.d.ts` in a folder of its
  own below the plugin's folder; it is checked with `skipLibCheck: false` and
  `types: []`, and that folder's `.d.ts` files replace `types/`, names kept;
  the manifest gets `types/<name>`. A plugin may have hooks and nothing else.
  An `<out>` whose `types/` overlaps the source folder fails the run first,
  and `--skip-js` checks the hooks and declarations as it checks the module.
  `package-media-plugins.py` accepts a component plugin with hooks only.
- **`crates/plugin-host`.** `Manifest.hooks` and `Manifest.ambient_types`,
  checked like `module`, in the allowance fingerprint and the
  "downloaded from the internet" check. `declared_plugin_ids(root, plugins)`
  reads a project's declaration leniently: `plugins.dependencies` keys, the
  plugins in `plugins.paths` folders (real paths, whole components), and
  their dependencies.
- **`packages/cli`.** `plugins.ts` reads `hooks` and `dependencies` from
  manifests, `plugins.paths` from the project, and picks the hook plugins
  (`hookPlugins`) the same way, dependencies first, then by id.
  `hooks.ts` (`applyBundlerHooks`) calls each `bundler` hook, checks the
  protected options against a snapshot taken before the call, refuses
  output the bundle cannot hold (`file`/`copy` loaders, `packages:
  'external'`, bare-name externals), and wraps each esbuild plugin a hook
  adds: its `setup` is checked the same way afterwards, its `onLoad` results
  may not use `file`/`copy`, and its callbacks are timed and record what they
  load (`transformed`, `file` namespace only) and watch (`watchFiles`,
  `watchDirs`). `loadEntry` runs the hooks before `esbuild.build`, puts
  `shared-runtime` first, sets `metafile`, requires one output file, reports
  slow plugins (≥ 250 ms) on stderr, and on a failed bundle names declared
  plugins that are missing or waiting with hooks.
- **Source positions.** `setUnusableSourceFile` in
  `@celesta.studio/react/internal`: `jsxDEV` records no position for an
  element in a file a hook's esbuild plugin returned the contents of, so
  picking lands on the nearest element written elsewhere. The CLI's test is
  memoized per file name.
- **Reloading.** The ready message's `dependencies` also list bundle inputs
  under the project the editor's source watch would not reload for, and
  every path hooks asked to watch. This holds for every bundle, hooks or
  not: an entry importing a project file outside its own folder now reloads
  when that file changes too.
- **`crates/react-bridge/src/project_types.rs`.** `install_plugin_types`
  copies the ambient folder of each declared plugin to
  `.celesta/plugins/<id>/ambient/` and rewrites
  `.celesta/node_modules/@types/celesta-plugins/index.d.ts` with a reference
  to each (`export {};` when none); the support tsconfig's `types` is
  `['node', 'celesta-plugins']`. Setting up a project's support now finds
  its `plugins.paths` plugins too, and does not need a lock.
  `scripts/typecheck-examples.mjs` lays out ambient declarations the same way.
- **Editor.** The Plugins tab shows "Runs code while bundling." (muted) on
  every row whose local copy has hooks; the allow prompt adds "Runs code
  while bundling, in every project that declares it."
- **Sample.** `examples/plugins/palette`: hooks only, loading `.palette`
  files, with ambient declarations and a demo project in `demo/` that takes
  the plugin from `plugins.paths` (`demo/plugins`, ignored).
- **Docs.** The user guide's "Write a plugin" chapter has a Hooks section,
  and "Trust and approval" says what hooks mean, in en and ja; the Agent
  Skill's plugins reference describes hooks; Renovate groups esbuild with
  esbuild-wasm and holds minor bumps for dashboard approval.

## Checks

- `pnpm --dir packages/plugin-kit test`
- `pnpm --dir packages/react test`, `pnpm --dir packages/cli test` (after
  `pnpm run build:runtime`)
- `pnpm --dir scripts/plugins test`
- `pnpm run typecheck:examples`
- `pnpm --dir packages/website test`
- `cargo test -p celesta-plugin-host --lib`, `cargo test -p
  celesta-react-bridge --lib`, `cargo test -p celesta-editor --bins`, and
  `cargo clippy` on those crates with `-D warnings`
- `python3 -B -m unittest scripts/test_package_macos.py
  scripts/test_package_media_plugins.py scripts/test_publish_plugins.py`

## Not done, noticed

- **Follow-up issues:**
  - #985: declarations generated per project, such as a model's expression
    names as a typed virtual module, which need a hook that runs outside a
    bundle.
  - #986: saying in the registry's index and plugin page that a plugin has
    hooks: the registry format's `kind` has no field for it, and the index
    is generated outside this repository.
- An unlocked plugin in a `plugins.paths` folder reaches the CLI in the
  editor but not in `celesta-exporter` or MCP, which take project folders
  only through the lock, so its hooks follow its module there (see the
  design).
- `@celesta.studio/web` runs no hooks.
- `celesta-plugin-host`'s lib tests failed once in this work (one test, name
  not captured) and passed in eight reruns.
