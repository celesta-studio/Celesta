# The plugin build as an npm package (2026-12-12)

Plugins kept outside this repository (the content plugin template, inochi2d,
and VRM once it moves out) built with a copy of `scripts/plugins/` or with a
checkout's `node scripts/plugins/build.mts`. The build is now the package
`@celesta.studio/plugin-build` (`packages/plugin-build`), with the command
`celesta-plugin-build`, which such a plugin installs as a development
dependency. `scripts/plugins/build.mts` is a wrapper over the same code, so
first-party plugins keep building as before.

## Where it lives

A package of its own rather than a `bin` in `@celesta.studio/plugin-kit`:

- plugin-kit is in the dependency closure of `@celesta.studio/cli`, which the
  app ships as its runtime. The build depends on `typescript` and `esbuild`;
  adding them to plugin-kit would add them to what every project resolves,
  for a tool only plugin authors run.
- plugin-kit is a side-effect-free types library imported by hooks code. A
  CLI with a different audience and lifetime does not belong in it.
- The build has to be compiled anyway: Node strips types only outside
  `node_modules`, so the package ships `dist/*.js` built by `tsc`
  (`rewriteRelativeImportExtensions` turns the sources' `./x.ts` imports into
  `./x.js`; the sources use erasable syntax only, so the repository's scripts
  still run them directly).

## Structure

- `packages/plugin-build/src/`
  - `manifest.ts`, `skills.ts`, `licenses.ts`, `cargo.ts`, `platform.ts`:
    moved from `scripts/plugins/*.mts` with their tests (`git mv`).
    `manifest.ts` no longer reads the registry schema: the id and
    requirement patterns are inlined, and `test/manifest.test.ts` checks they
    equal `crates/registry-format/schema/v1/index.schema.json`'s.
  - `build.ts`: the build, taken out of `build.mts`. `buildPlugins(options)`
    has two ways to get the `celesta` range:
    - `{ kind: 'workspace' }` (the repository): written from the Celesta the
      build runs in, as before; `plugin.json` must not give it, and
      `"workspace"` dependencies follow it.
    - `{ kind: 'plugin' }` (the package): `plugin.json` must give it; the
      build copies it as it is and fails unless it includes the package's
      own version and every `celesta-plugin` version in the Cargo
      workspace's `Cargo.lock`.
    The repository passes its own hooks (FFmpeg's environment, its
    `--check-build` and `--check-license` steps, and the cross-compile guard),
    the runtime's project types, and the runtime's `tsc` and `esbuild`; the
    package resolves its own `typescript` and `esbuild` and type-checks
    against the `@celesta.studio/*` packages the plugin installs.
  - `range.ts`: Cargo version requirements and the range check, matched as
    the semver crate matches them. npm's `semver` was tried and dropped: a
    comparator with a partial version (`<=0.11`, `~0.11`, `1.*`, `>0.11`)
    treats pre-releases differently there, which no rewrite into npm ranges
    can make up for (`>=0.11.0-alpha.1, <=0.11` holds 0.11.0-alpha.1 for npm,
    not for Cargo). `test/range.test.ts` holds the cases as the semver crate
    answers them (checked with `VersionReq::matches`).
  - `zip.ts`: deterministic archives written with `fflate`: sorted entries,
    DOS date 1980-01-01 (`new Date(1980, 0, 1)`, since fflate takes the
    local date), Unix mode 0755 for programs and 0644 for the rest, no
    directory entries, symbolic links refused. fflate deflates in
    JavaScript, so the bytes do not move with Node's zlib; the same files
    give the same archive in any time zone (checked under UTC,
    Asia/Kolkata, and America/Los_Angeles).
  - `cargo-config.ts`: the plugin's Cargo configuration, read as Cargo reads
    it, with `smol-toml`:
    - the files: `$CARGO_HOME` (a relative one taken from the plugin's
      folder), then `.cargo/config[.toml]` from the farthest folder to the
      plugin's;
    - each file after the files it `include`s, when the Cargo that builds
      reads them (`cargo --version` 1.94 or later, where the key is stable;
      an earlier one ignores it). Paths are taken from the folder the file
      was found in, so a linked file's includes come from beside the link.
      Later includes and the including file win. All of this was checked
      with real Cargo 1.99;
    - `build.target`, merged across files as Cargo merges it. The CLI builds
      for it when neither `--target` nor `CARGO_BUILD_TARGET` gives one, with
      `host-tuple` resolved to the host's triple (only for a plugin with a
      program, so one without builds with no Rust);
    - where the rustflags come from, for crt-static.
  - `rust-licenses.ts`: `cargo metadata --filter-platform <triple>` and the
    normal and build dependencies of `cargoPackage` (not dev ones, not the
    package itself); license texts go to `licenses/rust/<name>-<version>/`
    and the list to `licenses/rust-packages.json`.
  - `cli.ts`: the command: `--out`, `--target`, `--skip-js`, `--targets`,
    `--registry`, `--download`.
