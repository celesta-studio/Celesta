Export writes a composition to a video file. This chapter covers exporting from the browser, the desktop app, and the command line, writing subtitle files, and choosing the graphics API. The other chapters in this section cover:

- [Encoders and presets](/en/docs/export-settings/): choose encoders and their settings, and save them as presets.
- [Loops, GIFs, audio, and stills](/en/docs/export-formats/): outputs other than an ordinary MP4.
- [Check before you publish](/en/docs/export-checks/): loudness, flashing, contrast, and pacing.

## In your browser

Open the [web editor](/en/#playground), change or open a TSX composition, and choose **Export MP4**. The source, preview, and export use Celesta’s React scene evaluator. Add local media files by name with **Add media**. The browser needs H.264 WebCodecs support; audio also needs AAC encoding. The browser preview is silent, while the exported MP4 includes constant-rate audio clips. For text measurement/fitting (TextBox, fitText, useFitText, measureText, useTextMetrics), PSDs, project timelines, `prepare()`, third-party imports, audio pitch and preservePitch, and native-renderer output, use the installed app or CLI.

## From the app

Of the FFmpeg builds, app packages bundle only standard `ffmpeg`. ProRes/MOV
and WebM (VP9 and Opus) work without downloads. macOS also bundles
`avfoundation/h264`, Windows `mediafoundation/h264`; when available, they
provide default MP4 video and outrank downloaded x264. On Linux, standard
`ffmpeg` offers `ffmpeg/h264_nvenc` and `ffmpeg/h264_vaapi` with a compatible
GPU and driver. Automatic MP4 export prefers NVENC, then the optional
**ffmpeg-x264** software encoder, and considers VA-API only if neither
is available. If automatically selected NVENC cannot open, export tries
another compatible encoder. An explicitly selected encoder does not fall
back. Explicitly name `ffmpeg-x264/libx264` to select
it on any OS; see [Optional codec downloads](/en/docs/media-plugins/#optional-codec-downloads).

Linux CLI tarballs and registry ZIPs built on Ubuntu 22.04 bundle libva 2.14
and libdrm. Newer system drivers may also require a newer libdrm than the
bundled one.
VA-API may be unavailable with a newer distribution's driver if it requires a
newer libva driver ABI. If the ABI is compatible but the driver is installed
outside the bundled libva's Debian/Ubuntu search path, set
`LIBVA_DRIVERS_PATH` to the directory containing the driver (for example,
`/usr/lib64/dri` on Fedora or `/usr/lib/dri` on Arch). This does not fix an ABI
mismatch. Use x264 or NVENC if VA-API is unavailable.

With no saved export settings, the export page starts with a container whose default
encoders are installed: MP4 when H.264 is installed, otherwise ProRes/MOV for a
standard-only installation. When an installed H.264 encoder cannot run on this
computer (such as Windows N without the Media Feature Pack), it starts with the
next container that works, and a warning under **Preset** says why MP4 was not
chosen and how to make it work. Explicit paths, presets, and your last export
keep their chosen format, and show their error instead.

Choose **Export** in the title bar, or **File → Export…** (`⌘ Shift E`, `Ctrl Shift E`), to open the export page. It replaces the Assets panel on the left. The viewer, the right dock, and the timeline stay where they are, so you can keep looking at the composition while you choose. To leave the page, choose **Export** again, press the panel's X, or press Escape. What you chose is kept. From top to bottom, the page has:

- **Preset**: **None** for Celesta's defaults, then the project's presets under **This project** and yours under **My presets** (see [Export presets](/en/docs/export-settings/#export-presets)).
- **Container**: the muxer that writes the file, such as **MP4 · FFmpeg** for H.264 video, **QuickTime · FFmpeg** or **WebM · FFmpeg** for transparent video (see [Transparent video](/en/docs/export-formats/#transparent-video)), **GIF · Built-in** for an animated GIF (see [Animated GIF](/en/docs/export-formats/#animated-gif)), or **M4A · FFmpeg**, **WAV · FFmpeg**, or **MP3 · FFmpeg** for the soundtrack alone (see [Audio only](/en/docs/export-formats/#audio-only)).
- **Range**: **Whole composition**, or the start and end you set with In and Out on the timeline (`I` and `O`). **Clear** exports the whole composition again.
- A **Video** section with the video encoder and its settings, grouped as the encoder groups them. Settings that only apply to another choice are hidden until you make it, and the rarely needed ones are under **Advanced**, closed at first.
- An **Audio** section with the audio encoder, or **None** for a video without sound, and its settings, ending with **Loudness**: **Off**, **Streaming (-14 LUFS)**, or **Broadcast (-23 LUFS)**, to bring the soundtrack to a loudness target (see [Loudness for streaming and broadcast](/en/docs/export-checks/#loudness-for-streaming-and-broadcast)). The choice stays until you quit the app. When the export has no audio, because the audio encoder is **None** or the container takes no audio, **Loudness** is disabled, with a note that no audio is exported. A container that writes only audio, such as M4A, offers no **None**, and its **Video** section only says that no video is exported.

Each component shows its name and its plugin, such as **ProRes (prores_ks) · FFmpeg**, and one from a plugin that comes with the project is marked **(project)**. When the page opens, Celesta asks each media plugin which of its components work on this computer: until it answers, they show **Checking…**, and one that cannot run is listed but cannot be chosen, with its reason. A plugin that could not answer at all is asked again the next time you open the page. The page opens with the project's default preset when it has one, else the choice you last exported with, else the defaults for `.mp4` (or the next container that works, as above). A presets file that cannot be read is named under **Preset**, with what is wrong with it, and its presets are left out of the list.

Changing **Container** keeps an encoder you chose on the page, or that the chosen preset names, with its settings, when the new container takes it. Any other encoder becomes the new container's default, so going from **MP4** to **QuickTime** gives ProRes 4444 with PCM audio, as an export to `.mov` does. Audio you set to **None** stays off. Audio left out only because a container takes none, such as IVF, comes back with the next container that takes audio. Likewise, the video encoder you chose is set aside while the container writes only audio, such as M4A or WAV, and comes back with the next video container that takes it; audio set to **None** is turned back on for such a container, which needs it.

Choose **Export…** at the bottom of the page, or press Enter on the page, to pick the destination. The save panel suggests the container's first extension, and a name with an extension the container does not write takes that one instead. Once you have chosen, the editor returns to editing, and the status bar shows progress: a bar, the percentage and frames rendered, the render speed, and the time rendering has left, such as `42%  252/600  31.5 fps  0:11 left`. Speed and time left appear after the first second of rendering. Starting, mixing the audio, and muxing have no measure of their own, so the bar keeps moving and the status bar names the stage. The page keeps what you chose for the next time you open it, until you quit the app, open another project, reload a JSON project, or reload the plugins. While the save panel is up, you can't open a project, reload a JSON project, or reload the plugins; close the save panel first. Reloading a React entry keeps the page and goes ahead while the save panel is up. **Export…** also remembers the choice in your presets file (see [Export presets](/en/docs/export-settings/#export-presets)); when that file cannot be written, the **Problems** tab says so under **Export presets**, and the export goes ahead. **Cancel export** in the title bar stops the job, along with any plugin it is waiting on. When the export finishes, its notice shows the soundtrack's loudness. The warnings and notes the export reported, such as a font fallback or a plugin's note on a frame you never previewed, are logged as one entry in the **Problems** tab, each once and in the order they came, as the command line prints them.

**Save as preset…** saves the page's choice under a name, to **This project** or **My presets**. A project that has not been saved yet has to be saved first. When the name is already in that file, the button reads **Replace**, and saving replaces that preset. Enter in the name field saves too; **Export…** always exports. The saved preset is then the one chosen, as if you had picked it from **Preset**, so a later **Container** change keeps its encoders. Like **Export…**, it cannot save while the page is still checking or a setting is invalid, and it says why. Choosing a preset fills in its container, encoders, and settings; changing any of them afterwards sets **Preset** back to **None**. A preset saved with an older version of a plugin may name a setting the plugin no longer has, a value it no longer takes, or a component that is gone: the page leaves the setting out, uses the setting's default, or uses the default component, and lists each change under **Preset**. The choice you last exported with is checked the same way, and the page says its warnings come from your last export.

## From the command line

On headless Linux with `celesta` on PATH, open a terminal in the project folder containing `first-scene.tsx` and use:

```sh title="Inspect and export a React composition"
celesta info --react first-scene.tsx --json
celesta export --react first-scene.tsx --frame 0 frame.png
celesta export --react first-scene.tsx output.mov
```

With the Linux Docker image, pass these subcommands directly after the image name. See [using the unified CLI in Docker](https://github.com/celesta-studio/Celesta/blob/main/packaging/linux/README.md#unified-cli).

`celesta info` reports size, frame rate, duration, and React compositions without rendering. `celesta export` takes the same arguments as the standalone exporter, including `--list-components --check`. `celesta-exporter` and the Docker image's default entry point still work with their original arguments.

Before export, run `celesta doctor --json` to check Node.js, the staged React runtime, and the graphics adapter. To test a specific source and output, supply both:

```sh title="Check whether a headless worker can render"
celesta doctor --json --react first-scene.tsx --frame 0 frame.png
celesta doctor --json --react first-scene.tsx --from 0 --to 1 output.mov
```

The source check runs the requested render through its actual media components and honors the project's `celesta.lock`. It discards temporary output instead of publishing or replacing the intended file. A video probe tests the whole composition by default; pass a range to limit the work. A JSON project does not require Node.js. JSON mode writes one report with `schemaVersion: 1`, a top-level `status`, and `checks.node`, `checks.graphics`, and `checks.output`. Check statuses are `ok`, `error`, and `skipped`; errors have a machine-readable `code`. The command exits nonzero on failure.

Render failures can include a `checks.output.hint` with advice for the probe, such as which codec plugin to install or how to select a single frame. On headless Linux, `doctor` uses a private temporary runtime directory if `XDG_RUNTIME_DIR` is unset; it leaves any configured directory alone.

The app also includes the standalone command-line exporter. Select your platform:

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

These commands assume Celesta is installed in `/Applications`. Adjust the app path if you installed it elsewhere.

```sh title="Export a React composition"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react first-scene.tsx output.mp4
```

:::
:::tab[Windows]

Use PowerShell. Replace `C:\path\to\Celesta` with your installed or extracted Celesta folder. The installer does not add Celesta to PATH.

```sh title="Export a React composition"
& "C:\path\to\Celesta\Celesta-export.exe" --react first-scene.tsx output.mp4
```

:::
::::

The output's extension picks the kind of file: `.mp4` for H.264 video with AAC audio, `.mov` or `.webm` for transparent video (see [Transparent video](/en/docs/export-formats/#transparent-video)), `.gif` for an animated GIF (see [Animated GIF](/en/docs/export-formats/#animated-gif)), `.m4a`, `.wav`, or `.mp3` for the soundtrack alone (see [Audio only](/en/docs/export-formats/#audio-only)), or `.png`, `.jpg`, or `.webp` for still frames (see [Still frames and contact sheets](/en/docs/export-formats/#still-frames-and-contact-sheets)). Add `--overwrite` to replace an existing output file. Use `--from` and `--to` to select a time range:

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Export the first second"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --from 0 --to 1 --react first-scene.tsx section.mp4
```

:::
:::tab[Windows]

```sh title="Export the first second"
& "C:\path\to\Celesta\Celesta-export.exe" --from 0 --to 1 --react first-scene.tsx section.mp4
```

:::
::::

For scripts and AI agents, add `--json`. The exporter then prints no progress, only one line of JSON when it finishes: the status, every file it wrote, warnings, the composition's size, fps and frame count once the exporter has loaded it, and on failure an error code and message. Each video entry in the list of written files has `"muxer"` (such as `"ffmpeg/mp4"`), `"video"` and `"audio"` (the encoder's `"component"` and the `"codec"` string it wrote, such as `"avc1.64001F"`; `"audio"` is `null` for a video without sound, and `"video"` for an audio-only `.m4a`, `.wav`, or `.mp3`), `"alpha"` (`true` or `false`), and `"files"`, every file the muxer wrote. A video with sound has `"loudness"`: `"integratedLufs"`, `"truePeakDbtp"`, and with `--loudness` the `"gainDb"` it applied. The error codes about components are `unsupported_output` (no muxer writes the output's extension), `component_unavailable` (a component is not installed or does not work here, with the reason), `incompatible_components` (the muxer does not take the encoder's codec), `invalid_option` (a setting the encoder does not have or a value it does not take), `unknown_preset` (no presets file or built-in preset has the preset's name), `invalid_presets` (a presets file cannot be read or is not one), and `audio_required` (the audio is left out of a file that holds only audio). When the arguments are rejected, the JSON has only the status and the error.

Warnings that scripts may want to act on also appear in `"codedWarnings"`, each with a stable `"code"` and its `"message"` (the key is absent when there are none). `nondeterministic_render` means the composition called `Math.random()`, `Date.now()`, or another clock while rendering (see [Animation](/en/docs/animation/)). `rough_scenes` means the exported span holds scenes of a rough cut (`status: 'rough'` in `<Composition chapters>`, see [Scenes, cues & beats](/en/docs/motion-toolkit/)), which are in the video as placeholder cards. Add `--final` to refuse them instead: the export then writes nothing and fails with the error code `rough_scenes`. The MCP `export_video` tool and `@celesta.studio/exporter` take `final` and report `codedWarnings` too.

When the exporter initializes a renderer, human output includes a `graphics:` line with the actual backend, adapter name, and whether it's software or hardware. The final `--json` result includes the same information as `graphics`, for example `{"backend":"vulkan","adapter":"llvmpipe","software":true}`. Commands that don't initialize a renderer, such as `--info`, omit it.

In both the CLI's `--json` report and the MCP `export_video` result, subtitle entries in `outputs` report a trimmed, lowercase `lang` (for example, `ja-jp` for `ja-JP`), even for paths without `{lang}`. If the tag is missing, empty, or `und`, the entry omits `lang`; a `{lang}` filename still uses `und`.

Using a source build? The [developer instructions](/en/docs/build-from-source/) include the equivalent Cargo command.

Use `celesta-exporter --help` for command-line rendering options (`Celesta-export --help` in the desktop packages). The `celesta-react-render` helper evaluates React compositions for Celesta, and `celesta-mcp` serves MCP clients over standard input and output. Their `--help` and `--version` flags do not start either protocol. For the React helper, these flags are available only through the npm package's `celesta-react-render` wrapper, not the internal `dist/cli.js` that the desktop apps launch directly.

Time values accept seconds, `MM:SS.mmm`, or `HH:MM:SS.mmm`. The selected span becomes a new video starting at its own 00:00.

## Subtitle files

Import an SRT or WebVTT file and read it with `parseSubtitles()`. It returns `{ from, durationInFrames, text }` cues, the shape `Sequence` takes. A byte order mark, CRLF line ends, cues of several lines, and milliseconds after `,` or `.` all work, and tags such as `<i>` are removed.

```tsx title="Draw the cues of an SRT file"
import { Sequence, Subtitles, Text, parseSubtitles } from '@celesta.studio/react';
import captions from './captions.srt';

const cues = parseSubtitles(captions, { fps: 30 });

// Inside the composition
<Subtitles cues={cues} />
{cues.map((cue, index) => (
  <Sequence key={index} from={cue.from} durationInFrames={cue.durationInFrames}>
    <Text x={960} y={960} anchorX={0.5} anchorY={0.5}>{cue.text}</Text>
  </Sequence>
))}
```

`--subtitles` writes a subtitle file beside the video: SRT for a `.srt` path, WebVTT for `.vtt`. It holds the cues `<Subtitles>` declares and the `<Dialogue>` lines, each for as long as it is shown. With `--from` and `--to`, the times start at the span's start and cues are cut to the span.

Use a path such as `'film.{lang}.srt'` to write one file per language. A path without `{lang}` accepts only one language. In both cases, tags are trimmed and lowercased, and missing and empty tags count as `und`. If two subtitle files would have the same name, the export fails before publishing the video or replacing any subtitles. In MCP, a subtitles-only `export_video` request omits `output` and cannot set `loudness`, `truePeak`, or `peakHandling`.

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Export the subtitles too"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react first-scene.tsx output.mp4 --subtitles output.srt
```

:::
:::tab[Windows]

```sh title="Export the subtitles too"
& "C:\path\to\Celesta\Celesta-export.exe" --react first-scene.tsx output.mp4 --subtitles output.srt
```

:::
::::

To write timed data of your own, use `formatSubtitles(cues, { fps, format: 'srt' })`.

## Control React workers

Hardware video exports of React compositions evaluate frames in separate Node.js
workers and still write them in order. By default Celesta starts with one worker
and adds workers only when frame evaluation repeatedly holds up rendering.
The limit is the number of available logical CPUs minus two, clamped to one
through six. Celesta never starts more workers than frames.
Use `--react-workers N` to set a fixed count, or `--react-workers 1` to use a
single runtime. Each worker loads the entry and runs `prepare()` independently.
Use the frame number or time to drive animation, not state left by an earlier
frame. Software rendering, stills, and audio-only exports use one runtime.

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

> [!NOTE]
> **Before you render**
> MP4 output uses H.264 video and AAC audio; MOV and WebM are described under [Transparent video](/en/docs/export-formats/#transparent-video). Width and height must be non-zero, even numbers. Keep every referenced local media file available during export.
