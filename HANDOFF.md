# Celesta implementation handoff

## Overview

Celesta is a code-first video editor. React compositions and loaded projects
are evaluated into the same Rust composition model, and preview and export
render that model the same way. The GPUI application previews and exports;
for React compositions it also edits layer props on the canvas and in the
Properties tab by writing them back into the source.

This file holds the architecture, the constraints that are easy to break, and
the commands to set up and check a change. Specifications, implementation
details, and results of each task are in [`docs/handoff/`](docs/handoff/) as
`<date>-<task>.md`: search there for the reasons behind a feature, and write
there rather than here. The notes are records of their date; the code decides
where they differ.

## Architecture boundaries

```text
Loaded project ─> Evaluator ─┐
                             ├─> Composition model ─> Renderer ─> Preview / Export
React entry ─> React bridge ─┘
```

- `celesta-composition` and `celesta-project` must not depend on GPUI, React,
  FFmpeg, or a GPU backend.
- The evaluator is the only project-to-scene path; the editor and the export
  share it.
- The CPU and GPU renderers consume the same evaluated `Scene`. Audio is a
  separate `AudioGraph`.
- Media probing, decoding, caching, and UI state stay outside the persisted
  project format.
- **No crate in the root workspace links FFmpeg or another codec library, even
  optionally.** All media goes through `celesta_media::MediaBackend` to media
  plugins, which run as separate processes. This keeps the editor, exporter,
  CLI, and MCP server under MIT/Apache-2.0 whichever FFmpeg build a user
  installs. The core's tests use the lossless `celesta-codec-test` plugin.
- GPU preview and audio decoding and mixing run on background workers. Requests
  carry generations, queued work coalesces to the latest request, and stale
  results are discarded.

## Workspace map

### Crates (`Cargo.toml`)

| Crate | Responsibility |
| --- | --- |
| `celesta-composition` | Renderer-independent scene types, exact rational time, transforms, animation, text styles, and audio graph types. |
| `celesta-project` | Project loading and semantic validation. |
| `celesta-evaluator` | Deterministic project-to-`Scene` and project-to-`AudioGraph` evaluation. |
| `celesta-renderer` | CPU reference renderer, PNG output, and the text and path rasterization both renderers use. |
| `celesta-gpu-renderer` | wgpu rendering, compositing, readback, and the macOS native preview bridge. |
| `celesta-budoux` | Japanese phrase segmentation for line breaking. |
| `celesta-media` | Media through plugins: probing, decoding, the component model (decoders, encoders, muxers) and its settings, and the media protocol; the audio mix, ducking, time stretching, and loudness. |
| `celesta-media-image` | The built-in components `builtin/*`: PNG, JPEG, WebP, and GIF encoders and the image, image sequence, and GIF muxers. |
| `celesta-exporter` | Frame-exact export of video, audio, stills, sequences, and contact sheets, with component selection and export presets. |
| `celesta-react-bridge` | Runs the Node.js runtime and exchanges frame and component requests with it over stdin/stdout. |
| `celesta-remote` | Asset path resolution, the remote download cache, and stylesheet font discovery. |
| `celesta-source-edit` | Finds JSX elements in TSX source and applies byte-span edits, for the editor's write-back. |
| `celesta-plugin` | What a plugin program links: content types (2D meshes, 3D scenes), protocol framing (version 1 for content, 2 for media), and shared memory. Depends on no Celesta crate. |
| `celesta-plugin-host` | Finds plugins, decides which may run (trust, approval, advisories), runs their processes, and syncs the Agent Skills they ship. |
| `celesta-registry-format` | The plugin registry's file formats and signature checks. `schema/` and `fixtures/` are the source of truth for what the registry serves. Depends on no Celesta crate. |
| `celesta-registry-client` | Fetches, verifies, and caches registry files; resolves, locks, and installs plugins for the CLI and the editor. |
| `celesta-update` | Checks GitHub Releases for a newer Celesta. |
| `celesta-editor-core` | Read-only document, summaries, scene and audio evaluation, and the timeline clock. |
| `celesta-editor-theme` | Shared desktop theme. |
| `celesta-editor` | The GPUI app: preview, playback, timeline, canvas and Properties editing, export page, and plugin pages. |
| `celesta-cli` | The `celesta` command: `init`, `templates`, `export`, `info`, `doctor`, `plugin`, and `skills`. |
| `celesta-mcp` | The MCP server agents use to inspect, render, and export. |
| `celesta-codec-test` | The lossless media plugin the core's tests use, in-process or as a program. |
| `celesta-bench` | GPU export benchmarks, driven by `scripts/bench.py`. |

