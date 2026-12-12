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
  lottie. Their package names stay `@celesta.studio/<id>` for now.

Compositions import a plugin as `@celesta-plugin/<id>`. When no installed
(or waiting) plugin has that id, the CLI resolves the import to the package
it bundles, so `@celesta-plugin/code` and `@celesta-plugin/components` run
without installing anything. score, coeiroink, and sharevox are not bundled
and still need the plugin installed.

The old names keep working:

- `@celesta.studio/code`, `@celesta.studio/components` (and `@celesta/…`)
  resolve to the bundled package with a legacy-import warning that names
  `@celesta-plugin/<id>`; nothing needs installing.
- `@celesta.studio/voicevox`, `aivis-speech`, `lottie` keep their warning
  with the `celesta plugin add` command, as before.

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
  to the bundled package when no plugin has the id.
  `packages/cli/scripts/stage-project-types.mjs` stages the bundled plugin
  packages' types and adds `@celesta-plugin/*` and legacy-name `paths`.
- `scripts/plugins/build.mts` keeps every `@celesta-plugin/*` import
  external, so the components plugin no longer inlines other packages.
- The bundled first-party plugins are deliberately not listed in plugin
  manifests' `dependencies`: the host skips a plugin whose dependency is
  not installed, which would break the bundled fallback.
- Component-only release lists (`plugin-release.yml`,
  `scripts/package-media-plugins.py`) and `FOLLOWS_CELESTA` in
  `scripts/plugins/version.mts` now name code, components, score (externals
  do not follow the Celesta version).
- `packages/web`: `vite.config.ts` and `test/engine-worker.test.mts` alias
  the moved packages by both names; `tsconfig.worker.json` uses the
  repository root as `rootDir`.
- `skills/celesta/scripts/migrate-packages.mjs` rewrites
  `@celesta(.studio)/{code,components,score}` imports and dependencies to
  `@celesta-plugin/…`.
- Examples, templates, the en/ja user guide, skills, and the source-edit
  crate use the new names and paths.

## Checks

- `pnpm run build:runtime`: 19/19.
- Vitest: react 461, cli 216 (1 skipped), character 123, shapes 69, layout 6,
  transitions 30, debug 3, components 180, code 21, score 24, vrm 24,
  voicevox 42, lottie 25, coeiroink 36, sharevox 23, aivis-speech 16, web 157,
  scripts/plugins 436.
- `pnpm --filter @celesta.studio/web run build`.
- `python3 -m unittest scripts/test_package_media_plugins.py`.
- `node scripts/plugins/build.mts plugins/{components,code,score}`; the
  components bundle imports `@celesta.studio/{layout,shapes,…}` externally.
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
