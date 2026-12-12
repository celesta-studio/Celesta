# Sample content plugins

Four plugins to start a plugin of your own from:

| Plugin | Kind | What it does |
| --- | --- | --- |
| [`flag`](flag/) | A program and components | `<Flag>` draws an image waving like a flag. The plugin's program (Rust) returns textured meshes for each time, and Celesta draws them. |
| [`turntable`](turntable/) | A program and components | `<Turntable>` draws a checkered cube turning on a turntable. The plugin's program (Rust) returns a 3D scene, with a camera, a light, a cube toon-shaded and outlined by its own WGSL material, and cut-out and see-through unlit materials, and Celesta draws it with depth. |
| [`beep-voice`](beep-voice/) | Components only | `prepareBeepNarration()` voices dialogue lines with game-style beeps, in place of a speech engine such as VOICEVOX, with lip sync. |
| [`palette`](palette/) | Hooks only | Its `bundler` hook lets an entry `import colors from './brand.palette'`, a file format of its own, typed by the ambient declarations it ships. Hooks run for a project that declares the plugin, so its demo is a project folder; see its README. |

The manifest, the protocol, and how Celesta draws meshes are described in
[`docs/handoff/2026-11-01-plugin-system.md`](../../docs/handoff/2026-11-01-plugin-system.md).

## Build and try them

```sh
pnpm install && pnpm run build:runtime   # once, at the repository root
node scripts/plugins/build.mts examples/plugins/flag examples/plugins/turntable examples/plugins/beep-voice
node scripts/plugins/build.mts plugins/ffmpeg   # the codec plugin, which writes the MP4
cargo run -p celesta-exporter -- --react examples/plugins/flag/demo.tsx flag.mp4 --plugin-dir examples/plugins/dist --plugin-dir plugins/dist
cargo run -p celesta-exporter -- --react examples/plugins/turntable/demo.tsx turntable.mp4 --plugin-dir examples/plugins/dist --plugin-dir plugins/dist
cargo run -p celesta-exporter -- --react examples/plugins/beep-voice/demo.tsx beep.mp4 --plugin-dir examples/plugins/dist --plugin-dir plugins/dist
```

Building the codec plugin needs the FFmpeg development libraries, as in
[Build from source](https://celesta.natsuneko.cat/en/docs/build-from-source/).
With `CELESTA_PLUGIN_PATH` already naming `plugins/dist`, the second
`--plugin-dir` can be left out.

The repository's plugin build script, `scripts/plugins/build.mts`, takes
the plugin directories to build (one, or several) and writes one plugin
directory for each under `dist/` beside them:

```text
dist/flag/
  celesta-plugin.json
  bin/windows-x86_64/celesta-plugin-flag.exe   one per platform built
  js/index.js                                  the module entries import
  js/index.d.ts                                its declarations
```

Each run adds this platform's executable (or `--target <triple>`'s) and
keeps those already there, so builds on several platforms can fill one
directory; later builds may pass `--skip-js`. To use the plugins in the
desktop app, add `dist/` with **Add Folder…** in its Plugins tab (or copy a
plugin's folder into your plugin folder) and allow them when it asks, or
with **Allow** in the Plugins tab.

Each sample's `plugin.json` gives its id, version, and module source. The
build adds the manifest's `celesta` range, the Celesta versions the plugin
works with, from the Celesta checkout it builds against (`>=0.10.0, <0.11.0`
for 0.10.0); Celesta skips a plugin whose range leaves it out, so rebuild
the samples after updating the checkout to a new minor release.
flag's and turntable's also name the Cargo package that builds the program,
whose version must be the same: bump both together, since the build refuses
a plugin whose versions differ. flag's also lists the `components` the
app's Add menu offers, which the build copies into the manifest.
palette's names `hooks` and `ambientTypes` instead of a module: the build
writes `js/hooks.mjs` and copies its declarations into `types/`; see its
README for building it into its demo project.

## Moving a sample out of this repository

The samples build inside Celesta's workspace, and flag's and turntable's
`Cargo.toml` take their `edition`, `license`, `repository`, and
`rust-version`, and the versions of `celesta-plugin`, `serde_json`, and the
`celesta-*` test dependencies, from it (`edition.workspace = true`,
`celesta-plugin.workspace = true`). A plugin kept elsewhere has a
`[workspace]` table of its own, so each of those lines is written out, or
Cargo stops with ``error inheriting `edition` from workspace root
manifest's `workspace.package.edition` ``. The crates come from crates.io by
version. flag's, moved out:

```toml
[package]
name = "celesta-plugin-flag"
version = "0.1.0"
edition = "2024"
license = "MIT OR Apache-2.0"
rust-version = "1.89"
publish = false

# Not a member of any other workspace, wherever the folder sits.
[workspace]

[[bin]]
name = "celesta-plugin-flag"
path = "src/main.rs"

[dependencies]
celesta-plugin = "0.10"
image = { version = "0.25.8", default-features = false, features = ["jpeg", "png"] }
serde_json = "1.0"

[dev-dependencies]
# Only for tests that start the program through the host and draw it.
celesta-composition = "0.10"
celesta-gpu-renderer = "0.10"
celesta-plugin-host = "0.10"
tempfile = "3.23.0"
```

To build against crates a checkout has and crates.io does not yet, point
those names at the checkout from the plugin's `.cargo/config.toml`; the
versions must still match:

```toml
[patch.crates-io]
celesta-plugin = { path = "/path/to/celesta/crates/plugin" }
```

Build it with `celesta-plugin-build`, from the npm package
`@celesta.studio/plugin-build`, for the Celesta you build for. A module
also needs what it imports: `react`, `@types/react`, and the
`@celesta.studio/*` packages, which are not on npm yet, so link them from
a checkout of the same version after `pnpm install && pnpm run build:runtime`
there:

```sh
pnpm add --save-dev @celesta.studio/plugin-build@~0.12.0 react @types/react
pnpm add --save-dev link:/path/to/celesta/packages/react
pnpm exec celesta-plugin-build
```

It is the build this repository uses, run in the plugin's folder with no
checkout: it runs Cargo there, so its `.cargo/config.toml` applies, and
type-checks the module against the packages the plugin installs. See
[Build a plugin outside Celesta's repository](https://celesta.natsuneko.cat/en/docs/plugin-development/#build-a-plugin-outside-celestas-repository)
for its options and the release archives. Four things it expects of the
plugin:

- `plugin.json` gives `celesta`, the range the plugin works with, which the
  build copies into the manifest: outside this repository nothing writes it
  for you. The build stops unless the range includes the build's own version
  and the `celesta-plugin` version in `Cargo.lock`.
- `plugin.json`'s `cargoPackage` is also the name of the binary: the build
  runs `cargo build --bin <cargoPackage>`, so a package whose `[[bin]]` has
  another name fails with `no bin target named …`.
- `Cargo.lock` is there and up to date, as the build passes `--locked`: a
  folder just moved out has none, so run `cargo generate-lockfile` in it
  first.
- The module imports the runtime as `@celesta.studio/*`. The build keeps
  `react` and its subpaths (`react/jsx-runtime`), `@celesta.studio/*`, and
  Node's built-in modules (`node:fs`) as imports and bundles everything else, so a module that still imports the
  older `@celesta/*` names fails with `Could not resolve "@celesta/react"`.
  It draws its layer with `<PluginLayer>`, not with `registerHostElement`
  from `@celesta.studio/react/internal`, which is not stable.