### Plugins

First-party native plugins are in a separate Cargo workspace,
`plugins/Cargo.toml`, which the root workspace excludes.

| Folder | Contents |
| --- | --- |
| `plugins/ffmpeg` | The bundled LGPL FFmpeg plugin: a decoder, most encoders, and the MP4, MOV, WebM, and audio muxers. Its H.264 encoders (NVENC, VA-API) are Linux only. |
| `plugins/ffmpeg-x264` | The optional GPL download, which provides `ffmpeg-x264/libx264` alone. |
| `plugins/avfoundation` | The macOS plugin over VideoToolbox, AudioToolbox, and AVFoundation: encoders, muxers, and a decoder. |
| `plugins/mediafoundation` | The Windows plugin over Media Foundation: encoders and a decoder. It has no muxer; its encoders write into `ffmpeg/mp4`. |
| `plugins/{code,components,score}` | JavaScript plugins kept in this repository, with their module in `js/`, named `@celesta-plugin/<id>`. |
| `externals/*` | JavaScript plugins on their way to repositories of their own, with modules still named `@celesta.studio/<id>`: `voicevox`, `aivis-speech`, `sharevox`, `coeiroink`, `lottie`. |
| `examples/plugins/*` | Sample plugins; see its [README](examples/plugins/README.md). |