- What only inochi2d's `scripts/plugin.mts` and `scripts/package.mts` did
  is now the package's (the repository's wrapper leaves it off, since
  `scripts/package-media-plugins.py` and `package-macos.py` package the
  first-party plugins): the registry and download archives, the crate
  license lists, and `crt-static` on `-windows-msvc` targets. Cargo takes
  rustflags from one place: `CARGO_ENCODED_RUSTFLAGS` or `RUSTFLAGS`, else
  the target's (`target.<triple>`, `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`, and each
  `target.'cfg(…)'` that holds, from `rustc --print cfg` with the flag
  added, since one the flag brings in, such as
  `cfg(target_feature = "crt-static")`, makes Cargo take the target's), else
  `build.rustflags`. The flag goes to that place: appended to the
  environment variable, or given as `--config` for the key in use. A
  `--config` list joins the configuration's list, but a string replaces a
  string and a list beside a string fails ("failed to merge key"), so when
  the configuration writes the key as a string the build gives that string
  again with the flag. Checked with real Cargo (`cargo build -v`) for
  lists, strings, cfg tables, and the environment variables.
- Nothing the repository loads before `pnpm install` needs a package: CI's
  `affected.mts` reads plugin.json files through `manifest.ts`, and the
  Linux image's x264 stage runs `build.mts` with no `node_modules`. So
  `build.ts` imports `zip.ts` (fflate) only when it writes archives and
  `cargo-config.ts` (smol-toml) only for the CLI's options;
  `test/loading.test.ts` loads `build.ts` and `manifest.ts` with every
  package import refused.
- `--out` may not be, or hold, the plugin's folder: the build replaces its
  `js/`, `licenses/`, `skills/`, and `types/`.
- The archives hold what the manifest names and the licenses: the manifest,
  this target's program with the rest of its folder (`bin/<target>/`, for
  the native libraries it loads, as the registry design allows), `js/` with
  a module (`js/hooks.mjs` alone with hooks and no module, since only a
  module build clears `js/`), `types/` with ambient types, the skills. The
  output folder is not cleaned between runs, so what else it holds stays
  out: other targets' programs, files of a former configuration, tsc's
  scratch folders, and `.DS_Store` and the other names `isOsJunkName`
  knows. A program built under a former `cargoPackage` (the previous
  manifest's path for this target) is removed. `--registry` and
  `--download` may not write into the plugin directory, where an archive
  would be in the plugin Celesta loads and in the next run's archives.
- `version` must be a semver version: it names the download, and the
  registry takes nothing else.
- The CLI gives no `tools.pluginKit`, so hooks bundle the
  `@celesta.studio/plugin-kit` the plugin installs (on npm); the guides say
  to install it.
- `test/loading.test.mts` in `scripts/plugins` runs `build.mts --help` and
  `affected.mts` with every package import refused, so a package import
  added to the scripts themselves fails a test too.
- `plugin.json` also takes `description` and `homepage` (`https://`), copied
  into the manifest for the registry.
- A plugin without a program no longer asks `rustc` for the host (it builds
  with no Rust installed); one with `os` or `cargoPackage` still does.

## Publishing

`NPM_PACKAGES` in `scripts/plugins/version.mts` lists the package beside
plugin-kit, so `bump-version.mts`, the release's `validate` job,
`publish-npm.mts`, and the `verify-npm` and `npm` jobs handle it as they
handle plugin-kit (see `2026-12-09-plugin-kit-npm.md`). `npm.mts` now also
refuses a package whose `bin` is not in what it packs.

The maintainer sets up the registry once, as for plugin-kit: publish a
`0.0.0` placeholder of `@celesta.studio/plugin-build` by hand (the example in
the plugin-kit note, with the name and `"directory": "packages/plugin-build"`),
add the trusted publisher (`celesta-studio/Celesta`, `package.yml`,
environment `npm`) shortly before a release, and optionally disallow tokens.

## Checks

- `pnpm --dir packages/plugin-build test` (tsc over the tests, then Vitest:
  324 tests, including the CLI run against a fake `cargo` that writes
  `cargo metadata` output and a program, for the manifest, the range checks,
  every `celesta-plugin` in Cargo.lock, `build.target`, crt-static with each
  kind of configuration, the crate licenses, and byte-identical archives).
- `pnpm --dir scripts/plugins test` (298 tests).
- Every first-party plugin that builds on macOS (`plugins/*` but
  `mediafoundation`, and `examples/plugins/*`) built with the old
  `scripts/plugins/` from `main` and with this branch: `diff -r` of the
  outputs is empty (109 files, FFmpeg's `--check-build` included). After
  the review fixes, again for the module and program plugins, `ffmpeg`, and
  the samples: 105 files, identical.
- External plugins, from `pnpm pack`'s tarball installed outside the
  workspace:
  - a module-only plugin with a fake `@celesta.studio/react`: built with no
    Rust, `any.zip` with 1980 dates and 0644 modes, download zip under
    `<id>/`;
  - a module plugin linking `packages/react` from a built checkout
    (`link:`), with `react` and `@types/react`: type-checked and built;
  - inochi2d's `origin/HEAD` program (`git archive`, with its module left
    out, as the module needs the runtime packages): built with `--targets`,
    `--registry`, and `--download`; the manifest names the three targets,
    60 crates listed, the program at 0755 in the registry zip.

## Follow-ups

- The runtime packages (`@celesta.studio/react` and the others a module
  imports) are private and not on npm. Until they are published, a plugin
  with a module links them from a built checkout; the template's
  "types from npm" needs them published.
- The `celesta-plugin` crate on crates.io has no license file, so it is
  listed in `rust-packages.json` without texts (as is inochi2d's `inox2d`);
  adding `license-file`s or the texts to the crate fixes it for every
  plugin.
- Move inochi2d's and the template's builds to the package once it is
  published, and drop their copies of the scripts.
