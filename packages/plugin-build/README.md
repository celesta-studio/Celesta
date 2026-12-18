# @celesta.studio/plugin-build

Builds a [Celesta](https://celesta.natsuneko.cat) plugin kept in a repository
of its own into the plugin directory Celesta loads, and into the archives
the plugin registry takes. It is the build Celesta uses for its own plugins,
run as the command `celesta-plugin-build`.

Install the version of the Celesta you build for, as a development
dependency (pre-releases are under the `next` tag):

```sh
pnpm add --save-dev @celesta.studio/plugin-build@~0.12.0
```

It needs Node.js 22 or later, and Rust (`cargo` and `rustc`) for a plugin
with a program. A plugin with a module also installs what the module
imports as development dependencies, which the build type-checks it
against: `react`, `@types/react`, and the `@celesta.studio/*` packages and
`@celesta-plugin/*` modules it imports, at the same Celesta version:

```sh
pnpm add --save-dev react @types/react @celesta.studio/react@~0.12.0 @celesta.studio/layout@~0.12.0
```

The build bundles none of them: Celesta supplies its own when it loads the
plugin. A plugin with hooks installs `@celesta.studio/plugin-kit` of the
same version: the build bundles the `definePlugin` the hooks import from
it.

## Building

Run it in the plugin's folder, the one holding `plugin.json`:

```sh
pnpm exec celesta-plugin-build
```

It writes the plugin directory to `dist/<id>/`; pass `--out <folder>` for
another place. Celesta loads it from `--plugin-dir dist`, from
`CELESTA_PLUGIN_PATH`, or from a folder added in the app's Plugins tab.

`plugin.json` says what the plugin has. Its keys are those of the manifest
(`celesta-plugin.json`) and a few the build reads:

```json
{
  "id": "acme.demo",
  "version": "0.2.0",
  "celesta": ">=0.12.0",
  "description": "Draws demos.",
  "homepage": "https://github.com/acme/celesta-plugin-demo",
  "license": "MIT OR Apache-2.0",
  "licenses": ["LICENSE-MIT", "LICENSE-APACHE"],
  "cargoPackage": "celesta-plugin-demo",
  "module": "js/index.ts",
  "components": [{ "name": "Demo", "label": "Demo", "src": "model", "extensions": ["demo"], "aspect": 1 }]
}
```

- `celesta` is required (unless passed via `--celesta <range>`): the Celesta
  versions the plugin works with, as a Cargo version requirement (such as
  `">=0.12.0"` or `">=0.12.0, <0.13.0"`). The build copies it into the manifest
  as it is, and stops unless it includes this package's version and the
  `celesta-plugin` crate in the plugin's `Cargo.lock`.
- `cargoPackage` is the Cargo package of the plugin's program, built with
  `cargo build --release --locked`. Its version must be `plugin.json`'s.
  The program is the package's binary of the same name; `cargoBin` names
  another binary of the package (a `[[bin]]` with its own `name`, such as
  `celesta-plugin-demo` in the package `demo`). `--features <features>`
  (comma- or space-separated, and given more than once if you like) and
  `--no-default-features` are passed to Cargo, for a feature you turn on
  only in your own builds. It is built for `--target` or `CARGO_BUILD_TARGET`, and
  otherwise for the host. On Windows (MSVC), Rust links the Visual C++ runtime
  dynamically by default, and the build does not bundle its DLLs: either place
  the runtime DLLs beside the executable in `bin/windows-x86_64/` (or require
  users to install the Visual C++ Redistributable), or link statically by
  setting `[target.'cfg(all(target_os = "windows", target_env = "msvc"))']`
  `rustflags = ["-C", "target-feature=+crt-static"]` in the plugin's
  `.cargo/config.toml`.
- `module` is the component module's entry, named `index.ts`. It is
  type-checked against the `@celesta.studio/*` packages the plugin installs
  and bundled into `js/index.js`, leaving `react`, `@celesta.studio/*`, and
  other plugins' modules (`@celesta-plugin/<id>`) to the Celesta that loads it.
  The npm packages it imports otherwise are bundled in.
- `licenses` are copied into `licenses/`. For a plugin with a program, the
  license texts of the crates it is built from (with the features it is
  built with) go into `licenses/rust/<crate>-<version>/`, with their list in
  `licenses/rust-packages.json`. For a plugin with a module or hooks, the
  license texts of the npm packages they bundle go into
  `licenses/npm/<package>-<version>/` (`@scope/name` as `@scope__name`),
  with their list in `licenses/npm-packages.json`. The build names the
  packages whose license files it did not find.
- `hooks`, `ambientTypes`, `skills`, `dependencies`, `roles`, `media`, `os`,
  `name`, and `licenseRefs` work as in Celesta's own plugins; see the
  [plugin development guide](https://celesta.natsuneko.cat/en/docs/plugin-development/).
- `description` and `homepage` (an `https://` URL) are for the registry,
  which shows them; Celesta ignores them.

## Releasing

Each system builds its own program. To release, build on every target and
give the build the whole list, so each target's manifest names every
program and each archive carries the same manifest:

```sh
pnpm exec celesta-plugin-build --targets linux-aarch64,linux-x86_64,macos-aarch64,windows-aarch64,windows-x86_64 \
  --registry dist/registry --download dist/release
```

- `--registry <folder>` writes `<folder>/<id>/<target>.zip`, the archive the
  registry takes: the plugin directory's contents at its root. A plugin
  without a program has one archive, `any.zip`.
- `--download <folder>` writes `<folder>/<cargoBin, cargoPackage, or id>-<version>-<target>.zip`,
  with the plugin directory at its root, for a GitHub release. A run whose
  plugins would write the same name fails before it builds anything.

The archives are the same bytes whenever the same files go in: their entries
are sorted, dated 1980-01-01, and marked 0755 for the program and 0644 for
the rest. They hold what the manifest names and the licenses: the manifest,
this target's program with the rest of its folder (`bin/<target>/`, where
the native libraries the program loads go, such as DLLs, and which goes in
whole), `js/` (`js/hooks.mjs` alone without a module), `types/`, and the
skills. Anything else in the plugin directory stays out: another target's
program an earlier run left there, files of a former configuration, and
`.DS_Store`. A program built under a former name is removed, and
`--registry` and `--download` may not write into the plugin directory.
A run keeps other targets' programs only when an earlier run built them in
this directory (a `--targets` run names programs it did not build) as the
binary `cargoBin` names now, with the same `celesta` range and the same
Cargo features.

`--target <triple>` builds for another Rust target, `--skip-js` reuses the
JavaScript an earlier run built (and the npm packages' licenses it wrote),
and `--help` lists every option.
