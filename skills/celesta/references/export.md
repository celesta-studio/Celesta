# Video, audio-only, GIF, and still export

Command-line (`celesta export` / `Celesta-export`), MCP (`export_video`, `render_frames`, `contact_sheet`), and programmatic (`@celesta.studio/exporter`) rendering. Always pass `--json` on the CLI, and never pass `--overwrite` on user files unless asked.

## Contents

- [Commands](#commands)
- [CLI options](#cli-options)
- [Encoders and settings](#encoders-and-settings)
- [Export presets](#export-presets)
- [Transparent video, looping video, animated GIF, and audio-only](#transparent-video-looping-video-animated-gif-and-audio-only)
- [Loudness normalization (--loudness)](#loudness-normalization---loudness)
- [Still images and image sequences](#still-images-and-image-sequences)
- [JSON results](#json-results)
- [Without a GPU (headless Linux / CI)](#without-a-gpu-headless-linux--ci)

## Commands

`celesta export` (`Celesta-cli export`) and `Celesta-export` (`celesta-exporter`) accept identical flags; source comes before output:

```sh
celesta info --json --react film.tsx                        # inspect dimensions, fps, frames, and composition IDs
celesta doctor --json --react film.tsx --frame 0 out.png    # preflight runtime, GPU, plugins, and muxer (writes nothing)
Celesta-export --json --react film.tsx out.mp4
Celesta-export --json --react film.tsx --project timeline.celesta.json out.mov
Celesta-export --json --react card.tsx --props-file variants/spring.json spring.mp4
```

## CLI options

| Option | Meaning |
| --- | --- |
| `--react` | Source is a React entry (`.tsx`/`.jsx`) rather than `.celesta.json`. |
| `--composition <id>` | Root `<Composition id>` to render (defaults to first). |
| `--project <file>` | Companion `.celesta.json` for `<ProjectTimeline />` and fallback `properties`. |
| `--props-file <file>`, `--props <json>` | Project property inputs (`--props` overrides `--props-file`, which replaces auto-loaded `props.json`). |
| `--plugin-dir <dir>`, `--allow-plugin <id>` | Repeatable local plugin search dir / headless approval for user-folder plugins. |
| `--from <t>`, `--to <t>` | Export clamped span (`--to` exclusive; seconds, `MM:SS.mmm`, or `HH:MM:SS.mmm`); output starts at `00:00`. |
| `--preset <name>`, `--preset-file <file>` | Named export preset from `--preset-file`, project `export-presets.json`, user presets, or plugin presets. |
| `--muxer <plugin/id>` | Explicit muxer override (extension selects default). |
| `--video-encoder <plugin/id>`, `--video-option <k=v>` | Explicit video encoder and repeatable typed encoder settings. |
| `--audio-encoder <plugin/id\|none>`, `--audio-option <k=v>` | Explicit audio encoder (`none` strips audio) and repeatable settings. |
| `--list-components [--check]`, `--describe <plugin/id>` | List discovered media components (`--check` verifies startup) or print a component's settings schema. |
| `--loudness <target>`, `--true-peak <db>`, `--peak-handling <limit\|lower>` | Integrated LUFS mastering (`streaming` = `-14`, `broadcast` = `-23`, or `-70`..`-5`) for **both video and audio-only** exports (`--true-peak` `-9`..`0` dBTP, default `-1`). |
| `--loop` | Primes AAC encoder with end-of-track audio + MP4/MOV/M4A edit list for seamless replay. |
| `--final` | Fails with `rough_scenes` if the exported React video span contains `status: 'rough'` chapters. |
| `--subtitles <file>` | Repeatable `.srt` or `.vtt` sidecar (`'{lang}'` writes per-language files; omit video output to extract subtitles only). |
| `--frame <n>`, `--frames <a,b>`, `--every <n>` | Select still frames (`--contact-sheet`, `--columns <n>`, `--tile-width <px>`, `--debug-guides`, `--quality <1-100>`). |
| `--check-quality` | Render all frames to check flashing, contrast, short shots, and blank frame 0 without writing files. |
| `--render-quality <final\|draft>` | `final` (default) or faster `draft` text scaling. |
| `--react-workers <n>` | Fixed Node.js worker count for React hardware video exports. Default: start with one and scale only when rendering repeatedly waits for React. The limit is available logical CPUs minus two, clamped to one through six. Use `1` for a single runtime. Each worker runs `prepare()` independently. |
| `--driver <auto\|metal\|vulkan\|dx12>` | Explicit wgpu graphics backend. |
| `--overwrite` | Permit replacing existing output files. |
| `--json`, `--json-progress`, `--stdin-cancel`, `--info`, `--no-ui` | Machine-readable output, streaming progress events, stdin cancellation, metadata-only probe, or plain stderr progress. |

Video exports require positive **even** `width` and `height` and tag output BT.709 limited range.

## Encoders and settings

Default components chosen by file extension:

| Extension | Muxer | Default video encoder | Default audio encoder |
| --- | --- | --- | --- |
| `.mp4`, `.m4v` | `ffmpeg/mp4` | `avfoundation/h264` (macOS), `mediafoundation/h264` (Windows), `ffmpeg/h264_nvenc`, optional `ffmpeg-x264/libx264`, then `ffmpeg/h264_vaapi` (Linux) | `ffmpeg/aac` |
| `.mov` | `ffmpeg/mov` | `ffmpeg/prores` (`4444` with alpha) | `ffmpeg/pcm` (`s24le`) |
| `.webm` | `ffmpeg/webm` | `ffmpeg/vp9` (`crf=20`, `alpha=true`) | `ffmpeg/opus` (`192000`) |
| `.gif` | `builtin/gifFile` | `builtin/gif` | none |
| `.m4a` / `.wav` | `ffmpeg/m4a` / `ffmpeg/wav` | none (audio only) | `ffmpeg/aac` / `ffmpeg/pcm` |
| `.mp3` | `ffmpeg/mp3` | none (audio only) | `ffmpeg/libmp3lame` (LAME, `192000` CBR) |

On Linux, a compatible GPU and driver are required for NVENC or VA-API. Automatic MP4 export falls back when NVENC cannot open; an explicitly selected encoder does not. When x264 is selected automatically without preset video settings, `--video-option bitrate=N` uses VBR if `rateControl` is omitted or set to `bitrate`. For explicit x264, use `rateControl=vbr`.

Inspect exact keys on any host with `Celesta-export --list-components --check` and `Celesta-export --json --describe <plugin/id>`:

- **FFmpeg (`ffmpeg` & optional `ffmpeg-x264`):**
  - `ffmpeg-x264/libx264`: `preset` (`ultrafast`..`veryslow`, default `medium`), `rateControl` (`crf` | `vbr`), `crf` (`0`–`51`, default `18`), `bitrate` (`>= 100000`), `bitDepth` (`8` | `10`), `tune`. (Note: x264's speed preset is `--video-option preset=ultrafast`, **not** `--preset ultrafast`!)
  - `ffmpeg/prores`: `profile` (`4444` | `hq`). `ffmpeg/vp9`: `crf` (`0`–`63`, default `20`), `alpha` (`true` | `false`).
  - `ffmpeg/av1` (AV1 via libaom; never a default, choose it with `--video-encoder ffmpeg/av1` for `.mp4` or `.webm`; no alpha): `rateControl` (`crf` | `bitrate`), `crf` (`0`–`63`, default `30`), `bitrate` (`100000`–`100000000`, default `8000000`), `speed` (`0`–`8`, default `6`; higher is faster). Slower than H.264/VP9; the result's `outputs[0].video.codec` reads like `av01.0.08M.08`.
  - `ffmpeg/aac`, `ffmpeg/opus`: `bitrate` (`32000`–`512000`, default `192000`). `ffmpeg/pcm`: `format` (`s16le` | `s24le` | `f32le`). `ffmpeg/libmp3lame`: `bitrate` (`32000`–`320000`, default `192000`; at most `160000` below 32 kHz).
- **AVFoundation (`avfoundation`, macOS):** `avfoundation/h264` and `avfoundation/hevc` (`rateControl`: `quality` | `bitrate`, `quality` `0`–`100` default `70`, `bitrate`, `keyframeInterval`, `bFrames`, `hardware` `true` | `false`; `h264` adds `profile`, `hevc` adds `bitDepth` `8` | `10`; software `h264` requires `rateControl=bitrate`), `avfoundation/prores`, `avfoundation/aac`, `avfoundation/mp4`, `avfoundation/mov`.
- **Media Foundation (`mediafoundation`, Windows):** `mediafoundation/h264`, `mediafoundation/hevc` (same keys as AVFoundation; muxed into `ffmpeg/mp4` or `ffmpeg/mov`), and `mediafoundation/aac` (`bitrate`: `96000` | `128000` | `160000` | `192000`).

## Export presets

`export-presets.json` (`"version": 1`, `"presets": […]`, project-only `"default"`) is searched in `--preset-file` → project root → user config dir → built-in plugin presets (`YouTube 1080p`, `YouTube Shorts`, `TikTok`, `Instagram Reels`, `niconico`). Check a project's `export-presets.json` for `"default"`, which applies automatically whenever no `--preset` or explicit component flags are given. Stale preset keys warn and fall back; explicit CLI `--video-option`/`--audio-option` flags remain strict (`invalid_option`).

## Transparent video, looping video, animated GIF, and audio-only

- **Transparent video:** Omit any full-canvas background `<Rect>` and export `.mov` (`ffmpeg/prores` `profile=4444`) or `.webm` (`ffmpeg/vp9` `alpha=true`). Check `outputs[0].alpha === true`.
- **Looping video:** Pass `--loop` on `.mp4`/`.mov`/`.m4a` when exporting seamless loops ([loops.md](loops.md)).
- **Animated GIF (`.gif`, built-in, no media plugin needed):** Options via `--video-option`: `frameRate` (`source` or `50`/`30`/`25`/`24`/`20`/`15`/`12`/`10`/`5`), `scale` (`1`–`100`%), `palette` (`global` | `frame`), `colors` (`2`–`256`), `dither` (`true` | `false`), `plays` (`0` = infinite), `transparent` (`true` | `false`, 1-bit alpha).
- **Audio-only (`.m4a`, `.wav`, `.mp3`):** Skips GPU frame rendering completely—fast for soundtrack mastering or speech checks. Supports `--from`/`--to`, `--loudness`, `--loop` (`.m4a`), and `--subtitles`. An MP3 decodes to exactly the mix's samples in players that read its LAME tag (FFmpeg does); others add a few tens of milliseconds of silence.

## Loudness normalization (`--loudness`)

Every export with audio reports ITU-R BS.1770 `integratedLufs` and 8x-oversampled `truePeakDbtp` in JSON `outputs[0].loudness`. Pass `--loudness streaming` (`-14` LUFS), `--loudness broadcast` (`-23` LUFS), or a numeric target (`-70`..`-5`) to apply a single mix-wide gain plus true-peak limiting (`--true-peak -2` recommended before lossy AAC/Opus encoding so encoded peaks stay below `-1` dBTP).

## Still images and image sequences

Selected with `--frame`, `--frames`, or `--every` using built-in encoders (no media plugin needed unless the composition decodes video/audio):

- `builtin/png`: `compression` (`none` | `fastest` | `fast` | `balanced` | `high`), `depth` (`8` | `16`), `transparent` (`true` | `false`).
- `builtin/jpeg`: `quality` (`1`–`100`, default `90`, same as `--quality`).
- `builtin/webp`: `lossless` (`true` | `false`), `quality` (`1`–`100`), `transparent` (`true` | `false`).

## JSON results

With `--json`, stdout receives a single JSON object (`status: "ok"` or `"error"`):

```json
{"status":"ok","source":"/work/film.tsx",
 "composition":{"width":1920,"height":1080,"fps":30.0,"frames":150,"duration":5.0},
 "graphics":{"backend":"metal","adapter":"Apple M2","software":false},
 "outputs":[{"type":"video","path":"/work/out.mp4","firstFrame":0,"frames":150,"start":0.0,"duration":5.0,
             "muxer":"ffmpeg/mp4","video":{"component":"avfoundation/h264","codec":"avc1.640028"},
             "audio":{"component":"ffmpeg/aac","codec":"mp4a.40.2"},
             "loudness":{"integratedLufs":-14.0,"truePeakDbtp":-1.1,"gainDb":2.1},"alpha":false,"files":["/work/out.mp4"]}],
 "warnings":[],"stats":{"elapsedSeconds":2.4,"renderFps":62.5}}
```

- `outputs` items have `type`: `"video"` (`video: null` for `.m4a`/`.wav`/`.mp3`), `"frame"`, `"contactSheet"`, or `"subtitles"`.
- `codedWarnings` lists `{ code, message }` (`nondeterministic_render`, `rough_scenes`, and quality codes); `quality` lists structured quality findings.
- On failure (`status: "error"`, exit `1`, or `2` for `usage`), `error` carries `{ code, message, hint?, frame?, issues?, failedFrames? }`:

| `error.code` | Meaning |
| --- | --- |
| `usage` | Invalid CLI flags/combinations (exit code `2`). |
| `output_exists` | Output file exists without `--overwrite`. |
| `invalid_selection` / `empty_range` | Frame index out of bounds, sheet `> 16384` px, bad still extension, or empty `--from`/`--to` span. |
| `unsupported_output` | No muxer handles output extension (`.mp4`, `.m4v`, `.mov`, `.webm`, `.gif`, `.m4a`, `.wav`, `.mp3`), or missing frame flag on `.png`/`.jpg`/`.webp`. |
| `component_unavailable` / `incompatible_components` | Missing/unapproved/unsupported encoder or encoder-muxer mismatch (`--list-components --check`). |
| `audio_required` | `--audio-encoder none` on audio-only `.m4a`/`.wav`/`.mp3`. |
| `invalid_option` | Unknown, out-of-range, or inactive `--video-option` / `--audio-option` (`--describe <plugin/id>`). |
| `unknown_preset` / `invalid_presets` | Missing preset name (or x264 speed passed to `--preset` instead of `--video-option preset=…`) or malformed `export-presets.json`. |
| `no_decoder` / `unsupported_media` | No runnable media decoder plugin, or media file unreadable by installed decoders. |
| `plugins_unsatisfied` | `celesta.lock` missing, out of sync, or locked plugins not installed (`celesta plugin install`). |
| `unsupported_dimensions` | Odd or zero width/height on video export. |
| `rough_scenes` | `--final` export encountered `status: 'rough'` chapters. |
| `unsupported_subtitles` / `mixed_subtitle_languages` / `duplicate_subtitle_output` | Non-`.srt`/`.vtt` path, multi-language cues without `'{lang}'`, or colliding `{lang}` filenames. |
| `invalid_properties` | `--props` / `--props-file` / `props.json` failed `defineProjectProperties()` validation. |
| `project_io` / `project_json` / `project_validation` | `.celesta.json` unreadable, invalid JSON, or failed semantic validation (`error.issues`). |
| `react` / `frames_failed` | React entry load/render failure, or contact sheet completed with `FAILED` tiles (`error.failedFrames`). |
| `evaluation` / `render` / `audio` / `codec` / `io` / `time` / `cancelled` | Stage-specific failure or `--stdin-cancel` termination. |

## Without a GPU (headless Linux / CI)

On GPU-less Linux hosts, install Mesa's software Vulkan rasterizer (`mesa-vulkan-drivers`, plus `fonts-dejavu-core` and `fonts-noto-cjk` if needed) and pass `--driver vulkan` if auto-detection reports no adapter. Expect ~10–60 fps at 1080p on CPU; verify single PNG frames before full renders. The official Linux Docker image bundles lavapipe, CJK fonts, and `ffmpeg-x264` out of the box.
