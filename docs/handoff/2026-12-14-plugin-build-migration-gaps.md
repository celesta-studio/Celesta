# plugin-build: what external plugins needed to move to it (2026-12-14)

Issue #1032 listed three things `@celesta.studio/plugin-build` lacked before
the plugins outside this repository (inochi2d, openai-speech, mmd) could
drop their own build scripts. All three are in.

## 1. The licenses of the npm packages a bundle takes code from

- `src/npm-licenses.ts`, ported from openai-speech's `scripts/plugin.mts`
  (`bundledPackages`), as the issue's owner asked:
  - `bundledPackages(inputs, workingDirectory)`: the keys of esbuild's
    metafile `inputs`, each path's last `node_modules/<name>` (or
    `<@scope>/<name>`) read from its `package.json`. One entry for each name
    and version (pnpm can hold one version in two folders, for two sets of
    peers), sorted by name and version. Paths outside `node_modules/` (the
    plugin's own files, workspace links, which esbuild gives as real paths)
    and another namespace's (`(disabled):…`) are left out.
  - `writeNpmLicenses`: the files `LICENSE*`, `LICENCE*`, `COPYING*`,
    `NOTICE*` at each package's top into `licenses/npm/<name>-<version>/`
    (`@scope/name` as `@scope__name`), and `licenses/npm-packages.json`
    (`name`, `version`, `license`, `repository`), like the crates' list. The
    list is written (`[]` when empty) for every plugin with a module or hooks.
- `build.ts`: the module and hooks are bundled with `metafile: true`, and
  their inputs together go to `bundledPackages`, resolved against the
  current folder (esbuild's working directory, left as it was so the
  bundles' path comments do not change). `BuildOptions.npmLicenses` turns it
  on; the CLI sets it, `scripts/plugins/build.mts` does not (as with
  `rustLicenses`: first-party packages collect licenses in the packaging
  scripts, and their modules bundle only workspace packages).
- `--skip-js` bundles nothing, so it keeps `licenses/npm/` and
  `licenses/npm-packages.json` from the run that built the JavaScript and
  replaces only the rest of `licenses/`; it fails like a missing
  `js/index.js` when the list is not there.
- A package whose `name` is not an npm name (`name` or `@scope/name`, whose
  name part may start with `.` or `_` but is not `.` or `..`) or
  whose `version` has a path separator fails the build: they make the
  folder under `licenses/npm/`, which must stay inside it.
- A `plugin.json` license file named `npm` or `npm-packages.json` fails the
  run, as `rust` and `rust-packages.json` do.

## 2. Cargo features

- `--features <features>` (repeatable, comma- or space-separated) and
  `--no-default-features`, in the CLI and in `scripts/plugins/build.mts`
  (`BuildOptions.cargoFeatures`). They are normalized (each once, sorted)
  and passed to `cargo build` and to the `cargo metadata` the crates'
  licenses come from, so an optional dependency a feature turns on is
  listed.
- What a plugin directory's programs were built with is recorded in
  `<out>/<id>/.celesta-plugin-build.json` (`{ "targets": { "<os-arch>":
  { "program", "features", "defaultFeatures" } } }`), which no archive takes
  (they take only what the manifest names and `licenses/`). It lists only
  the targets whose programs the folder holds as built: the one just built
  and those kept, never a target a `--targets` run named without building
  it. A run keeps another target's program only when the record has it at
  that path with the same features, the path is the program `cargoBin`
  names now, and the `celesta` range is the same; otherwise it drops it from
  the manifest and says so, as for a range (owner's answer: drop the earlier
  build's programs). A directory without a record was built with the
  default features.
- `cargo build` gets `--package <cargoPackage> --bin <binary>`, so a binary
  of the same name in another workspace member (the default members of a
  virtual workspace) is never the one built.
- Not done: `--profile`. The build is always `--release`; nobody asked for
  another profile, and the program path under `target/` would follow it.

## 3. A binary name apart from the package name

- `plugin.json` takes `cargoBin`: the binary of `cargoPackage` to build
  (`--bin <cargoBin>`) and ship (`bin/<target>/<cargoBin>[.exe]`). Without
  it, `cargoPackage` as before. It needs `cargoPackage`, and is ASCII
  letters, digits, `-`, and `_` (it becomes a path).
- When `cargoBin` changes, the other targets' programs of the former name
  are removed (the program file alone, not the rest of `bin/<target>/`)
  once the new manifest is written, so a later archive of that target does
  not carry both, and a run that fails after Cargo (a module or hooks that
  do not build) leaves the programs the old manifest names. Until they are
  gone, the record lists them (`"remove"`), so one a run could not remove
  (a program still running, on Windows) is removed by the next run, unless
  the manifest names it again or it is at the path of the program `cargoBin`
  names now. Only programs of a former name go on the list: a program
  dropped from the manifest for its features or range stays on disk.
- The version check, the crates' licenses (`shippedPackages`), and the
  `CargoHooks` (FFmpeg's) still use the package.
- `--download` names its archive after the binary
  (`<cargoBin, cargoPackage, or id>-<version>-<target>.zip`): before this,
  the name was the binary's and the package's both, and the binary is the
  name a user sees (`celesta-plugin-foo` rather than the package `foo`).
- Two plugins of one run whose `--download` archives would have one name
  (the same binary and version, for the same target) fail the run before it
  builds anything; the later would otherwise overwrite the earlier.
- `scripts/package-media-plugins.py`'s `registry_manifest` uses `cargoBin`
  when a first-party plugin gives it.

## Checks

- `packages/plugin-build`: `tsc -p test && vitest run` (323 tests), with
  `test/npm-licenses.test.ts` new, and in `test/cli.test.ts`: features
  passed to both Cargo commands and recorded; other targets' programs
  dropped and kept as features change; `cargoBin` built, named in the
  manifest and the download, and its program removed when it goes; the
  module's and hooks' packages listed, copied, archived, and kept by
  `--skip-js`; a program `--targets` named but did not build dropped; the
  other targets' programs of a former `cargoBin` dropped; colliding
  downloads refused; npm names and versions that are not one path segment
  refused.
- `scripts/plugins`: `build`, `repository`, `inputs`, `ffmpeg`, and `npm`
  tests.