The VRM plugin is in
[celesta-studio/celesta-plugin-vrm](https://github.com/celesta-studio/celesta-plugin-vrm).

### JavaScript packages (`packages/`, named `@celesta.studio/<folder>`)

| Package | Responsibility |
| --- | --- |
| `react` | The core: components, hooks, animation helpers, reconciler, and scene walker. |
| `math`, `shapes`, `layout`, `text`, `transitions`, `shader`, `character`, `media-utils`, `project`, `debug` | Libraries for compositions, built on the core. `math` is React-free. |
| `cli` | The entry CLI the bridge spawns; depends on every package it serves to entries. |
| `exporter` | Node.js API that runs `celesta-exporter --json`. |
| `plugin-kit` | The types of plugin hooks. |
| `plugin-build` | Builds plugin directories and registry archives, here and in plugins' own repositories. |
| `web` | Browser evaluator, Canvas preview, and WebCodecs MP4 export; see its [README](packages/web/README.md). |
| `website` | Website, English and Japanese user guide, and playground; see its [README](packages/website/README.md). |
| `logos` | A workshop for the app icon; not part of the product. |

`scripts/plugins` holds the repository's plugin build, test, version, and
publishing scripts. Node runs the `.mts` files as they are.

### Entry points

- `crates/editor/src/main.rs`: application startup; `view.rs`, `render.rs`,
  `playback.rs`, and `preview.rs` hold the main view.
- `crates/editor-core/src/document.rs`, `clock.rs`: document evaluation and
  playback time.
- `crates/exporter/src/exporter.rs`, `resolve.rs`: export, and the choice of
  muxer and encoders.
- `packages/cli/src/cli.ts`, `packages/react/src/reconciler.ts`,
  `packages/react/src/render.ts`: entry bundling, the persistent React tree,
  and scene construction.

## Development setup

`mise.toml` pins the Rust, Node.js, and pnpm versions that development and CI
use. The minimum Rust version is 1.89, and 1.100 for `celesta-editor` and
`celesta-editor-theme`, whose `gpui-pre` needs it.

### React runtime

React compositions and the runtime test group need the built runtime:

```sh
pnpm install
pnpm run build:runtime
```

`celesta-react-bridge` spawns the result, `packages/cli/dist/cli.js`. The build
also generates `packages/react/src/generated/` from the Rust types in
`celesta-composition` and `celesta-project` (the `codegen` feature, with
ts-rs), so run it again when those change. A package's own `pnpm run build`
skips the generation.

### FFmpeg and media plugins

Only the FFmpeg plugins and the media plugins' tests link FFmpeg 8.1.x
development libraries; the `ffmpeg` and `ffprobe` programs are never used.
Install the libraries and the system packages for each platform with the
[source-build guide](packages/website/content/en/docs/06-(more)/03-build-from-source.md).

- The standard (LGPL) and x264 (GPL) builds must stay in separate prefixes.
  `PKG_CONFIG_PATH`, or `VCPKG_ROOT` on Windows, selects the standard one, and
  `FFMPEG_X264_PKG_CONFIG_PATH` or `FFMPEG_X264_VCPKG_ROOT` the x264 one.
- `plugins/avfoundation` (macOS) and `plugins/mediafoundation` (Windows) compile
  on every system, so that the plugins workspace always builds. On other
  systems their programs are stubs that exit with an error, and
  `scripts/plugins/build.mts` skips them.

### Windows

- Run `git config --global core.autocrlf false` before cloning.
  `.gitattributes` covers only the registry fixtures, and CRLF files fail
  `cargo fmt --check`.
- Install Rust with `rustup`, at `mise.toml`'s version, and run `mise` with
  `MISE_DISABLE_TOOLS=rust,mr-boxington`, as CI does, so that it installs only
  Node.js and pnpm.
- Install the Visual Studio 2022 C++ build tools with a Windows 11 SDK
  (10.0.22621 or later), and LLVM for bindgen. Set `LIBCLANG_PATH` to its
  `bin` folder if `libclang` is not found.

## React runtime constraints

- **Static configuration.** The default export renders one or more root
  `<Composition width height fps durationInFrames>`, each with an `id` when
  there are several. These props must be static: mounting reads them from a
  throwaway render with a placeholder context and empty companion layers. Layer
  IDs come from the tree path unless `id` is set.
- **Shared modules.** The CLI bundles entries with esbuild, without
  type-checking. It keeps `react`, its JSX runtimes, and every
  `@celesta.studio/*` package external, resolved from the CLI itself, so that
  hooks, contexts, and registries are the host's own instances. Keep `react`
  and `react-reconciler` compatible; never bump one alone.
- **Frames in any order.** One reconciler root lives as long as its Node
  process and keeps hook state between frames, but frame requests can arrive
  out of order, and a video export may split its frames over several
  processes. Derive animation from the frame or time, never from accumulated
  state.
- **`prepare()`.** An entry may export an async `prepare()`, awaited once per
  process before mounting. Keep its results in module state and read them
  synchronously while rendering.
- **Moved children.** When React inserts a host child that is already in the
  tree, the reconciler must move it, not duplicate it.
- **No nested Rust evaluation.** Rust sends a companion project's evaluated
  layers with each frame request and then waits for Node's answer, so a React
  render that asks Rust to evaluate would deadlock.
- **Companion assets** resolve against the companion project's root before
  they join a scene whose asset root is the React entry's folder.
- **Unregistered components.** A named component layer without a
  `registerComponent()` fails the export; the preview leaves it out and warns.
- **Property inputs** (`--props`, `--props-file`, a companion's `properties`)
  are checked against the project's schema after the entry's module scope runs
  and before `prepare()`.

### Packages and plugins

- `@celesta.studio/react` holds what the CLI sets at startup: the text measurer,
  media probe, and audio decoder. The other packages under `packages/` may
  import `@celesta.studio/react/internal`. Compositions must not, nor must
  `@celesta-plugin/components`, where ready-made high-level components go.
- A package under `packages/` that adds a host element registers it with
  `registerHostElement()` when its module loads; the scene walker rejects
  unregistered types. A plugin module draws what its program returns with
  `<PluginLayer>` instead.
- No package under `packages/` that a composition imports may depend on a
  plugin.
- Compositions import plugins as `@celesta-plugin/<id>`. The CLI bundles
  fallback copies of `code`, `components`, `voicevox`, `aivis-speech`, and
  `lottie`. It uses one only when the project does not declare the plugin and
  no installed plugin, approved or awaiting approval, provides it.
- The old names, `@celesta/*` and the `@celesta.studio/<id>` names of those five
  plugins, still resolve, with a warning.
- The CLI build stages type declarations in `packages/cli/dist/project-types/`.
  New projects get a copy in `.celesta/`, which the app refreshes when they
  change. Nothing above `celesta_plugin_host::project_root` is ever written.

## Renderer and export constraints

### Rendering

- Single-line text is cropped vertically to its visible glyphs and keeps its
  advance width, spaces at either end included. Multiline text keeps its layout
  box. Baseline anchoring uses the first line's baseline.
- The GPU renderer drops its cached text when the rasterizer's
  `fonts_revision()` changes; the cache keys do not include it.
- Blend modes operate on non-premultiplied colors.
- A group with a mask, a non-normal blend mode, or an opacity below 1 is
  isolated: its children are composited offscreen, then drawn as one layer. The
  exception is an unmasked, normally blended group whose only child is a
  normally blended layer that is neither a group nor instances: the child takes
  the group's opacity instead. `Layer::isolates_group` decides, and
  `@celesta.studio/web` mirrors it.
- Clips follow their group's transform and intersect. The GPU renderer nests at
  most eight, and scales a clip's edge distance exactly only for uniform
  scales.
- The CPU reference renderer refuses rotation, skew, and 3D rotation. The GPU
  renderer and `@celesta.studio/web` draw a layer that has both a perspective
  and a 3D rotation through a plane canvas.
- Paths take absolute SVG-style commands and fill non-zero. Their position is
  the origin, and anchors are ignored. A GPU path with more than 64 edges in a
  tile, or too large for the storage budget, falls back to a CPU raster; see
  [GPU path coverage](docs/performance/gpu-path-coverage.md).
- GPU canvases are `Rgba16Float` where the adapter supports it. Readbacks and
  `render_to_target` round them once, with an ordered dither, so gentle
  gradients do not band; 16-bit RGBA needs no dither. The macOS native preview
  is the exception: it draws the scene onto an `Rgba8Unorm` texture, undithered,
  before converting it to NV12.
- The renderers composite SDR sRGB. HDR (PQ, HLG) and BT.2020 video is tone
  mapped to it as Chrome's canvas does: by the media plugin for RGBA frames,
  and by `celesta-media` (CPU) or `celesta-gpu-renderer` (GPU) for P010 frames.
  These must agree.
- Video past its end holds the last frame; audio past its end is silent.
- Remote assets are downloaded once per user and never revalidated.

### Export

- Frame times are exact rationals. A `--from`/`--to` range starts at its own
  zero, with the audio shifted to match.
- Output is staged beside its destination, removed on failure or cancellation,
  and published atomically, without overwriting unless asked. An image sequence
  is the exception: each frame is published as it is written, so a failed
  sequence keeps the frames before it.
- The output's extension picks the muxer, and the muxer's default codecs pick
  the encoders; a preset or an explicit flag overrides them. A stale preset
  warns and falls back, while an explicit choice that cannot be met is an
  error.
- The bundled `ffmpeg` plugin ranks before the system plugins, which therefore
  serve only what it lacks unless they are named. It has no H.264 encoder on
  macOS and Windows, so MP4 there defaults to the system plugin's.
- Stills use the built-in image components unless others are named, and read no
  presets. A video export refuses still and sequence muxers.
- On a hardware GPU, encoders are offered `yuv420p`, `yuv420p10`, `nv12`, and
  `p010`, converted on the GPU, before `rgba16` and `rgba8`; a software
  renderer offers only RGBA. The GPU's 2x2 chroma averaging can differ from an
  encoder's own conversion at hard color edges.
- Exported video is BT.709 limited range, in containers tagged so; animated GIF
  is sRGB. Every video export needs even, non-zero dimensions.

## Native preview and GPUI constraints

- GPUI owns the window's presentation surface. Never create and present a
  second wgpu surface for that window. `GpuRenderer::configure_surface` and
  `render_to_surface` are for separate preview windows.
- On macOS the native bridge renders offscreen, converts to full-range BT.601
  NV12, and hands GPUI an IOSurface-backed `CVPixelBuffer` once the wgpu
  submission completes. CoreVideo's Metal textures are retained exactly once
  for wgpu, and their `CVMetalTexture` owners must stay alive until wgpu's drop
  callback.
- Odd dimensions and bridge failures fall back to RGBA readback and a
  `RenderImage`.
- Call `Window::request_animation_frame()` only during layout, prepaint, or
  paint. From an input handler it panics across the Objective-C boundary and
  ends the app; change state and call `cx.notify()` there instead.

## Examples and validation

`packages/cli/examples/` holds small runtime fixtures, and `examples/` complete
compositions and projects.

### Run from source

```sh
node scripts/plugins/build.mts plugins/ffmpeg plugins/avfoundation plugins/mediafoundation
export CELESTA_PLUGIN_PATH="$PWD/plugins/dist"   # PowerShell: $env:CELESTA_PLUGIN_PATH = "$PWD\plugins\dist"
cargo run -p celesta-editor -- packages/cli/examples/title.tsx
cargo run -p celesta-exporter -- --react packages/cli/examples/title.tsx output.mov
```

`CELESTA_PLUGIN_PATH` must be absolute. Build the plugins again after changing
them or `celesta-media`'s protocol. A source build ignores media plugin
programs in `target/<profile>`; only an installed Celesta looks beside its own
executable.

### Root workspace

The Rust tests come in two groups. The unit group needs only the Rust build.
The runtime group, the `runtime` test targets behind the `runtime-tests`
feature, needs Node.js and the built React runtime, and fails without them.

```sh
cargo test --workspace                                            # unit group
cargo test --workspace --features runtime-tests --test runtime    # runtime group
cargo test --workspace --features runtime-tests                   # both, as CI
cargo clippy --workspace --all-targets --features runtime-tests -- -D warnings
cargo fmt --all -- --check
```

CI runs both groups in one `cargo nextest run`. Without `--features
runtime-tests`, Clippy silently skips the runtime test targets. Tests that
export video from a child process need the test codec's program: a workspace
run builds it, but before testing a single crate, run
`cargo build -p celesta-codec-test`. Put a new test that needs Node.js in its
crate's `runtime` target; the
[test groups note](docs/handoff/2026-11-11-test-groups.md) says how to add one
to a crate.

When composition or project types change:

```sh
cargo test -p celesta-project -p celesta-composition --features codegen
cargo clippy -p celesta-composition -p celesta-project --all-targets --features codegen -- -D warnings
```

For JavaScript and TypeScript, after `pnpm run build:runtime`:

```sh
pnpm run lint
pnpm run test:runtime
pnpm run typecheck:examples
pnpm --dir packages/website test   # the website and user guide
```

### Plugins workspace

`cargo test --workspace` at the root leaves these plugins out. Never build both
FFmpeg plugins in one Cargo run, which would link them to the same FFmpeg.
`run-cargo.mts` runs Cargo once per package, each with its own FFmpeg build.
`mise install` does not install `cargo-nextest` (0.9.150 or later); without it,
write `test` in place of `nextest`:

```sh
node scripts/plugins/run-cargo.mts plugins nextest -p celesta-codec-ffmpeg -p celesta-codec-ffmpeg-x264 -p celesta-codec-avfoundation -p celesta-codec-mediafoundation --locked --no-fail-fast
node scripts/plugins/run-cargo.mts plugins clippy -p celesta-codec-ffmpeg -p celesta-codec-ffmpeg-x264 -p celesta-codec-avfoundation -p celesta-codec-mediafoundation --all-targets --locked -- -D warnings
(cd plugins && cargo fmt --check -p celesta-codec-ffmpeg -p celesta-codec-ffmpeg-x264 -p celesta-codec-avfoundation -p celesta-codec-mediafoundation)
pnpm --dir scripts/plugins test
```

A pull request's CI tests only the plugins it affects.
`node scripts/plugins/affected.mts --base "$(git merge-base origin/main HEAD)"`
lists them for committed changes. It follows declared dependencies, so a
plugin's `js/package.json` must declare every workspace package its build uses.

### Skipped tests

Tests that depend on the machine (a GPU or a GPU format, a color emoji font,
symbolic links, Media Foundation) print a line starting with `skipping` or
`skipped` and pass when it is missing. Set `CELESTA_REQUIRE_GPU=1` or
`CELESTA_REQUIRE_MEDIA_FOUNDATION=1` to fail instead. CI sets the first on
Linux, where lavapipe provides the adapter.

### Workflows

After changing a `uses:` in a workflow or composite action, run
`gh actions-lock`, then `node scripts/check-actions-lock.mts`.

## Releases

- `node scripts/plugins/bump-version.mts X.Y.Z` (or `X.Y.Z-PRERELEASE`) sets the
  version of the crates, the plugins, and the published npm packages. Set it by
  hand in the private ones that carry it: `packages/{cli,web,website,logos}`,
  `externals/*/js`, and `templates`.
- Every workspace package not marked private is published to npm, and every
  crate without `publish = false` to crates.io. A new crate needs a placeholder
  on crates.io first; CI's `Crate names` job says so.
- Only release packages, built with `CELESTA_UPDATE_KIND`, look for updates.
- The macOS app and the Windows package name the `celesta` command
  `Celesta-cli`, because `celesta` and `Celesta` collide on case-insensitive
  file systems. The CLI archives, Linux, and source builds keep `celesta`, and
  messages always say `celesta`.

## Working conventions

- For a Clippy finding, check its cause and weigh the suggested change against
  keeping the code (see `.agents/skills/rust-best-practices`). To keep the
  code, put `#[expect(clippy::…, reason = "…")]` on the item: unlike `allow`,
  it fails once the lint stops firing. Do not pass CI with `-A` on the command
  line or a `clippy.toml` threshold.
- Leave unrelated worktree changes alone. Commit only when the user asks, and
  stage only the accepted files.
