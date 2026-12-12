# Plugin packages under plugins/ and externals/

## Specification

The packages under `packages/` are sorted into three groups:

- Core (`packages/<name>`, `@celesta.studio/<name>`): react, text,
  transitions, math, media-utils, shader, project, debug, character, shapes,
  layout, cli, exporter, plugin-kit, web, logos, website. Core depends only on
  core.
- First-party plugins kept in this repository (`plugins/<id>`, JS module in
  `plugins/<id>/js`, package `@celesta-plugin/<id>`): code, components, score,
  and the existing vrm (its JS package was `celesta-plugin-vrm-js`).
- Plugins on their way to their own repositories (`externals/<id>`, JS
  module in `externals/<id>/js`): voicevox, aivis-speech, coeiroink, sharevox,
  lottie. Their package names stay `@celesta.studio/<id>` for now. Until they
  move, they are still repository plugins: CI finds, tests, and builds them
  as it does plugins/, and `plugin-release.yml` publishes them at Celesta's
  version.

Compositions import a plugin as `@celesta-plugin/<id>`. When no installed or
waiting plugin has that id and the entry's project does not declare it, the
CLI resolves the import to the package it bundles: code, components,
voicevox, aivis-speech, and lottie run without installing anything. Only code
and components are documented as included (user guide, skills): the
externals' fallback lasts only until they move out. A
declared plugin that is not installed keeps the project's hint (such as one to
download it). score, coeiroink, and sharevox are not bundled and still need
the plugin installed.

The old names keep working:

- `@celesta.studio/code`, `@celesta.studio/components` (and `@celesta/…`)
  resolve to the bundled package with a legacy-import warning that names
  `@celesta-plugin/<id>`; nothing needs installing.
- `@celesta.studio/voicevox`, `aivis-speech`, `lottie` keep their warning
  with the `celesta plugin add` command, as before.
- Old names imported by an installed or waiting plugin's module are not
  reported: the module is not the project's to change.
- The web editor's old-name warning names the same import as the CLI's for
  code and components; it gives none for the externals' old names, which
  the CLI still warns about with `celesta plugin add`.

## Implementation

- Moves are `git mv`: `packages/<id>` → `plugins/<id>/js` or
  `externals/<id>/js`; the plugin folders of the externals moved from
  `plugins/<id>` to `externals/<id>`. New `plugins/components/plugin.json`.
  Every `plugin.json` with a module points at `js/src/index.ts`.
- `pnpm-workspace.yaml` adds `externals/*/js`.
- `packages/react/src/package-scope.ts`: `MOVED_TO_PLUGINS` gains
  components; `PLUGIN_NAMED` (code, components, score) lists the packages
  named `@celesta-plugin/<id>`; `runtimePackageName` maps a legacy name to
  that package; `packageOfPlugin` returns it for the web editor and the CLI.
- `packages/cli/src/cli.ts`: `bundledPlugin` resolves `@celesta-plugin/<id>`
  to the bundled package when no plugin has the id and the project does not
  declare it. Legacy imports are recorded only for files outside the
  installed and waiting plugins' folders, compared by real path (esbuild
  gives a module's own imports real paths).
- `packages/cli/scripts/stage-project-types.mjs` stages the bundled plugin
  packages' types and adds `paths`: `@celesta-plugin/*` falls back to
  `node_modules/@celesta-plugin/*`, each bundled external's
  `@celesta-plugin/<id>` to its `@celesta.studio/<id>` package, and the
  legacy names to the renamed packages.
- `scripts/plugins/inputs.mts` scans `plugins/` and `externals/`
  (`repositoryPlugins`, `pluginModulePackages`), so `affected.mts` and the
  CI Plugins job cover the externals, and `build.mts` again bundles
  `@celesta.studio/voicevox` into sharevox. `build.mts` keeps every
  `@celesta-plugin/*` import external, so the components plugin no longer
  inlines other packages.
- `scripts/package-media-plugins.py` finds a plugin under either folder
  (`plugin_folder`); `plugin-release.yml` checks both folders' versions.
- `scripts/stage-react-runtime.mjs` trims `@celesta-plugin/*` packages to
  their publish set as it does `@celesta.studio/*`.
- `scripts/typecheck-examples.mjs` builds declared plugins from either
  folder; `packages/website/scripts/check-examples.mjs` no longer stages
  code by its old package name.
- The bundled first-party plugins are deliberately not listed in plugin
  manifests' `dependencies`: the host skips a plugin whose dependency is
  not installed, which would break the bundled fallback.
- Component-only release lists (`plugin-release.yml`,
  `scripts/package-media-plugins.py`) and `FOLLOWS_CELESTA` in
  `scripts/plugins/version.mts` add components and keep the externals.
- `packages/web`: `vite.config.ts` and `test/engine-worker.test.mts` alias
  the moved packages by both names; `tsconfig.worker.json` uses the
  repository root as `rootDir`.
- `skills/celesta/scripts/migrate-packages.mjs` rewrites
  `@celesta(.studio)/{code,components,score}` imports and dependencies to
  `@celesta-plugin/…`.
- Examples, templates, the en/ja user guide, and skills use the new names
  and paths. The code guide (en/ja) says Celesta includes the plugin and the
  old name warns with the new import only; the sharevox and coeiroink guides
  build from `externals/<id>` into `externals/dist` (ignored by Git).
  `skills/celesta/SKILL.md` lists components with the registry plugins and
  says code and components run without `celesta plugin add`.
- Tests: `packages/cli/test/bundled-plugins.test.mts` (old names through the
  CLI, an installed or waiting plugin winning over the bundled copy, a
  declared plugin keeping the hint, plugin modules' old names not reported);
  `scripts/plugins/test/build.test.mts` (a repository plugin's
  `@celesta-plugin/<id>` stays an import).

## Checks

- `pnpm run build:runtime`: 19/19.
- Vitest: react 461, cli 222 (1 skipped), character 123, shapes 69, layout 6,
  transitions 30, debug 3, components 180, code 21, score 24, vrm 24,
  voicevox 42, lottie 25, coeiroink 36, sharevox 23, aivis-speech 16, web 157,
  scripts/plugins 442.
- `pnpm --filter @celesta.studio/web run build`.
- `python3 -m unittest scripts/test_package_media_plugins.py`.
- CI's "Typecheck templates and examples" step, and the website's
  `check:examples`.
- `node scripts/plugins/build.mts` for the five externals and components,
  code, score: the sharevox bundle no longer imports
  `@celesta.studio/voicevox`, and the components bundle imports
  `@celesta.studio/{layout,shapes,…}` externally.
- `node scripts/plugins/affected.mts` lists the externals with
  `externals/<id>` directories.
- The new fallback tests fail without their fixes (the `build.mts` guard
  checked the same way).
- `cargo test -p celesta-source-edit`: 232 passed.
- `examples/apex/film.tsx` loads through the CLI with no legacy imports;
  `examples/delta` stops at the missing `score` plugin, as on main.
- Not run: the full vrm plugin build and the Rust crates other than
  source-edit.

## Open points

- Core still depends on nothing outside core, but the CLI and web runtime
  bundle code, components, voicevox, aivis-speech, and lottie for the
  fallback. Dropping the fallback later means removing those dependencies.
- The externals still use `@celesta.studio/<id>` package names; they get
  their final names when they move to their own repositories.
