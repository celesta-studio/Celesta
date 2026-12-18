# The VRM plugin moves to its own repository (2026-12-19)

The VRM plugin (`vrm`, `@celesta-plugin/vrm`) left this repository for
[celesta-studio/celesta-plugin-vrm](https://github.com/celesta-studio/celesta-plugin-vrm),
made from the content plugin template. `plugins/vrm` is gone; the plugin
there is the same code, as it was at 87e3beaa.

## The new repository

- The plugin keeps its id (`vrm`), its version (0.12.1), and its `celesta`
  range (`>=0.12.1, <0.13.0`), so projects whose `celesta.lock` names it
  need no change. Its next release is a version of its own (0.12.2 or
  later): 0.12.1 is already in the registry.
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

Test fixtures that use `vrm` as a plugin id (the registry format, the
editor's Plugins tab and notices, `celesta-plugin-host`) keep it: they
describe a registry plugin, which `vrm` still is.

## Left to do

- The registry allows `celesta-studio/Celesta`'s `plugin-release.yml` to
  publish first-party plugins. It must also allow
  `celesta-studio/celesta-plugin-vrm`'s `.github/workflows/publish.yml`
  (`@refs/tags/v*`) to publish `vrm` before the new repository can release.

## Checks

- In the new repository: `cargo test` (370 unit tests, and the process,
  render, MToon, and sample tests), `cargo fmt --check`,
  `cargo clippy --all-targets --locked -- -D warnings`, `pnpm test`
  (24 tests), `pnpm build` (writes `dist/vrm` with the manifest above), and
  `actionlint`.
- Here: `pnpm --dir scripts/plugins test`, whose `bump-version`, `inputs`,
  and `repository` tests pass but for those that run Cargo in the system
  temporary folder, which Cargo refuses in the sandbox the change was made
  in. The `build`, `npm`, and `publish-npm` tests, which need the runtime
  built (`pnpm run build:runtime`), were not run with it built: CI runs
  them;
  `scripts/test_package_media_plugins.py`, `test_publish_plugins.py`, and
  `test_package_macos.py`; the website's content test; and `cargo metadata`
  on `plugins/Cargo.toml`.
