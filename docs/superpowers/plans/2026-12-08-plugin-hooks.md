# Plugin Hooks Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A plugin ships a hooks module whose `bundler` hook receives and returns the CLI's esbuild options, for the plugins a project declares, plus ambient declarations the project's TypeScript support includes.

**Architecture:** A new type package `@celesta.studio/plugin` defines the hooks. `scripts/plugins/build.mts` builds `hooks` to `js/hooks.mjs` and copies `ambientTypes`; both Rust and the CLI read the new manifest keys. The CLI picks the declared plugins, calls their `bundler` hooks in order before `esbuild.build`, checks what they changed, wraps the esbuild plugins they add, and prepends its own `shared-runtime` plugin. The editor shows which plugins have hooks, reloads on files a hook read, and installs the declared plugins' ambient declarations into `.celesta/`.

**Tech Stack:** TypeScript (CLI compiled to CommonJS, scripts run by Node ≥24 as `.mts`), esbuild 0.28, Vitest; Rust (serde, GPUI editor); Python unittest for packaging.

**Spec:** `docs/handoff/2026-12-08-plugin-hooks-design.md`

**Delivery:** four stacked PRs with `gh stack`, one per part below (Part 1: Tasks 1-3, Part 2: Tasks 4-7, Part 3: Tasks 8-9, Part 4: Tasks 10-11). Verify on the top layer only.

## Global Constraints

- Source manifest keys (`plugin.json`): `"hooks"` and `"ambientTypes"`, paths relative to the plugin's folder. Appended to `PLUGIN_SOURCE_KEYS` after `os`, in that order.
- Built manifest (`celesta-plugin.json`) values: `"hooks": "js/hooks.mjs"`, `"ambientTypes": "types/<file name of the source ambientTypes>"`; written right after `types`, in that order.
- `ambientTypes` must be in a folder below the plugin's folder (never the plugin's folder itself); that folder's `.d.ts` files are copied to `types/` with their names kept.
- Package: `@celesta.studio/plugin`, folder `packages/plugin`, version `0.11.0`, `private: true`, license `MIT OR Apache-2.0`, with `esbuild` `^0.28.0` as a **dependency** for now (so its declarations are staged; it becomes a peer dependency before an npm release). No legacy `@celesta/plugin` alias.
- "Inside a folder" checks compare real paths (fall back to `path.resolve` for a missing path) by whole path components, in TS and Rust alike.
- Error text: `plugin <id>: bundler hook: <message>`; protected change: `plugin <id>: bundler hook changed <option>, which Celesta needs`; from an esbuild plugin's setup: `plugin <id>: esbuild plugin <name> changed <option>, which Celesta needs`.
- Unknown hook warning (stderr): `plugin <id>: unknown hook <name> ignored`.
- Slow report (stderr): `plugin <id>: bundler hooks took <n> ms`, when the plugin's total (hook plus its esbuild plugins' callbacks) is ≥ 250 ms.
- Hook order: a plugin's manifest `dependencies` first, then plugin id in code-unit order (`a < b`, no locale).
- Editor copy: Plugins tab line `Runs code while bundling.`; allow prompt note `Runs code while bundling, in every project that declares it.`
- JS/TS tests are Vitest in TypeScript; Rust tests stay in Rust. Never amend commits. User guide changes go into both `content/en/` and `content/ja/`.
- CLI tests run against the built CLI: after changing `packages/cli/src` or a package it depends on, run `pnpm run build:runtime` before the tests.

## Review Focus

1. **A hook that mutates `options` in place and returns it.** The protected-option check must compare against a snapshot taken before the call, not the object it handed over (test in Task 5).
2. **A hook's esbuild plugin that claims `react` or `@celesta.studio/*` in `onResolve`.** `shared-runtime` must still win, so the entry renders with the CLI's React (test in Task 5).
3. **Plugins whose manifests depend on each other in a cycle** (edited by hand after the build refused it). Ordering must terminate and fall back to id order (test in Task 4).
4. **A `celesta.config.json` that is not JSON, or has `plugins.paths` entries that leave the project.** No hooks run and the bundle proceeds as without hooks; no crash (test in Task 4).
5. **Windows-style manifest paths** (`js\\hooks.mjs`) and the hooks import on Windows. The CLI imports via `pathToFileURL`, never a bare path (test in Task 4).

---

## Part 1: package, manifests, build

### Task 1: `@celesta.studio/plugin`

