# Plugin hooks, starting with the bundler hook (design, 2026-12-08)

Issue: #961.

## Intent

The CLI (`packages/cli/src/cli.ts`, `loadEntry`) bundles an entry, the npm
packages it imports and the plugin modules it imports into one ES module with
esbuild, then imports it. A plugin has no say in that bundle today, so
whatever a plugin brings in has to be handled by Celesta: #960 gives the
CLI's bundle a `require` after a plugin that bundled undici failed with
`Dynamic require of "…" is not supported`.

More plugins will want a say: importing their own file formats from an entry
(models, puppets, settings files), generating virtual modules at build time
(a model's expression names), transforming code or assets, adding `define`s,
a banner, or externals.

This change gives a plugin a module of **hooks**, written in code the way a
Vite plugin is: an object of callbacks Celesta calls. The first hook is
`bundler`, which receives the esbuild build options and returns them changed.
More hooks are added to the same object later. It also lets a plugin ship
declarations for what its hooks make importable, so a project's TypeScript
knows the types of a format's imports and of virtual modules.

## Goals

- A plugin's `plugin.json` names one hooks module. Its default export is an
  object of hooks; `bundler` is the only one this change defines.
- `bundler` receives the whole esbuild `BuildOptions` the CLI is about to use
  and returns the options to use. It can do what esbuild options can: add
  esbuild plugins (and through them resolve, load and transform), loaders,
  `define`s, a banner, externals.
- The hooks of the plugins **the entry's project declares** apply, in a
  deterministic order, and give the same bundle on every machine and whether
  the CLI is started by the editor's preview, an export, or the MCP server.
- The hook types are public: a package plugin authors import them from, which
  ships in the project TypeScript support now and can be published to npm
  later as it is.
- A plugin can ship ambient declarations (`declare module '*.palette'`,
  `declare module 'virtual:palette/names'`) that the project's
  TypeScript support includes for the plugins the project declares.
- The editor reloads when a file the bundle read through a hook changes.
- Celesta's own guarantees still hold with any hooks: `react` and
  `@celesta.studio/*` resolve to the CLI's instances, error stacks map back to
  the entry's sources, and the nondeterminism check reports the entry's calls.

## Non-goals

- **No declarative settings in `plugin.json`** (the issue's `loaders`,
  `define`, `banner`, `external`). Two plugins declaring the same thing would
  need Celesta to arbitrate; in code, each hook sees what the plugins before
  it returned and decides.
- **No Celesta-specific wrapper over esbuild** (Rollup-style
  `resolveId`/`load`/`transform` run by Celesta). The hook gets esbuild's own
  options; a plugin wanting those hooks writes an esbuild plugin.
- **Not the plugin's own build.** How a plugin author builds their module
  (including fixing their dependencies' compatibility at build time) is the
  plugin's business; `scripts/plugins/build.mts` only learns to build the
  hooks module and the declarations and list them.
- **No hook that sees the final options after every plugin** (Vite's
  `configResolved`) and no lazily resolved values in the options. Possible
  later as another hook.
- **No declarations generated per project** (types computed from a project's
  own model files). This change ships static declarations a plugin writes;
  generating them is a follow-up issue.
- **`@celesta.studio/web`** (the browser engine, which bundles with
  esbuild-wasm on its own) does not run hooks.
- **Hooks of plugins the project does not declare.** A plugin in the user
  folder, the bundled plugins, a registry install or `--plugin-dir` reaches no
  project's bundle through hooks unless that project declares it.

## Anti-goals

- A plugin breaking Celesta's guarantees without a word: changing what the CLI
  needs (below) is an error naming the plugin, never silently undone.
- A bundle depending on the machine or on who starts the CLI: which hooks run
  follows the project's declaration, and their order never follows plugin
  search paths or file system order.

## Approaches considered

1. **Declarative keys in `plugin.json`** (`loaders`, `define`, …). Rejected:
   conflicts between plugins have no good resolution, and each new need is a
   new key.
2. **Rollup-style callbacks run by Celesta** (`resolveId`/`load`/`transform`,
   with Celesta implementing transform chaining on top of esbuild). Survives a
   bundler change, but injects only at points Celesta chose; anything else
   (banner, define, externals, esbuild options) needs more API.
3. **Pass the whole esbuild options (chosen).** Like Vite's `config` hook.
   Plugins can do what esbuild can, with no API for Celesta to grow.
   Cost: esbuild's API becomes part of the plugin API (see "esbuild version").
   Changing bundler later breaks every `bundler` hook (other hooks are
   unaffected).

## Design

### The hooks module

`plugin.json` gains one key naming the hooks module's entry, relative to the
plugin's folder:

```json
{ "id": "palette", "version": "0.1.0", "module": "js/index.ts", "hooks": "js/hooks.ts" }
```

Its default export:

```ts
import { definePlugin } from '@celesta.studio/plugin-kit';

export default definePlugin({
  async bundler(options, context) {
    return {
      ...options,
      loader: { ...options.loader, '.palette': 'text' },
      plugins: [...(options.plugins ?? []), paletteNames()],
    };
  },
});
```

- `definePlugin` returns its argument; it exists for the types.
- A hook may be async.
- A hook name this Celesta does not know (a newer plugin on an older Celesta)
  gives a warning and is ignored. A plugin that needs a hook only some
  Celesta versions have says so with its `celesta` range.
- A default export that is not an object, or a known hook that is not a
  function, fails the bundle with the plugin's id.
- A plugin may have hooks and nothing else: `checkPluginSource`
  (`scripts/plugins/manifest.mts`), which today wants a `module` or a
  `cargoPackage`, accepts `hooks` as something to build.

### Which plugins' hooks run

A plugin's hooks run in a bundle when both hold:

1. **The entry's project declares it.** The project is the nearest folder
   from the entry up that holds `celesta.config.json` (as
   `readProjectPlugins` finds it). Declared means an id in
   `plugins.dependencies`, or a plugin in one of the folders `plugins.paths`
   lists, or a plugin one of those depends on (its manifest's
   `dependencies`, followed transitively): a declared plugin cannot run
   without them, and the project's `celesta.lock` locks them too. An entry
   with no project runs no hooks. First-party plugins are declared the same
   way (the examples list `code` and `voicevox` in `plugins.dependencies`),
   so their hooks follow the same rule.
2. **It can run here.** It is among the plugins the CLI finds on
   `CELESTA_PLUGIN_PATH` (allowed, not turned off). A declared plugin that
   waits for approval, or is missing, runs no hooks; when the bundle then
   fails, the error says that plugin `<id>` has hooks and is waiting (or not
   installed), with the same hint `projectHint` gives for its imports.

So the user folder, the bundled plugins, a registry install and
`--plugin-dir` only make a plugin available; the project's declaration is
what turns its hooks on, and every starter (editor, exporter, MCP,
`ReactBridge` without a project) gets the same hooks for the same project.

One difference stays, by rule 2: a plugin in a `plugins.paths` folder that
`celesta.lock` does not lock reaches the CLI in the editor (once the project
is trusted) but not in `celesta-exporter` or MCP, which take project folders
only through the lock. Its hooks follow its module there, as its imports do
today; locking it makes every starter agree.

The CLI reads the declaration leniently, as `readProjectPlugins` does (keys
of `plugins.dependencies`, plus the ids of found plugins whose directory is
in a `plugins.paths` folder), and follows `dependencies` from the found
plugins' manifests. "In a folder" compares real paths (symbolic links
resolved, `/var` and `/private/var` alike) and whole path components, so
`plugins-extra/` is not inside `plugins/`. The editor applies the same rule
for ambient declarations (below).

When the bundle fails, the error also names each declared plugin that did
not run: a waiting one that has hooks ("has bundler hooks but waits for
approval"), and a missing one with `projectHint`'s advice (whether it has
hooks cannot be known without its manifest).

### The `bundler` hook

`bundler(options: BuildOptions, context: BundlerContext): BuildOptions | Promise<BuildOptions>`

- **Order:** plugins a plugin depends on (`dependencies` in its manifest) run
  before it; otherwise by plugin id. Each hook receives the options the
  previous one returned.
- **What the first hook receives:** the options `loadEntry` builds today,
  **without Celesta's esbuild plugins** (`plugins` starts empty). After the
  last hook, Celesta puts its own plugins (`shared-runtime`, the plugin module
  resolution and the waiting-plugin stand-ins) **before** the hooks' plugins.
  esbuild runs `onResolve` callbacks in registration order and takes the
  first result, so `react`, `@celesta.studio/*` and `@celesta-plugin/*` keep
  resolving as today whatever the hooks add.
- **Banner and footer:** Celesta's own (the `require` of #960, once merged)
  is added after the hooks, before whatever banner the hooks returned, so a
  hook replacing `banner.js` does not drop it.
- **What a hook must not change.** Compared with what the hook received,
  after each hook, so the error names the plugin:
  - `entryPoints`, `bundle`, `write` (false), `format` (`esm`),
    `platform` (`node`), `absWorkingDir`, `outfile`/`outdir` (unset),
    `splitting`, `packages` (`'external'` would leave every npm package
    unbundled). `metafile` is not protected: Celesta sets it to true after
    the hooks, whatever they set.
  - `sourcemap` (`inline`), `sourceRoot`, `sourcesContent`
  - `jsx`, `jsxDev`, `jsxImportSource`, `jsxFactory`, `jsxFragment`,
    `tsconfig`, `tsconfigRaw`, `inject`: these can move JSX off
    `react/jsx-runtime`, past `shared-runtime`
  - `define['import.meta.dirname']`, `define['import.meta.filename']`
  - `plugins` must stay an array (Celesta prepends to it)
- **Changes from inside an esbuild plugin.** An esbuild plugin's `setup` can
  change `build.initialOptions`. Celesta wraps the `setup` of each plugin a
  hook added and checks the same options, and what the bundle can hold
  (below), after it, so that error names the plugin too. The wrapper also
  refuses an `onLoad` result whose `loader` is `file` or `copy`, and after
  the build Celesta checks there is exactly one output file.
- **`context`:**
  - `entry`: the entry's absolute path
  - `projectRoot`: the folder with `celesta.config.json`
  - `pluginDirectory`: the plugin's own directory (for reading its files)
  - `sourceLocations`: whether the bundle is the editor preview's
    (`--source-locations`). The CLI does not know at bundle time whether
    frames will be preview or export frames, so there is no `preview` flag.
  - `esbuild`: the CLI's esbuild module, so a hook that needs esbuild's API
    (`transform`, `build` for a sub-bundle, `version`) uses the same version
    and binary without importing `esbuild` itself.

### What the bundle can hold

The CLI writes the single output file to a temporary folder, imports it and
deletes the folder, so:

- **Assets are inlined.** Loaders that produce files of their own (`file`,
  `copy`) and extra output files are refused with the plugin's id; a format's
  data comes in as `binary`, `base64`, `text` or `json`, or as code an
  `onLoad` returns (such as the file's absolute path, read at `prepare`).
- **Externals must be importable from anywhere.** Node built-in modules,
  `file:` URLs (as `shared-runtime` returns), or, outside Windows, absolute
  paths: esbuild keeps an external's specifier as it is, and the bundle's
  ES module import reads `C:\…` as a URL with the scheme `c:`. A bare
  package name a hook makes external would resolve from the temporary
  folder, so it is refused with the plugin's id, as is `packages:
  'external'`. Code in externals is outside
  the nondeterminism check, as `@celesta.studio/*` is.

### Editing by source position

The editor's preview builds with `jsxDev`, and picking and editing layers use
the JSX positions esbuild saw. A hook that rewrites the project's own `.tsx`
files can shift them. esbuild's metafile does not say which plugin supplied a
file's contents, so Celesta records it in the wrapper it already puts around
each hook plugin's `setup` (see "What a hook must not change"): the wrapper
wraps the `onLoad` callbacks the plugin registers and notes each path for
which one returned `contents` (for the `file` namespace only; virtual
modules have no file to edit). The CLI hands that set to the runtime
(`@celesta.studio/react/internal`) before it imports the bundle, and
`jsxDEV` records no position for an element written in such a file. The
source chain then skips those elements as it skips any without a position,
so picking a layer lands on the nearest element written in an untransformed
file (usually the call site in the entry), and prop overrides never match
inside a transformed file. The user guide says that hooks transforming the
project's own sources make the editor edit at the call site for those files.

### Reloading on files a hook reads

The ready message already lists `dependencies` (files `prepare()` read), which
the editor watches. The CLI adds the bundle's inputs outside the entry's
watched sources (from the metafile, and `watchFiles` and `watchDirs` from
`onResolve` and `onLoad` results), so editing a `.palette` file, or adding a
file to a folder a virtual module lists, reloads the preview.

### Declarations for the project

- `plugin.json` gains `"ambientTypes": "types/ambient.d.ts"` (name
  provisional): ambient declarations for what the plugin's hooks make
  importable. The file must sit in a folder below the plugin's folder (not
  the plugin's folder itself), which holds only declarations: `build.mts`
  checks the file with `tsc`, copies that folder's `.d.ts` files, names
  kept, to `types/` in the plugin directory, and the manifest lists
  `types/<file name>`. As for skills, a `types/` output that overlaps the
  source folder fails the run before anything is built, and `--skip-js`
  refuses a missing `types/<file name>`.
- **How it enters the program.** A project's `tsconfig.json` only extends
  `.celesta/tsconfig.json`, a template the editor re-copies when its stamp
  changes, and today only the `@celesta-plugin/*` path mapping reaches
  `.celesta/plugins/<id>/`, so an ambient file there is not read unless
  something references it. Instead:
  - The template (`stage-project-types.mjs`) ships an empty
    `node_modules/@types/celesta-plugins/index.d.ts` and lists it in
    `compilerOptions.types` (`['node', 'celesta-plugins']`). `types` is
    inherited through `extends` and does not depend on the project's own
    `include`/`files`.
  - `crates/react-bridge/src/project_types.rs` copies each ambient file into
    `.celesta/plugins/<id>/` and rewrites that `index.d.ts` with one
    `/// <reference path="…" />` per plugin, for **the plugins the project
    declares** (the same rule as for hooks), whether or not the entry imports
    the plugin. The stamp compares only the stamp file, so this per-project
    file does not trigger a re-copy, and a re-copy is followed by it as
    `install_plugin_types` is today.
  - The plugin list it uses includes the project's own plugin folders
    (`plugins.paths`); `installed_plugins()` leaves those out today, so the
    install path (`project_types.rs:203`) needs the project's plugins too.
    It must not fail on lock problems (a project declaring plugins it has
    not locked yet is normal), so it discovers with `find_in` over the
    project's folders rather than `find_for_project_reporting`.
- `scripts/typecheck-examples.mjs` and the sample plugin cover it.

### Types: `@celesta.studio/plugin-kit`

A new package, published to npm with Celesta's releases, unlike the other
`@celesta.studio/*` packages (it follows the npm scope `@celesta.studio`,
with plugin modules under `@celesta-plugin/<id>`):

- `definePlugin`, `PluginHooks`, `BundlerHook`, `BundlerContext`
- `BuildOptions` and the esbuild types a hook needs, re-exported from the
  esbuild version the CLI uses
- Staged into the project TypeScript support (`stage-project-types.mjs`) like
  the other `@celesta.studio/*` packages, so `build.mts` checks a hooks
  module against it today, but without the legacy `@celesta/plugin-kit`
  alias, a name that never existed.
- `esbuild` is a peer dependency, for its types (Celesta supplies
  `context.esbuild` at run time). The project TypeScript support stages the
  CLI's own esbuild declarations beside it.

### esbuild version

esbuild is 0.x and breaks in minor versions. Celesta raises esbuild's minor
version only in a Celesta minor release, so a plugin's `celesta` range (one
Celesta minor, as `build.mts` writes it) also pins esbuild's minor. Renovate
is configured to match. `context.esbuild.version` is there for a plugin that
wants to check.

### Building and shipping

- `build.mts` builds `hooks` into `js/hooks.mjs` (`.mjs`, so a surrounding
  `package.json`'s `"type"` cannot change how Node reads it), checked with
  `tsc` against the project TypeScript support, and the manifest gets
  `"hooks": "js/hooks.mjs"`. Unlike the component module, everything but
  Node's built-in modules is bundled into it (including
  `@celesta.studio/plugin-kit`, whose runtime part is `definePlugin` alone): the
  CLI imports it from the plugin directory, where no `node_modules` resolve.
- `plugin.json`'s allowed keys (`scripts/plugins/manifest.mts`) and the Rust
  manifest (`crates/plugin-host/src/manifest.rs`) gain `hooks` and
  `ambientTypes`, with the same path containment check as `module`.
- The allowance fingerprint (`crates/plugin-host/src/approval.rs`,
  `fingerprint`) includes both files, so a changed hooks module asks for
  allowance again.
- Registry packaging and publishing include the files wherever they list the
  module's.

### Trust

An allowed plugin's module already runs in the CLI's process, but only when an
entry imports it. Hooks run in every bundle of a project that declares the
plugin, before any of the entry's code, whether or not the entry imports the
plugin.

- The allow prompt (project, user-folder and added-folder plugins) says so for
  a plugin with hooks.
- Registry, locked and bundled plugins run without that prompt. The Plugins
  tab shows "runs code while bundling" on every plugin with hooks, whatever
  its source, as a muted line (it is a fact, not a problem); the allow
  prompt is where it stands out. Showing it on the registry's index and plugin page needs the
  registry format's `kind` to carry it; that is a follow-up issue, as the
  index is generated outside this repository.
- The user guide says the same.

### Editor speed

The preview rebundles on every change, so hooks run each time. The CLI times
each plugin's hook and the callbacks of the esbuild plugins it added (by
wrapping them), and reports to stderr, naming the plugin, when a plugin's
total exceeds a threshold. Caching and time limits are left until
measurements show a need.

### Errors and source maps

- A hook that throws or returns something that is not an object fails the
  bundle with `plugin <id>: bundler hook: <message>`.
- esbuild errors raised by a hook's esbuild plugin carry the plugin name
  esbuild gives them.
- Source maps stay inline (checked above). Tests confirm a scene error in the
  entry's own files still points at them with a hook plugin present.

### Waiting-plugin stand-ins

The stand-in sub-build (`STAND_IN_NAMESPACE`) only reads a waiting plugin's
exports. It uses the hooked options' `loader`, so a waiting plugin's module
importing a format another plugin adds still reads; it runs no hook plugins.

## Acceptance (from #961, with this design's additions)

- This spec in `docs/handoff/`.
- Hooks apply in the CLI bundle for the plugins the project declares; the
  editor, exports and MCP get the same hooks for the same project.
- Tests: `shared-runtime` resolution, source map error locations and the
  nondeterminism check are unchanged with a plugin that has hooks; a hook (or
  its esbuild plugin's `setup`) changing a protected option fails with its
  id; hooks run in dependency-then-id order; an undeclared plugin's hooks do
  not run; a `file` loader or a bare external is refused.
- A sample plugin in `examples/plugins/` whose entry imports its own file
  format, with ambient declarations a project's typecheck uses, and whose
  file edits reload the preview.
- User guide (en/ja) plugin chapter and the Agent Skill describe writing
  hooks and declarations, and what hooks mean for trust and source editing.
- Follow-up issues: generated per-project declarations; hooks in the
  registry's `kind`.

## Left to the builder

- The exact names of the `plugin.json` keys (`hooks` and `ambientTypes` are
  provisional).
- The slow-hook threshold.
- How the sample plugin's format is shaped.
- How the CLI learns the declared ids (reading `celesta.config.json` itself,
  as `readProjectPlugins` does, is the expected way).
