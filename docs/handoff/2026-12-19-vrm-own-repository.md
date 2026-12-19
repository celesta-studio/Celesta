# The VRM plugin moves to its own repository (2026-12-19)

The VRM plugin (`vrm`, `@celesta-plugin/vrm`) left this repository for
[celesta-studio/celesta-plugin-vrm](https://github.com/celesta-studio/celesta-plugin-vrm),
made from the content plugin template. `plugins/vrm` is gone; the plugin
there is the same code, as it was at 87e3beaa.

## The new repository

- The plugin's id there is `celesta-studio.vrm`, imported as
  `@celesta-plugin/celesta-studio.vrm`, under the `celesta-studio` publisher
  as `celesta-studio.mmd` is. The registry takes a dotless id such as `vrm`
  only from this repository (registry.celesta.studio's
  `src/routes/publish.ts`, `PUBLISH_REPOSITORY_ID`), so another repository
  could not publish `vrm`; a dotted id needs a Trusted Publishing
  registration of that repository and its `publish.yml` instead, which
  `celesta-studio.vrm` has. Released apart from Celesta under a new id, its
  versions start again at 0.1.0 (celesta-studio/celesta-plugin-vrm#11,
  tag `v0.1.0`); its `celesta` range (`>=0.12.1, <0.13.0`) says which
  Celesta versions it works with, so a project on Celesta 0.12.0 updates
  Celesta before it moves.
- `vrm` 0.12.1 stays in the registry, and projects whose `celesta.lock`
  names it keep working with Celesta 0.12, but it gets no new versions. A
  project moves with `celesta plugin remove vrm`, `celesta plugin add
  celesta-studio.vrm`, and the new import; the props are the same. The VRM
  page (`en`, `ja`) and the Celesta skill name the new id. The MCP server's
  `read_docs` no longer has a `vrm` topic: the plugin ships its own skill,
  which `read_docs` serves once the plugin is installed. `examples/delta` keeps `vrm` 0.12.0, which its film was made with.
- `Cargo.toml` is a workspace of its own. `celesta-plugin` and
  `celesta-composition` come from crates.io (0.12.1), and so do the tests'
  `celesta-plugin-host` and `celesta-gpu-renderer`.
- `<Vrm>` is type-checked and tested against the published
  `@celesta.studio/react` and `@celesta.studio/character`, and the plugin is
  built with `@celesta.studio/plugin-build` (`pnpm build`), as the template
  does.
- CI and `publish.yml` come from the template, with Linux and Windows arm64
  added: the five targets `plugin-release.yml` published it for. Windows
  links the C runtime statically (`+crt-static`), since
  `@celesta.studio/plugin-build` bundles no Visual C++ runtime DLLs, which
  `package-media-plugins.py` used to copy in.
- The macOS program is no longer signed with the Developer ID or notarized:
  `publish.yml` has no signing step, as the template has none.
- The VRM notes under `docs/handoff/` were copied there; they stay here as
  the record of the work done in this repository.
- The history of `plugins/vrm` was not carried over: the first commit there
  holds the files as they were here.

## What changed here

- `plugins/Cargo.toml`'s members, `plugins/Cargo.lock`, and
  `pnpm-lock.yaml` lose the plugin and its module package.
- `FOLLOWS_CELESTA` (`scripts/plugins/version.mts`) and `PLUGINS`
  (`scripts/package-media-plugins.py`) lose `vrm`, so `bump-version.mts`
  no longer bumps it and `plugin-release.yml` no longer publishes it.
- `plugin-release.yml`'s build job no longer builds the runtime, which only
  `vrm`'s module needed: no plugin with a process has a module now. It
  installs `@celesta.studio/plugin-build`'s dependencies alone, as
  `package-build.yml` does before `package-media-plugins.py`.
- `test-package.mjs` no longer checks that the app's Rust inventory leaves
  out `celesta-plugin-vrm`, which is no longer in the plugins workspace.
- The user guide's VRM page (`en` and `ja`), the Celesta skill's
  `references/vrm.md`, `HANDOFF.md`, and comments in the workflows and
  scripts point at the new repository.
- The scripts' tests no longer expect `plugins/vrm`; the input graph's
  `crates/project` (from `turbo.json`'s codegen) is checked on `code`
  instead.

- `examples/delta` still declares and imports `vrm`. `typecheck-examples.mjs`
  now takes a declared plugin that is neither first-party nor a sample from
  the archive the example's `celesta.lock` pins: it fetches it from the
  registry, refuses it unless its SHA-256 matches the lock, and unpacks its
  manifest and `.d.ts` files into `.celesta/plugins/<id>/`. The check needs
  the network for that example.
- `.gitignore` keeps `/plugins/vrm/` ignored, so an older checkout's sample
  models and `node_modules` there do not show up as untracked. Remove the
  folder (`rm -rf plugins/vrm`): `scripts/plugins/inputs.mts` takes every
  folder under `plugins/` for a plugin and stops at one with no
  `plugin.json`.
- `test_package_media_plugins.py` checks that no plugin with a process has a
  module, hooks, or ambient types, which the release build job, now without
  the runtime, could not build.

Test fixtures that use `vrm` as a plugin id (the registry format, the
editor's Plugins tab and notices, `celesta-plugin-host`) keep it: they
describe a registry plugin, which `vrm` still is.

## Left to do

- `bump-version.mts` no longer moves the plugin's `celesta` range
  (`>=0.12.1, <0.13.0`). That range also leaves out 0.13's pre-releases
  (`crates/plugin-host/src/manifest.rs`), so the plugin stops resolving at
  Celesta's first 0.13 alpha. Before that release, celesta-plugin-vrm needs
  a release whose range covers it, with its `celesta-*` crates and
  `@celesta.studio/*` packages raised to match. `vrm` itself stays at
  0.12.
- Publish `celesta-studio.vrm` before this note's rename reaches `main`:
  merge celesta-studio/celesta-plugin-vrm#11 and push `v0.1.0` there. The
  `celesta` skill is installed from `main`, so until then it would tell
  agents to run a `celesta plugin add celesta-studio.vrm` that fails.
- Deprecate `vrm` in the registry with `celesta-studio.vrm` as its
  replacement, as `docs/handoff/2026-11-14-plugin-registry-design.md`
  recommends for a renamed plugin, so projects still on `vrm` are told.

## Checks

- In the new repository: `cargo test` (370 unit tests, and the process,
  render, MToon, and sample tests), `cargo fmt --check`,
  `cargo clippy --all-targets --locked -- -D warnings`, `pnpm test`
  (24 tests), `pnpm build` (writes `dist/celesta-studio.vrm`), and
  `actionlint`.
- Here: `pnpm --dir scripts/plugins test`, whose `bump-version`, `inputs`,
  and `repository` tests pass but for those that run Cargo in the system
  temporary folder, which Cargo refuses in the sandbox the change was made
  in. The `build`, `npm`, and `publish-npm` tests, which need the runtime
  built (`pnpm run build:runtime`), were not run with it built; CI runs
  them.
- Here: `pnpm run typecheck:examples` with the runtime built (every example,
  `delta` with `vrm`'s declarations from the registry).
- Here: `scripts/test_package_media_plugins.py`, `test_publish_plugins.py`,
  and `test_package_macos.py`; the website's content test; and
  `cargo metadata` on `plugins/Cargo.toml`.