**Files:**
- Create: `packages/plugin/{package.json,tsconfig.json,vitest.config.mjs,.gitignore,src/index.ts,test/index.test.mts,test/tsconfig.json}` (copy `packages/math`'s shape)
- Modify: `packages/cli/package.json` (dependency `"@celesta.studio/plugin": "workspace:*"`), `HANDOFF.md` package table (`:211`, `:223`)

**Interfaces:**
- Produces (from `src/index.ts`):
  ```ts
  import type * as esbuild from 'esbuild';
  export type BuildOptions = esbuild.BuildOptions;
  export interface BundlerContext {
    entry: string;            // absolute entry path
    projectRoot: string;      // folder with celesta.config.json
    pluginDirectory: string;  // the plugin's own directory
    sourceLocations: boolean; // --source-locations
    esbuild: typeof esbuild;  // the CLI's esbuild module
  }
  export type BundlerHook = (options: BuildOptions, context: BundlerContext) => BuildOptions | Promise<BuildOptions>;
  export interface PluginHooks { bundler?: BundlerHook }
  export function definePlugin<T extends PluginHooks>(hooks: T): T;
  export const KNOWN_HOOKS: readonly ['bundler'];
  ```

- [ ] **Step 1: Write the failing tests** in `test/index.test.mts`: `definePlugin returns its argument` (`expect(definePlugin(hooks)).toBe(hooks)`); `KNOWN_HOOKS lists bundler` (`toEqual(['bundler'])`); `a bundler hook receives BuildOptions` with `expectTypeOf<Parameters<BundlerHook>[0]>().toEqualTypeOf<BuildOptions>()`.
- [ ] **Step 2: Run** `pnpm install && pnpm --dir packages/plugin test`. Expected: FAIL (module not found).
- [ ] **Step 3: Implement** `src/index.ts` with the interfaces above; `definePlugin` returns its argument.
- [ ] **Step 4: Run** `pnpm --dir packages/plugin test`. Expected: PASS.
- [ ] **Step 5: Staging.** In `packages/cli/scripts/stage-project-types.mjs`, leave `@celesta.studio/plugin` out of the legacy `@celesta/*` alias entries. Run `pnpm run build:runtime`, then confirm `packages/cli/dist/project-types/node_modules/@celesta.studio/plugin/dist/index.d.ts` and `.../node_modules/esbuild/lib/main.d.ts` exist, `dist/project-types/tsconfig.json` maps `@celesta.studio/plugin`, and has no `@celesta/plugin` key.
- [ ] **Step 6: Commit** `Add @celesta.studio/plugin with the bundler hook types (#961)`.

### Task 2: Build scripts learn `hooks` and `ambientTypes`

**Files:**
- Modify: `scripts/plugins/manifest.mts` (`PluginSource`, `PluginManifest`, `PLUGIN_SOURCE_KEYS`, `checkPluginSource` 189-191, `pluginManifest` 414)
- Modify: `scripts/plugins/build.mts` (header comment 1-51, usage, pre-check 282-293, precondition 299-304, main loop 465)
- Modify: `scripts/package-media-plugins.py:327`
- Test: `scripts/plugins/test/manifest.test.mts`, `scripts/plugins/test/build.test.mts`, `scripts/test_package_media_plugins.py`

**Interfaces:**
- Consumes: `@celesta.studio/plugin` staged into `packages/cli/dist/project-types` (Task 1).
- Produces: built plugin directories with `js/hooks.mjs` and `types/<name>.d.ts` (the `.d.ts` files of the ambient file's folder, names kept), and manifest keys per Global Constraints.

- [ ] **Step 1: Write failing manifest tests:** `accepts a plugin with hooks and nothing else` (no throw for `{id, version, hooks}`); "refuses a plugin with nothing to build" now expects `it has neither a module, hooks, nor a cargoPackage to build`; `writes hooks and ambientTypes after types` (`Object.keys` order `…, 'module', 'types', 'hooks', 'ambientTypes', …` and values `js/hooks.mjs`, `types/ambient.d.ts` for source `types/ambient.d.ts`); `refuses ambientTypes in the plugin's own folder` (`ambient.d.ts` throws); the key-list message test still passes with the two keys appended after `os`.
- [ ] **Step 2: Run** `pnpm --dir scripts/plugins exec vitest run test/manifest.test.mts`. Expected: FAIL on the new tests.
- [ ] **Step 3: Implement** in `manifest.mts`: `hooks?: string; ambientTypes?: string` on `PluginSource`; `hooks?: 'js/hooks.mjs'; ambientTypes?: 'types/index.d.ts'` on `PluginManifest`; `checkPluginSource` counts `hooks` as something to build (message above); `pluginManifest` writes the two keys after `types` when present.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Write failing build tests** in the real-build describe block (pattern of `build.mts with a module that depends on another plugin`, 60 s timeout): `builds hooks into js/hooks.mjs that Node imports` (import the file; `typeof mod.default.bundler === 'function'`); `bundles the hooks module's npm imports` (hooks imports a local helper file and `@celesta.studio/plugin`; the output has no bare imports other than `node:`); `keeps js/hooks.mjs when the module is built too`; `fails on a type error in hooks`; `builds a plugin with hooks only` (no project-types skip); `copies the ambientTypes folder's .d.ts files to types/ with their names`; `fails on a type error in ambientTypes`; `fails before building when the output types/ overlaps the ambientTypes folder` (`--out` chosen so they overlap); and in the `--skip-js` describe: `refuses --skip-js when js/hooks.mjs is missing`, `refuses --skip-js when the ambientTypes file is missing`, `refuses --skip-js for a hooks-only plugin built for another range`.
- [ ] **Step 6: Run** `pnpm run build:runtime && pnpm --dir scripts/plugins exec vitest run test/build.test.mts`. Expected: FAIL on the new tests.
- [ ] **Step 7: Implement** in `build.mts`: `buildHooks(source, out, hooks)` runs after `buildModule`: typecheck with `tsc --noEmit` through a tsconfig extending the project TypeScript support (`files: [entry]`, not `emitDeclarations`), then esbuild `bundle: true, format: 'esm', platform: 'node', outfile: js/hooks.mjs`, keeping only Node built-ins external; `copyAmbientTypes(source, out, ambientTypes)` typechecks the file the same way, then replaces `out/types` with the `.d.ts` files of its folder (not recursive, names kept). The overlap check runs in the pre-check loop beside the skills one (`build.mts:273-279`). The project-types precondition and the `--skip-js` checks (files present, same `celesta` range) consider `hooks` and `ambientTypes`, not only `module`. Update the header comment and usage.
- [ ] **Step 8: Run** step 6's command, then `pnpm --dir scripts/plugins test`. Expected: PASS.
- [ ] **Step 9: Packaging.** Write `test_a_component_plugin_with_hooks_only_is_one_archive` (namelist `["celesta-plugin.json","js/hooks.mjs"]`); change `package_component`'s gate to raise only when `"executable" in manifest` or neither `module` nor `hooks` is; run `python3 -B -m unittest scripts/test_package_media_plugins.py`. Expected: PASS.
- [ ] **Step 10: Commit** `Build plugin hooks and ambient declarations (#961)`.

### Task 3: Rust manifest, discovery and allowance

**Files:**
- Modify: `crates/plugin-host/src/manifest.rs` (`Manifest` 88-146, `invalid_reason` 756-760, `PluginEntry` accessors 419-453, test `the_repositorys_plugins_pass_the_manifest_checks` 2242-2245)
- Modify: `crates/plugin-host/src/approval.rs` (`fingerprint` 40-45, `PendingPlugin::new` 136-140)
- Modify: every `Manifest { .. }` literal (manifest.rs 1715, 2680, 2703; host.rs 796, 1031; react-bridge project_types.rs 300; gpu-renderer tests/plugin.rs 688; editor plugins_tab_model.rs 919, plugins.rs 936, 1161, plugin_page/model.rs 795, registry/notices.rs 480)

**Interfaces:**
- Produces: `Manifest.hooks: Option<String>`, `Manifest.ambient_types: Option<String>` (`#[serde(default)]`, JSON `hooks` / `ambientTypes`); `PluginEntry::hooks(&self) -> Option<PathBuf>`, `PluginEntry::ambient_types(&self) -> Option<PathBuf>` (via `self.file`).

- [ ] **Step 1: Write failing tests:** extend `skips_manifests_that_reach_outside_their_directory` and `manifest_paths_ending_in_a_junk_name_are_refused` with `hooks` and `ambientTypes` cases (update the expected counts); `manifest_paths_use_this_platforms_separator` covers `hooks()`/`ambient_types()` with `js\\hooks.mjs`; `fingerprints_change_with_the_files` changes `js/hooks.mjs` and `types/index.d.ts` and expects new fingerprints; `a_marked_file_is_from_the_internet` marks only `js/hooks.mjs`.
- [ ] **Step 2: Run** `cargo nextest run -p celesta-plugin-host`. Expected: FAIL (fields missing; compile errors count).
- [ ] **Step 3: Implement** the fields, accessors, the two `.chain(..)` additions in `invalid_reason`, `fingerprint` and `PendingPlugin::new`, and `hooks: None, ambient_types: None` in every literal. The repository test maps `hooks` to `js/hooks.mjs` and `ambientTypes` to `types/index.d.ts`.
- [ ] **Step 4: Run** `cargo nextest run -p celesta-plugin-host -p celesta-react-bridge -p celesta-editor -p celesta-gpu-renderer` and `cargo clippy --workspace --all-targets --features runtime-tests -- -D warnings`. Expected: PASS.
- [ ] **Step 5: Commit** `Read plugin hooks and ambient declarations from manifests (#961)`.

## Part 2: the CLI

### Task 4: Find the plugins whose hooks run

**Files:**
- Modify: `packages/cli/src/plugins.ts` (`Manifest`, `FoundPlugin`, `readManifest` 99-120, `ProjectPlugins`, `readProjectPlugins` 189-219)
- Test: `packages/cli/test/plugins.test.mts` (update the `deepEqual`s at 341-354), new `packages/cli/test/hook-plugins.test.mts`

**Interfaces:**
- Produces:
  - `FoundPlugin` gains `hooks?: string` (absolute path) and `dependencies: string[]` (ids from the manifest, valid ids only).
  - `ProjectPlugins` gains `paths: string[]` (absolute folders from `plugins.paths` that are contained relative paths; others dropped).
  - `export function hookPlugins(plugins: Plugins, project: ProjectPlugins | undefined): FoundPlugin[]`: the found plugins with `hooks` that are declared (id in `project.declared`, or directory inside one of `project.paths`) or a transitive dependency of one, ordered dependencies-first then by id; `[]` without a project.
  - `export function waitingHookPlugins(waiting: Plugins, project: ProjectPlugins | undefined): FoundPlugin[]`: the same selection over the waiting plugins, for error hints.
  - `export function undeclaredRunHints(plugins: Plugins, waiting: Plugins, project: ProjectPlugins | undefined): string[]`: for each declared id found in neither set, `projectHint`'s message; for each waiting declared plugin with hooks, `plugin <id> has bundler hooks but waits for approval`.

- [ ] **Step 1: Write failing tests** in `hook-plugins.test.mts` (fixtures with `writeManifest`): `reads hooks and dependencies from the manifest`; `a plugin with hooks and no module is found`; `rejects a hooks path that leaves the plugin`; `reads a backslash hooks path`; `selects declared plugins and their dependencies`; `selects plugins in a plugins.paths folder`; `selects a plugins.paths plugin reached through a symbolic link or /var vs /private/var`; `does not take plugins-extra/ for plugins/`; `leaves out plugins the project does not declare`; `selects none without a project`; `orders dependencies first, then by id`; `ends a dependency cycle in id order`; `a config that is not JSON selects none`; `drops plugins.paths entries outside the project`; `hints at a declared plugin that is missing`; `hints at a waiting declared plugin with hooks`.
- [ ] **Step 2: Run** `pnpm run build:runtime && pnpm --dir packages/cli exec vitest run test/hook-plugins.test.mts`. Expected: FAIL.
- [ ] **Step 3: Implement** the interfaces. `readManifest` (`plugins.ts:108`) returns early when `module` is absent today; restructure it so `module`, `hooks` and `dependencies` are each read when present, `hooks` with the same containment and `staysInside` checks as `module`.
- [ ] **Step 4: Run** step 2's command and `pnpm --dir packages/cli exec vitest run test/plugins.test.mts`. Expected: PASS.
- [ ] **Step 5: Commit** `Find the plugins whose hooks a project's bundle runs (#961)`.

### Task 5: Run `bundler` hooks in the CLI bundle

**Files:**
- Create: `packages/cli/src/hooks.ts`
- Modify: `packages/cli/src/cli.ts` (`loadEntry` 667-791: options built before the plugin, lookups moved before `esbuild.build`, stand-in sub-build `loader`)
- Test: new `packages/cli/test/bundler-hooks.test.mts`

**Interfaces:**
- Consumes: `hookPlugins`, `waitingHookPlugins`, `readProjectPlugins`, `findPlugins` (Task 4); `PluginHooks`, `BundlerContext`, `KNOWN_HOOKS` (Task 1, type and value imports).
- Produces:
  ```ts
  export interface HookResult {
    options: BuildOptions;
    /** Absolute real paths, `file` namespace only, whose contents an onLoad of a hook's esbuild plugin returned. */
    transformed: Set<string>;
    /** Absolute paths from watchFiles and watchDirs of onResolve and onLoad results. */
    watched: Set<string>;
  }
  export async function applyBundlerHooks(
    options: BuildOptions, plugins: FoundPlugin[],
    context: Omit<BundlerContext, 'pluginDirectory'>,
  ): Promise<HookResult>;
  /** The first protected option that differs, by name (`define['import.meta.dirname']` style), or undefined. */
  export function changedProtectedOption(before: BuildOptions, after: BuildOptions): string | undefined;
  /** Why the options cannot be bundled by the CLI (`file`/`copy` loader, bare external, `packages: 'external'`), or undefined. */
  export function unsupportedOutput(options: BuildOptions): string | undefined;
  ```
- Checked after each hook **and** after each wrapped esbuild plugin's `setup`: `changedProtectedOption` and `unsupportedOutput`. The `onLoad` wrapper refuses a result whose `loader` is `file` or `copy`. After `esbuild.build`, `outputFiles.length` must be 1.
- Protected options are exactly the spec's list ("What a hook must not change"), compared with a JSON snapshot of those options taken before each call; `plugins` is only checked to still be an array.
- If #960 has merged by then, Celesta's `require` banner is joined in front of the hooks' `banner.js` after the last hook.
- Externals allowed: Node built-ins (`node:` prefix or `module.builtinModules`), absolute paths, `file:` URLs.

- [ ] **Step 1: Write failing unit tests** (call `applyBundlerHooks` directly with hooks `.mjs` written to temp plugin dirs): `calls hooks in the given order, each with the previous result`; `passes the context with the plugin's directory and the CLI's esbuild`; `a hook that throws fails with plugin <id>: bundler hook: <message>`; `a hook that returns a non-object fails`; `a hook that changes format fails naming format`; `a hook that mutates options in place and changes format fails`; `a hook that changes define['import.meta.dirname'] fails`; `a hook may add defines, loaders, banner and plugins`; `an esbuild plugin whose setup changes initialOptions.jsxImportSource fails naming the esbuild plugin`; `records files an onLoad of a hook's plugin returned contents for`; `does not record a virtual module's path`; `records watchFiles and watchDirs from onResolve and onLoad`; `warns about an unknown hook`; `reports a slow plugin` (hook sleeping 300 ms); `refuses a file loader`; `refuses a bare external but accepts node: and absolute ones`; `refuses packages: external`; `refuses an external a setup adds to initialOptions`; `refuses an onLoad result with loader file`.
- [ ] **Step 2: Write failing integration tests** (spawn the built CLI, entry inside a temp project declaring fixture plugins, pattern of `plugins.test.mts` `run`/`project`): `a declared plugin's loader lets the entry import its format`; `an undeclared plugin's hooks do not run`; `hooks run in dependency-then-id order` (two plugins append to `banner.js`; the entry exports what they set); `a hook's onResolve for react does not replace the runtime's React` (`<Flag>`-style render succeeds); `a scene error still points at the entry's line with a hook plugin present` (reuse `examples/with-scene-error.tsx` assertion `at Broken (<entry>:40:`); `nondeterministic calls are still reported with a hook plugin present`; `a waiting declared plugin with hooks is named when the bundle fails` (error contains `plugin <id> has bundler hooks but waits for approval`); `a missing declared plugin is named with the install hint when the bundle fails`.
- [ ] **Step 3: Run** `pnpm run build:runtime && pnpm --dir packages/cli exec vitest run test/bundler-hooks.test.mts`. Expected: FAIL.
- [ ] **Step 4: Implement** `hooks.ts` and wire `loadEntry`: build the options without `plugins`; find plugins, waiting plugins and the project before the build; `applyBundlerHooks`; `unsupportedOutput`; then `plugins: [sharedRuntime, ...result.options.plugins]` and `metafile: true`; the stand-in sub-build uses `result.options.loader`. On a failed build, append `undeclaredRunHints`. Wrapping: each esbuild plugin a hook added gets a `setup` wrapper that snapshots, runs the original, checks `initialOptions`, and wraps its `onResolve`/`onLoad` callbacks for timing and (for `onLoad`) recording `contents` paths and `watchFiles`.
- [ ] **Step 5: Run** step 3's command and `pnpm --dir packages/cli test`. Expected: PASS.
- [ ] **Step 6: Commit** `Run plugins' bundler hooks in the CLI bundle (#961)`.

### Task 6: No source positions from transformed files

**Files:**
- Modify: `packages/react/src/jsx-dev-runtime.ts` (top of `jsxDEV` 121-129), `packages/react/src/internal.ts` (export, near 104-105)
- Modify: `packages/cli/src/cli.ts` (call before `import(bundleUrl)` at 807)
- Test: `packages/react/test/` (the file covering `jsxDEV`), `packages/cli/test/layer-source.test.mts`

**Interfaces:**
- Consumes: `HookResult.transformed` (Task 5).
- Produces: `export function setUnusableSourceFile(test: ((fileName: string) => boolean) | undefined): void` from `@celesta.studio/react/internal`. `jsxDEV` treats `source` as absent when `test(source.fileName)` is true.

- [ ] **Step 1: Write failing tests:** react: `jsxDEV records no position for a file the test rejects` (`sourceOfProps(element.props)` is undefined) and `clearing the test records positions again`; cli: `a layer from a file a hook transformed points at its call site in the entry` (a hook plugin's `onLoad` serves `title.tsx` with a comment line prepended; `layerSource` chain's first entry is `entry.tsx`), run under a `realpath`'d tmpdir and a non-realpath'd one.
- [ ] **Step 2: Run** `pnpm --dir packages/react exec vitest run <that file>` and `pnpm run build:runtime && pnpm --dir packages/cli exec vitest run test/layer-source.test.mts`. Expected: FAIL.
- [ ] **Step 3: Implement** the setter; the CLI passes a test that resolves `fileName` against the entry directory and compares real paths with `transformed`, only when `transformed` is non-empty. The test memoizes its answer per `fileName` (a `Map`), so `realpathSync` runs once per file, never per element or frame; a path that does not resolve is not transformed.
- [ ] **Step 4: Run** step 2's commands. Expected: PASS.
- [ ] **Step 5: Commit** `Leave out source positions from files a plugin hook transformed (#961)`.

### Task 7: Report files a hook read

**Files:**
- Modify: `packages/cli/src/cli.ts` (after the build, before the ready message at 373)
- Test: `packages/cli/test/bundler-hooks.test.mts`

**Interfaces:**
- Consumes: the build's metafile, `HookResult.watched` (Task 5); `trackPrepareDependency` from `@celesta.studio/react/internal` (it handles folders too).
- Produces: ready message `dependencies` also listing each metafile input in the `file` namespace and each `watched` path that is under the project root (or the entry's folder without a project), not under `node_modules`, and that the editor's source walker would not watch (outside the entry's folder, or an extension other than tsx, ts, mts, cts, jsx, js, mjs, cjs, json, css, wgsl, srt, vtt).

- [ ] **Step 1: Write failing tests:** `the ready message lists a .palette file a hook's loader read`; `it does not list the entry's own .tsx files`; `it lists watchFiles an onLoad returned`; `it lists a folder an onResolve returned in watchDirs`.
- [ ] **Step 2: Run** `pnpm run build:runtime && pnpm --dir packages/cli exec vitest run test/bundler-hooks.test.mts`. Expected: FAIL.
- [ ] **Step 3: Implement** with `trackPrepareDependency(absolutePath)` per file.
- [ ] **Step 4: Run** step 2's command. Expected: PASS.
- [ ] **Step 5: Commit** `Reload the preview when a file a plugin hook read changes (#961)`.

## Part 3: the editor and project types

### Task 8: Show which plugins have hooks

**Files:**
- Modify: `crates/editor/src/plugins_tab_model.rs` (`TabRow` 57-78 and the row builders), `crates/editor/src/plugins_panel.rs` (`tab_row` 441-455), `crates/editor/src/plugins.rs` (`ask_to_allow` notes 775-781)
- Test: `plugins_tab_model.rs` tests

**Interfaces:**
- Consumes: `Manifest.hooks` (Task 3).
- Produces: `TabRow.bundles: bool`, true when the row's local entry has `hooks`.

- [ ] **Step 1: Write failing tests:** `a row for a plugin with hooks says it bundles` for a by-hand row and a locked row with a local entry; `a row without hooks does not`.
- [ ] **Step 2: Run** `cargo nextest run -p celesta-editor`. Expected: FAIL.
- [ ] **Step 3: Implement** the field, the panel line in the muted colour of the `needed_by` line (not the danger colour of "Downloaded from the internet."), and the allow-prompt note beside the other notes, with the exact copy from Global Constraints.
- [ ] **Step 4: Run** step 2's command and clippy. Expected: PASS.
- [ ] **Step 5: Commit** `Show which plugins run code while bundling (#961)`.

### Task 9: Ambient declarations in `.celesta/`

**Files:**
- Modify: `packages/cli/scripts/stage-project-types.mjs` (types `['node', 'celesta-plugins']`, empty `node_modules/@types/celesta-plugins/index.d.ts` containing `export {};`)
- Modify: `crates/plugin-host/src/project.rs` (new helper), `crates/plugin-host/src/lib.rs` (re-export)
- Modify: `crates/react-bridge/src/project_types.rs` (`install_plugin_types` 136-157, `installed_plugins` 126-129)
- Modify: `scripts/typecheck-examples.mjs`
- Test: `project.rs` tests, `project_types.rs` tests

**Interfaces:**
- Produces: `pub fn declared_plugin_ids(root: &Path, plugins: &[PluginEntry]) -> BTreeSet<String>` in plugin-host: lenient keys of `plugins.dependencies`, ids of `plugins` whose directory is inside a contained `plugins.paths` folder, closed over `manifest.dependencies` of `plugins`; empty for a missing or unreadable config.
- `install_plugin_types(target, plugins)` keeps its signature (the project root is `target.parent()`), copies each plugin's `types` as today (no longer skipping a plugin without `types` for the ambient part), copies the `.d.ts` files of each **declared** plugin's `ambient_types()` folder to `plugins/<id>/ambient/`, and rewrites `node_modules/@types/celesta-plugins/index.d.ts` with `/// <reference path="../../../plugins/<id>/ambient/<file name>" />` per declared plugin in id order (`export {};` when none).
- `installed_plugins(root: &Path)`: `InstalledPlugins::find_in(&[], &project_paths, &settings, &registry)` (manifest.rs:1454) with `project_paths` from `listed_project_plugin_paths(root)` (existing folders; an error gives none) and a registry context for the project, taking `plugins` and `waiting` as today. Never `find_for_project_reporting`, which fails on an unlocked project.
- `declared_plugin_ids` compares real paths by whole components (Global Constraints).

- [ ] **Step 1: Write failing tests:** plugin-host `declared_plugin_ids_reads_dependencies_paths_and_their_dependencies`, `declared_plugin_ids_is_lenient_about_bad_entries`, `declared_plugin_ids_is_empty_without_a_config`, `declared_plugin_ids_matches_paths_through_symbolic_links`, `declared_plugin_ids_does_not_take_a_sibling_folder_with_the_same_prefix`; react-bridge `installs_ambient_declarations_of_declared_plugins_only`, `a_plugin_with_ambient_types_and_no_module_is_installed`, `the_reference_file_is_rewritten_when_a_plugin_is_removed`, `set_up_works_for_a_project_that_declares_plugins_it_has_not_locked`, `set_up_includes_plugins_from_plugins_paths`.
- [ ] **Step 2: Run** `cargo nextest run -p celesta-plugin-host -p celesta-react-bridge`. Expected: FAIL.
- [ ] **Step 3: Implement** the helper, `install_plugin_types` and the template change; teach `typecheck-examples.mjs` to copy declared plugins' (including `plugins.paths` samples') ambient folders and write the reference file the same way.
- [ ] **Step 4: Run** step 2's command, `pnpm run build:runtime`, `pnpm run typecheck:examples`, and clippy. Expected: PASS.
- [ ] **Step 5: Commit** `Give a project the ambient declarations of the plugins it declares (#961)`.

## Part 4: sample and docs

### Task 10: Sample plugin `examples/plugins/palette`

**Files:**
- Create: `examples/plugins/palette/{plugin.json,README.md,demo.tsx,js/hooks.ts,types/ambient.d.ts}`
- Modify: `examples/plugins/README.md` (table row, build line), `crates/plugin-host/src/manifest.rs` repository test if it needs the sample's paths
- Test: `packages/cli/test/bundler-hooks.test.mts` (builds the sample with `build.mts` in `beforeAll`)

**Interfaces:**
- `plugin.json`: `{"id": "palette", "version": "0.1.0", "hooks": "js/hooks.ts", "ambientTypes": "types/ambient.d.ts"}` (hooks only).
- Typecheck coverage: `typecheck-examples.mjs` only checks `examples/<name>` projects, so the end-to-end ambient flow is tested by a Vitest test that runs real `tsc`.
- Format: a `.palette` file is lines `name #rrggbb`; blank lines and lines starting with `#` followed by a space are comments. Importing one gives `Readonly<Record<string, string>>`.
- `types/ambient.d.ts`: `declare module '*.palette' { const colors: Readonly<Record<string, string>>; export default colors; }`.

- [ ] **Step 1: Write failing tests:** `the palette sample lets an entry import a .palette file` (renders a rect whose color is the file's); `a malformed .palette line fails the bundle naming the file and line`; `editing the .palette file is listed in dependencies`; and in `scripts/plugins/test/build.test.mts` (real-build group) `a project declaring the palette sample typechecks its .palette import` (build the sample, lay out `.celesta/` from `packages/cli/dist/project-types` plus the sample's `types/` and the `@types/celesta-plugins` reference file as Task 9 writes them, run `tsc --noEmit` on a project importing `./brand.palette`, expect exit 0; the same with `colors.missing.toUpperCase()` on a `number` assignment expects a type error).
- [ ] **Step 2: Run** `pnpm run build:runtime && pnpm --dir packages/cli exec vitest run test/bundler-hooks.test.mts`. Expected: FAIL.
- [ ] **Step 3: Implement** the sample: `js/hooks.ts` adds an esbuild plugin with `onLoad({ filter: /\.palette$/ })` returning `export default Object.freeze({...})` and `loader: 'js'`; `demo.tsx` imports `./brand.palette` (add the file).
- [ ] **Step 4: Run** step 2's command, `pnpm --dir scripts/plugins test` (repository check of `plugin.json`) and `cargo nextest run -p celesta-plugin-host`. Expected: PASS.
- [ ] **Step 5: Commit** `Add a sample plugin that imports its own file format (#961)`.

### Task 11: Docs, Renovate, handoff

**Files:**
- Modify: `packages/website/content/{en,ja}/docs/06-(more)/05-(plugins)/05-plugin-development.md` (new section "Hooks" after "Plugin parts and the manifest"), `.../01-plugins.md` ("Trust and approval")
- Modify: `skills/celesta/references/plugins.md` ("Authoring a content plugin", Contents)
- Modify: `renovate.json`, two packageRules: one with `matchPackageNames: ["esbuild", "esbuild-wasm"]`, `groupName: "esbuild"` for every update; one with the same names, `matchUpdateTypes: ["minor"]`, `dependencyDashboardApproval: true`, and a `description` saying minor bumps ship only in a Celesta minor release
- Create: `docs/handoff/2026-12-08-plugin-hooks.md` (what was implemented, checks run, the follow-ups)

- [ ] **Step 1: Write** the guide section (en and ja): the hooks module, `definePlugin`, the `bundler` hook with an example, which plugins' hooks run, the protected options, inline-only assets and allowed externals, `ambientTypes`, source editing at the call site for transformed files, esbuild version policy. Trust section: hooks run in every bundle of a project that declares the plugin.
- [ ] **Step 2: Run** `pnpm --dir packages/website test`. Expected: PASS (en/ja parity).
- [ ] **Step 3: Write** the skill bullet, the Renovate rule and the handoff note.
- [ ] **Step 4: Draft the two follow-up issues** (generated per-project declarations; hooks in the registry's `kind`) in the handoff note; create them on GitHub only after the user confirms.
- [ ] **Step 5: Final checks on the top layer:** `pnpm run test:runtime`, `pnpm --dir scripts/plugins test`, `pnpm run typecheck:examples`, `cargo nextest run --workspace --features runtime-tests`, `cargo clippy --workspace --all-targets --features runtime-tests -- -D warnings`, `cargo fmt --all -- --check`, the Python unittest command. Expected: all PASS.
- [ ] **Step 6: Commit** `Document plugin hooks (#961)`.
