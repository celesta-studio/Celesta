Celesta renders through a graphics API on the GPU. This chapter covers choosing that API, and exporting on Linux machines without a GPU, such as CI runners and cloud containers.

## Select the graphics API

Both the editor and exporter accept --driver auto (default), vulkan, dx12 (Windows), metal (macOS), or gl. Auto chooses an available adapter in wgpu’s backend order: Vulkan, Metal, DX12, then OpenGL. A specific driver must be available in the build and supported by the machine. This chooses the rendering API; encoding still goes through the media components.

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Choose a rendering API"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --driver auto first-scene.tsx output.mp4
```

:::
:::tab[Windows]

```sh title="Choose a rendering API"
& "C:\path\to\Celesta\Celesta-export.exe" --react --driver auto first-scene.tsx output.mp4
```

:::
::::

For scripts and AI agents, add `--json`. The exporter then prints no progress, only one line of JSON when it finishes: the status, every file it wrote, warnings, the composition's size, fps and frame count once the exporter has loaded it, and on failure an error code and message. Each video entry in the list of written files has `"muxer"` (such as `"ffmpeg/mp4"`), `"video"` and `"audio"` (the encoder's `"component"` and the `"codec"` string it wrote, such as `"avc1.64001F"`; `"audio"` is `null` for a video without sound, and `"video"` for an audio-only `.m4a` or `.wav`), `"alpha"` (`true` or `false`), and `"files"`, every file the muxer wrote. A video with sound has `"loudness"`: `"integratedLufs"`, `"truePeakDbtp"`, and with `--loudness` the `"gainDb"` it applied. The error codes about components are `unsupported_output` (no muxer writes the output's extension), `component_unavailable` (a component is not installed or does not work here, with the reason), `incompatible_components` (the muxer does not take the encoder's codec), `invalid_option` (a setting the encoder does not have or a value it does not take), `unknown_preset` (no presets file or built-in preset has the preset's name), `invalid_presets` (a presets file cannot be read or is not one), and `audio_required` (the audio is left out of a file that holds only audio). When the arguments are rejected, the JSON has only the status and the error.

Warnings that scripts may want to act on also appear in `"codedWarnings"`, each with a stable `"code"` and its `"message"` (the key is absent when there are none). `nondeterministic_render` means the composition called `Math.random()`, `Date.now()`, or another clock while rendering (see [Animation](/en/docs/animation/)). `rough_scenes` means the exported span holds scenes of a rough cut (`status: 'rough'` in `<Composition chapters>`, see [Scenes, cues & beats](/en/docs/motion-toolkit/)), which are in the video as placeholder cards. Add `--final` to refuse them instead: the export then writes nothing and fails with the error code `rough_scenes`. The MCP `export_video` tool and `@celesta.studio/exporter` take `final` and report `codedWarnings` too.

When the exporter initializes a renderer, human output includes a `graphics:` line with the actual backend, adapter name, and whether it's software or hardware. The final `--json` result includes the same information as `graphics`, for example `{"backend":"vulkan","adapter":"llvmpipe","software":true}`. Commands that don't initialize a renderer, such as `--info`, omit it.

In both the CLI's `--json` report and the MCP `export_video` result, subtitle entries in `outputs` report a trimmed, lowercase `lang` (for example, `ja-jp` for `ja-JP`), even for paths without `{lang}`. If the tag is missing, empty, or `und`, the entry omits `lang`; a `{lang}` filename still uses `und`.

Using a source build? The [developer instructions](/en/docs/build-from-source/) include the equivalent Cargo command.

Use `celesta-exporter --help` for command-line rendering options (`Celesta-export --help` in the desktop packages). The `celesta-react-render` helper evaluates React compositions for Celesta, and `celesta-mcp` serves MCP clients over standard input and output. Their `--help` and `--version` flags do not start either protocol. For the React helper, these flags are available only through the npm package's `celesta-react-render` wrapper, not the internal `dist/cli.js` that the desktop apps launch directly.

Time values accept seconds, `MM:SS.mmm`, or `HH:MM:SS.mmm`. The selected span becomes a new video starting at its own 00:00.

## On Linux without a GPU

On Linux, use Vulkan with --driver vulkan. For machines without a GPU, such as CI runners and cloud containers, install Mesa’s software Vulkan driver (lavapipe), which renders on the CPU. This works with a [source build](/en/docs/build-from-source/):

```sh title="Install software Vulkan"
sudo apt-get install -y mesa-vulkan-drivers
```

If the exporter reports “No suitable graphics adapter found,” its hint points to Mesa/lavapipe. If you set `VK_DRIVER_FILES` or `VK_ICD_FILENAMES`, make sure it points to an installed Vulkan driver manifest.

Software rendering is much slower than a GPU: with 4 CPU cores, 1080p compositions render at roughly 10 to 60 frames per second, depending on the scene. Check a single frame as a PNG before exporting the whole video. From the repository root:

```sh title="Export one frame"
cargo run -p celesta-exporter --release -- --react --driver vulkan packages/cli/examples/title.tsx --frame 0 frame.png
```

Minimal containers often have no fonts installed, and text cannot be drawn without at least one. Install some, such as `fonts-dejavu-core` (and `fonts-noto-cjk` for Japanese), or load font files with `<Font>`.

On a software renderer, the encoder converts RGB to YUV, which is faster there than converting on the renderer. `--render-quality draft` is quicker for checking timing, but not pixels. To export in a container without building Celesta yourself, build the [Linux container image](https://github.com/celesta-studio/Celesta/tree/main/packaging/linux) from the repository root, then run it from your project folder, which is mounted at `/work`. `--user` makes the output belong to you instead of root:

```sh title="Build the container image"
docker build -f packaging/linux/Dockerfile -t celesta-exporter .
```

```sh title="Export in a container"
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" celesta-exporter export --react first-scene.tsx output.mov
```

The image bundles the standard `ffmpeg` plugin for ProRes/MOV and WebM, and the separate GPL `ffmpeg-x264` plugin for H.264/MP4. You do not need to download or mount a codec plugin:

```sh title="Export MP4 in a container"
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" celesta-exporter export --react first-scene.tsx output.mp4
```

Use `doctor`, `init`, or `plugin` after the image name to run those CLI commands without overriding the entry point. Existing export commands without the `export` subcommand still work.

> [!NOTE]
> **Before you render**
> MP4 output uses H.264 video and AAC audio; MOV and WebM are described under [Transparent video](/en/docs/export-formats/#transparent-video). Width and height must be non-zero, even numbers. Keep every referenced local media file available during export.
