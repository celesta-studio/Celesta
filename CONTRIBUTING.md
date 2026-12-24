# Contributing to Celesta

Thank you for helping with Celesta. This guide covers building from source,
running the checks, and where things live in the repository. Read
[`HANDOFF.md`](HANDOFF.md) for the architecture and runtime constraints.

## Build from source

To run from source, use Rust 1.100 or later, Node.js 26, the pnpm version in
[`package.json`](package.json), and your platform's native build tools.
[`mise.toml`](mise.toml) pins the Node.js and pnpm versions CI uses.
Prepare the **FFmpeg 8.1.x development libraries** using the
[source-build guide](https://celesta.natsuneko.cat/en/docs/build-from-source/)
before building the media plugin (`plugins/ffmpeg`), which links them, as
its tests do; Celesta's own crates link no FFmpeg, and the core's tests use
a lossless test codec instead. The FFmpeg
executable alone is insufficient; FFmpeg 9 and later are not supported yet.

```sh
git clone https://github.com/celesta-studio/Celesta.git celesta
cd celesta
pnpm install
pnpm run build:runtime
node scripts/plugins/build.mts plugins/ffmpeg plugins/avfoundation plugins/mediafoundation
export CELESTA_PLUGIN_PATH="$PWD/plugins/dist"   # PowerShell: $env:CELESTA_PLUGIN_PATH = "$PWD\plugins\dist"
cargo run -p celesta-editor --release -- packages/cli/examples/title.tsx
```

Celesta reads and writes video and audio through the media plugin, which it
finds through `CELESTA_PLUGIN_PATH`. Set it to the absolute path of
`plugins/dist`, in each shell where you run Celesta. The build skips the macOS
and Windows plugins on other systems. For H.264 with x264, also build
`plugins/ffmpeg-x264`, which needs the guide's second FFmpeg build.

`pnpm run build:runtime` also generates the TypeScript bindings from the Rust
types. It regenerates them only when those Rust sources change, so run it again
after pulling.

On Linux, clone the repository before preparing FFmpeg so the guide's build
script is available. The [source of the build guide](packages/website/content/en/docs/06-(more)/03-build-from-source.md)
is also in this repository.

After building the runtime, check the area you changed. Common checks are:

```sh
pnpm run lint
pnpm run test:runtime
pnpm run typecheck:examples
cargo fmt --all -- --check
cargo test --workspace --locked
cargo test --workspace --locked --features runtime-tests --test runtime
```

`cargo test --workspace` needs nothing but the Rust build. The Rust tests that
need Node.js and the built React runtime are a group of their own, built with
the `runtime-tests` feature: the last command runs only them, and fails, naming
what to build, when the runtime is missing. CI runs both groups.

Tests that need a GPU adapter or a color emoji font print a line starting with
`skipping` and pass when it is missing. On a machine with a GPU, set
`CELESTA_REQUIRE_GPU=1` so a missing adapter fails the GPU tests instead.
CI lists the skipped tests in each job's summary.

[`HANDOFF.md`](HANDOFF.md#examples-and-validation) has the rest: Clippy, the
generated types, and the media plugins, which `cargo test --workspace` leaves
out. The [CI workflow](.github/workflows/ci.yml) is the full list. For rendering
changes, include screenshots of the same scene before and after the change.

## Repository guide

| Location | Contents |
| --- | --- |
| [`crates/`](crates) | Native desktop app, renderers, exporter, media pipeline, and MCP server |
| [`packages/`](packages) | React composition APIs and the Node.js runtime |
| [`packages/web/`](packages/web/README.md) | Browser evaluator, Canvas preview, and MP4 exporter |
| [`packages/website/`](packages/website/README.md) | Official website, English and Japanese documentation, and playground |
| [`plugins/`](plugins), [`externals/`](externals) | First-party plugins: native media plugins, in a separate Cargo workspace, and JavaScript plugins |
| [`examples/`](examples) | Complete video projects; [`packages/cli/examples/`](packages/cli/examples) has smaller API examples |
| [`templates/`](templates) | Starter projects bundled with Celesta |
| [`skills/celesta/`](skills/celesta), [`skills/celesta-from-remotion/`](skills/celesta-from-remotion) | Agent instructions, API guides, inspection scripts, and Remotion migration |
| [`packaging/`](packaging), [`scripts/`](scripts) | Release packages, and the build, release, and CI scripts |
| [`HANDOFF.md`](HANDOFF.md) | Architecture, runtime constraints, and validation for contributors |
| [`docs/handoff/`](docs/handoff) | Dated implementation notes for each feature |
| [`docs/superpowers/`](docs/superpowers) | Design specs and implementation plans |
| [`docs/performance/`](docs/performance) | Benchmarks and renderer performance notes |

To build release packages, use the [macOS](packaging/macos/README.md),
[Windows](packaging/windows/README.md), or [Linux container](packaging/linux/README.md)
packaging guide.

## Report a problem

[Open an issue](https://github.com/celesta-studio/Celesta/issues) for bug
reports with your operating system, steps to reproduce the problem, and any
error message. If possible, include a small project that reproduces it, along
with media you have permission to share.

For questions, feature ideas, or sharing what you made with Celesta, use
[GitHub Discussions](https://github.com/celesta-studio/Celesta/discussions).

