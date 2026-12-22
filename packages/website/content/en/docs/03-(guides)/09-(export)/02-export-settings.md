Celesta picks the encoders and their settings from the file name you export to. This chapter shows how to choose them yourself, save a choice as a preset, and use the encoders built into macOS and Windows.

## Choosing encoders and settings

Celesta writes a video with three media components: a muxer, which writes the file, a video encoder, and an audio encoder. Each is named `<plugin>/<component>`, such as `ffmpeg-x264/libx264`. The output's extension picks the muxer, and the muxer's default codecs pick the encoders:

| Extension | Muxer | Video encoder | Audio encoder |
| --- | --- | --- | --- |
| `.mp4`, `.m4v` | `ffmpeg/mp4` | `avfoundation/h264` (macOS), `mediafoundation/h264` (Windows), or the first available of `ffmpeg/h264_nvenc`, `ffmpeg-x264/libx264`, and `ffmpeg/h264_vaapi` in that order (Linux) | `ffmpeg/aac` (AAC) |
| `.mov` | `ffmpeg/mov` | `ffmpeg/prores` (ProRes 4444) | `ffmpeg/pcm` (24-bit PCM) |
| `.webm` | `ffmpeg/webm` | `ffmpeg/vp9` (VP9 with alpha) | `ffmpeg/opus` (Opus, 48 kHz) |

`--list-components` lists every installed component with its kind and plugin, including Celesta's built-in image components (`builtin/png` and the others, shown as `built-in`), which write still frames only (see [Still frames and contact sheets](/en/docs/export-formats/#still-frames-and-contact-sheets)); add `--check` to ask each plugin whether its components work on this computer, which starts each plugin once. `--describe <plugin/id>` shows one component's settings: each key with its type, default, and choices or range. Both print JSON with `--json`, and neither takes a source or an output.

`--video-encoder` and `--audio-encoder` choose an encoder other than the muxer's default, and `--muxer` a muxer other than the extension's. When that muxer does not list the output's extension, it still writes the file, and the export warns, such as `ffmpeg/webm does not write .mp4 files; the file is written as WebM anyway`. `--audio-encoder none` writes a video without audio, and cannot be given with `--audio-option`; nor can `--audio-option` be given when the muxer takes no audio and no audio encoder is named. `--video-option key=value` and `--audio-option key=value` set the chosen encoder's settings, read by each setting's type; repeat them for more settings. A key the encoder does not have, or a value it does not take, fails before anything renders. The FFmpeg plugin that comes with Celesta has these settings in this release, and the export page shows each by its label, such as **Speed preset** for x264's `preset` and **Mode** for its `rateControl` (`--describe` shows those of any installed component):

On Linux, when x264 is selected automatically and no preset supplies video
settings, `--video-option bitrate=N` selects VBR if `rateControl` is omitted
or set to `bitrate`. If you name x264 explicitly, use `rateControl=vbr`.

| Component | Key | Values (default) |
| --- | --- | --- |
| `ffmpeg-x264/libx264` | `preset` | `ultrafast`, `superfast`, `veryfast`, `faster`, `fast`, `medium`, `slow`, `slower`, or `veryslow` (`medium`) |
| | `rateControl` | `crf` for constant quality or `vbr` for an average bitrate (`crf`) |
| | `crf` | 0–51, with `rateControl=crf`; lower is higher quality and larger (18) |
| | `bitrate` | bits per second, with `rateControl=vbr` (8000000) |
| | `bitDepth` | `8`, or `10` for 10-bit H.264 (High 10) (`8`) |
| | `tune` | an x264 tune, such as `film` or `animation` (none) |
| `ffmpeg/prores` | `profile` | `4444`, or `hq` for 422 HQ without alpha (`4444`) |
| `ffmpeg/vp9` | `crf` | 0–63 (20) |
| | `alpha` | `true` or `false` (`true`) |
| `ffmpeg/av1` | `preset` | 0–13; higher is faster, lower makes smaller files at the same quality (8) |
| | `rateControl` | `crf` for constant quality or `bitrate` for an average bitrate (`crf`) |
| | `crf` | 0–63, with `rateControl=crf`; lower is higher quality and larger (30) |
| | `bitrate` | 100000–100000000 bits per second, with `rateControl=bitrate` (8000000) |
| `ffmpeg/aac`, `ffmpeg/opus` | `bitrate` | 32000–512000 bits per second (192000) |
| `ffmpeg/pcm` | `format` | `s16le`, `s24le`, or `f32le` (`s24le`) |
| `ffmpeg/libmp3lame` | `bitrate` | 32000–320000 bits per second (192000); below 32 kHz, LAME takes at most 160000 |

Muxers keep their defaults: MP4 and MOV are written with `faststart`, which puts the index first so a browser can start playing before the download ends.

AV1 is written by `ffmpeg/av1` (SVT-AV1) into MP4 or WebM when you choose it with `--video-encoder ffmpeg/av1` or **AV1 (SVT-AV1)** on the export page; it is never a default. AV1 files are usually smaller than H.264 or VP9 files at the same quality, but take longer to encode; raise `preset` for drafts. AV1 has no alpha, and the video must be at least 64 pixels wide and high. With `--json`, the result names the muxer and the codec, for example `"muxer": "ffmpeg/webm"` and `"video": { "component": "ffmpeg/av1", "codec": "av01.0.08M.08" }`.

Faster x264 presets such as `veryfast` reduce encoding time but usually make larger files at similar quality. `bitDepth=10` keeps dark gradients smoother, but plays on fewer devices. `--render-quality draft` speeds up timing checks by skipping scaled-text re-rasterization; use `final` (the default) to judge the finished image. Celesta converts RGB to YUV on the GPU whenever the encoder takes YUV and the renderer is not a software one; otherwise the encoder converts.

Every video export is BT.709 with limited range. Celesta converts on the GPU, or the encoder does when it takes RGB, and the file is tagged to say so (H.264's VUI, `colr` in MP4 and MOV, `Colour` in WebM), so players show the colors as rendered. Earlier releases wrote untagged MP4 files with BT.601 coefficients, which players that assume BT.709 for HD showed slightly off.

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Export with a faster encoder preset"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --video-encoder ffmpeg-x264/libx264 --video-option preset=veryfast --video-option crf=18 first-scene.tsx draft.mp4
```

```sh title="List the installed components"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --list-components --check
```

:::
:::tab[Windows]

```sh title="Export with a faster encoder preset"
& "C:\path\to\Celesta\Celesta-export.exe" --react --video-encoder ffmpeg-x264/libx264 --video-option preset=veryfast --video-option crf=18 first-scene.tsx draft.mp4
```

```sh title="List the installed components"
& "C:\path\to\Celesta\Celesta-export.exe" --list-components --check
```

:::
::::

The MCP `export_video` tool and `@celesta.studio/exporter` take the same choices as `muxer`, `videoEncoder` (`{ "id": "ffmpeg-x264/libx264", "options": { "preset": "veryfast", "crf": 18 } }`), and `audioEncoder` (the same shape, or `"none"`), and an export preset as `preset` and `presetFile` (see [Export presets](#export-presets)). MCP checks each option's type, so `crf` must be a number there; the package passes its options to the exporter as `--video-option` and `--audio-option` text, which is read by each setting's type as on the command line, so `"18"` works there too. MCP's `list_components` and `describe_component` tools, and the package's `listComponents()` and `describeComponent()`, list and describe the components.

## Export presets

An export preset is a named choice of container, encoders, and their settings. Presets are kept in files named `export-presets.json`, in two places:

- Yours are in Celesta's settings folder, beside `settings.json`: `~/Library/Application Support/Celesta` on macOS, `%APPDATA%\Celesta` on Windows, and `$XDG_CONFIG_HOME/celesta` (by default `~/.config/celesta`) elsewhere.
- A project's are at its root: the folder holding `celesta.config.json`, or else the composition's own folder. They travel with the project's repository, so a CI export uses them too.

The app's **Save as preset…** writes both, and you can also write them by hand. Rewriting a file keeps its permissions (a new one is readable by everyone, `0644`, on macOS and Linux), and a file that is a symbolic link is written where the link points:

```json title="export-presets.json"
{
  "version": 1,
  "presets": [
    { "name": "YouTube 1080p",
      "muxer": "ffmpeg/mp4",
      "video": { "component": "ffmpeg-x264/libx264", "options": { "crf": 18, "preset": "slow" } },
      "audio": { "component": "ffmpeg/aac", "options": { "bitrate": 192000 } } },
    { "name": "Silent", "muxer": "ffmpeg/mp4", "audio": "none" }
  ],
  "default": "YouTube 1080p"
}
```

Components are named `<plugin>/<component>`, and `"audio": "none"` leaves the sound out. A part a preset leaves out takes its default: without `muxer`, the output's extension picks it, and without a `component`, the muxer's default encoder is used, with the preset's `options` if it has any (unless you name an encoder yourself, as below). `options` need only the settings that differ from their defaults; **Save as preset…** saves just those, so a preset follows a plugin's later defaults for everything you did not change. Only a project's file has `"default"`. Your file also keeps `"last"`, the choice you last exported with from the app. `version` is `1`.

`--preset <name>` exports with a preset. The name is looked up in the file `--preset-file <path>` names, then in the project's file, then in yours, then in presets declared by installed media plugins (`media.presets` in a plugin's manifest), and the first match is used. A project or user preset with the same name overrides a plugin-provided preset; when a project preset has the same name as one of yours, the export warns that it hides yours. A name found nowhere fails with the error code `unknown_preset`. x264's preset is the setting above, not an export preset: `--preset veryfast` fails with `unknown_preset`; use `--video-encoder ffmpeg-x264/libx264 --video-option preset=veryfast` instead. Without `--json`, an error's hint is printed on a `hint:` line after its message. A `--preset-file` that is missing or is not a presets file is rejected with the arguments.

The standard `ffmpeg` media plugin provides five official MP4 presets for major video platforms in its manifest (`media.presets`). Each selects `ffmpeg/mp4` and leaves the video and audio encoder components unnamed so it uses the platform's default H.264 and AAC encoders listed above with average-bitrate rate control:

| Preset | Video bitrate | Audio bitrate | Notes |
| --- | --- | --- | --- |
| `YouTube 1080p` | 8 Mbps | 384 kbps | Standard 1080p SDR (24–30 fps) and stereo audio from YouTube's recommended upload encoding settings |
| `YouTube Shorts` | 8 Mbps | 384 kbps | Same H.264/AAC target as 1080p (1080×1920 vertical canvas is set in your composition) |
| `TikTok` | 8 Mbps | 192 kbps | Within TikTok's 1080p H.264/AAC MP4 recommendations (≤ 287.6 MB–4 GB depending on upload path) |
| `Instagram Reels` | 8 Mbps | 128 kbps | H.264 MP4 with Instagram's recommended 128 kbps AAC audio and VBR video target |
| `niconico` | 12 Mbps | 320 kbps | 1080p H.264 MP4 with 12 Mbps video and 320 kbps AAC stereo per niconico's recommended upload specs |

The other flags go over the preset: `--muxer`, `--video-encoder`, and `--audio-encoder` replace its components, and `--video-option` and `--audio-option` replace its value for each key they give. The preset's options go only to the encoder they were saved for. When the preset names its encoder, `--video-encoder` (or `--audio-encoder`) naming that same encoder keeps them, and naming another drops them. When the preset names no encoder, its options go to the muxer's default encoder only while you name none: naming any encoder, even that default one, drops them. When the preset's muxer does not list the output's extension, it writes the file anyway, with the same warning as `--muxer`.

A video export that gives no `--preset` and none of `--muxer`, `--video-encoder`, and `--audio-encoder` uses the project's `default` preset, when the project's file names one. `--audio-encoder none` counts as one of them, while `--video-option` and `--audio-option` alone go over the default preset. A `default` naming a preset found in no file or installed media plugin fails with `unknown_preset`. A presets file that cannot be read, is not valid JSON, or has another `version` fails with `invalid_presets`, but only when the export has to look for a preset in it. A broken file of yours does not stop an export that names no preset in a project without a default preset, nor an export whose preset (or default preset) is found in the project's file: that export warns that your file could not be checked for a preset of the same name, and goes ahead.

A preset saved with an older version of a plugin may name a setting the encoder no longer has, give a value it no longer takes, or name a component that is gone or no longer works here. An export with that preset still runs: it leaves the setting out, uses the setting's default, or uses the default component (without the preset's options for it), and warns about each, on the command line and in the `--json` report's `warnings`. A value you give yourself, with `--video-option` or `--audio-option`, still fails with `invalid_option`, except that `--audio-option` with a preset that leaves the audio out (`"audio": "none"`, and no `--audio-encoder`) is ignored, with a warning that the preset leaves the audio out.

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Export with a preset"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --preset "YouTube 1080p" first-scene.tsx output.mp4
```

:::
:::tab[Windows]

```sh title="Export with a preset"
& "C:\path\to\Celesta\Celesta-export.exe" --react --preset "YouTube 1080p" first-scene.tsx output.mp4
```

:::
::::

The MCP `export_video` tool and `@celesta.studio/exporter` take `preset` and `presetFile`, which are looked up the same way, and use the project's default preset in the same cases; their reports carry the same warnings.

## AVFoundation components on macOS

The macOS app also comes with the `avfoundation` media plugin. It encodes with Apple's VideoToolbox and AudioToolbox, on the Mac's media engine where it has one, and writes MP4 and MOV files with AVFoundation. Its H.264 encoder is the default for MP4 and outranks a user-installed x264 plugin. FFmpeg keeps the default muxer and AAC encoder. Select the other native components explicitly, with `--muxer`, `--video-encoder`, and `--audio-encoder` or in an export preset (`"muxer": "avfoundation/mp4"`, `"video": { "component": "avfoundation/hevc" }`). They mix with FFmpeg's, so `--video-encoder avfoundation/hevc` alone writes VideoToolbox's HEVC into `ffmpeg/mp4` with `ffmpeg/aac`. The plugin runs on macOS only; Windows and Linux do not have it.

| Component | Kind | Writes |
| --- | --- | --- |
| `avfoundation/h264` | Video encoder | H.264 |
| `avfoundation/hevc` | Video encoder | HEVC, 8-bit or 10-bit |
| `avfoundation/prores` | Video encoder | ProRes 4444 with alpha, or 422 HQ |
| `avfoundation/aac` | Audio encoder | AAC at a constant bitrate |
| `avfoundation/mp4` | Muxer | `.mp4` and `.m4v`: H.264 or HEVC, and AAC. By default `avfoundation/h264` and `avfoundation/aac` |
| `avfoundation/mov` | Muxer | `.mov`: H.264, HEVC, or ProRes, and AAC or PCM. By default `avfoundation/prores` (4444) and `avfoundation/aac` |

On an Apple M4, VideoToolbox's H.264 and HEVC exported a 4K film about three times as fast as x264 with its defaults. At their own defaults, its H.264 files came out about 10–20% larger than x264's at slightly lower quality, and its HEVC files about 15–30% smaller at about the same quality; HEVC plays on fewer devices than H.264.

Their settings in this release (`--describe avfoundation/hevc` shows them too):

| Component | Key | Values (default) |
| --- | --- | --- |
| `avfoundation/h264` | `profile` | `high`, `main`, or `baseline` (`high`) |
| | `rateControl` | `quality` for constant quality or `bitrate` for an average bitrate (`quality`) |
| | `quality` | 0–100, with `rateControl=quality`; higher is better quality and larger (70) |
| | `bitrate` | bits per second, at least 100000, with `rateControl=bitrate` (8000000) |
| | `keyframeInterval` | 1–1000, the most frames between keyframes (250) |
| | `bFrames` | `true` or `false`: reordered frames compress better; turn them off for players that cannot decode them (`true`). Baseline never has them |
| | `hardware` | `true` to use the Mac's media engine when it has one, or `false` for VideoToolbox's software encoder (`true`) |
| `avfoundation/hevc` | `rateControl`, `quality`, `bitrate`, `keyframeInterval`, `bFrames`, `hardware` | as for `avfoundation/h264` |
| | `bitDepth` | `8` for Main, or `10` for Main 10 (`8`) |
| `avfoundation/prores` | `profile` | `4444`, or `hq` for 422 HQ without alpha (`4444`) |
| `avfoundation/aac` | `bitrate` | 32000–320000 bits per second (192000) |

With `hardware=true`, VideoToolbox uses its software encoder when the Mac has no media engine for the codec, as in a virtual Mac. VideoToolbox's software H.264 encoder has no constant quality mode, so `avfoundation/h264` with `hardware=false` needs `rateControl=bitrate`: with the default `rateControl=quality` the export fails with `invalid_option`. Its software HEVC encoder takes both rate controls and 10-bit. On an Apple M4, the software HEVC encoder took about ten times as long as the media engine, longer than x264 with its defaults, for files about 11% smaller at about the same quality; the software H.264 encoder, at the same bitrate as the media engine, took about as long at 1080p and about 1.7 times as long at 4K, at slightly lower quality.

AudioToolbox takes fewer bitrates than the setting's range, depending on the sample rate and the channels: at 44.1 and 48 kHz, 32000–256000 for mono and 64000–320000 for stereo, and less at lower rates. A bitrate outside them fails with `invalid_option` when the encoder opens, once the soundtrack is mixed, and the message gives the range. The default, 192000, is too high for stereo below 32 kHz and for mono below 44.1 kHz, so give a soundtrack mixed at such a rate a lower `bitrate`. The muxers keep their defaults, `faststart` among them, as FFmpeg's do.

`avfoundation/mov` writes AAC by default, where `ffmpeg/mov` writes PCM; give `--audio-encoder ffmpeg/pcm` for PCM. `--loop` works with both muxers: the lead-in and AAC's own delay are hidden so that FFmpeg-based players and Apple's play the sound from the same sample. Colors are BT.709 with limited range and tagged, as with FFmpeg. When VideoToolbox on a Mac has no encoder for a codec, the component reports that it does not work here (`VideoToolbox has no HEVC encoder on this Mac`), and naming it fails with `component_unavailable`; `--list-components --check` shows which work.

The plugin also has a decoder, `avfoundation/avfoundation`, for MP4, MOV, and M4A files. FFmpeg's decoder goes first, so it reads only the files FFmpeg cannot, or every such file when the `ffmpeg` plugin is turned off. It takes AVFoundation's own conversion to BT.709 colors, so an HDR video read through it is not tone-mapped as FFmpeg's decoder does it and can look different.

```sh title="Export HEVC with VideoToolbox"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --muxer avfoundation/mp4 --video-encoder avfoundation/hevc --video-option quality=80 --audio-option bitrate=256000 first-scene.tsx output.mp4
```

The MCP `export_video` tool and `@celesta.studio/exporter` take the same names: `"muxer": "avfoundation/mp4"` and `"videoEncoder": { "id": "avfoundation/hevc", "options": { "quality": 80 } }`.

## Media Foundation components on Windows

The Windows app also comes with the `mediafoundation` media plugin. It encodes H.264, HEVC, and AAC with Windows' own Media Foundation, on the GPU's video encoder where Windows has one. It has no muxer of its own: its encoders write into another plugin's container, which the output's extension picks as usual (`ffmpeg/mp4` for `.mp4`, `ffmpeg/mov` for `.mov`) or `--muxer` names. Its H.264 encoder is the default for MP4 and outranks a user-installed x264 plugin. FFmpeg keeps the default muxer and AAC encoder. Select the other native components explicitly, with `--video-encoder` and `--audio-encoder` or in an export preset (`"video": { "component": "mediafoundation/hevc" }`), so `--video-encoder mediafoundation/hevc` alone writes Media Foundation's HEVC into `ffmpeg/mp4` with `ffmpeg/aac`. The app's export page lists them among the video and audio encoders. The plugin runs on Windows only; macOS and Linux do not have it.

| Component | Kind | Writes |
| --- | --- | --- |
| `mediafoundation/h264` | Video encoder | H.264 |
| `mediafoundation/hevc` | Video encoder | HEVC, 8-bit or 10-bit |
| `mediafoundation/aac` | Audio encoder | AAC at 44.1 or 48 kHz |

On an NVIDIA GeForce RTX 4070, the GPU's H.264 and HEVC encoders exported a 4K film about twice as fast as x264 with its defaults. At their own defaults, their files came out about 15% smaller than x264's at slightly lower quality, and about the same size at 1080p. Microsoft's software encoders (`hardware=false`) took longer than the GPU's and wrote files 10–54% larger than x264's.

Their settings in this release (`--describe mediafoundation/hevc` shows them too):

| Component | Key | Values (default) |
| --- | --- | --- |
| `mediafoundation/h264` | `profile` | `high`, `main`, or `baseline` (`high`) |
| | `rateControl` | `quality` for constant quality or `bitrate` for an average bitrate (`quality`) |
| | `quality` | 0–100, with `rateControl=quality`; higher is better quality and larger, and 0 encodes as 1, the lowest Microsoft's encoders take (70) |
| | `bitrate` | bits per second, at least 100000, with `rateControl=bitrate` (8000000) |
| | `keyframeInterval` | 1–1000, the most frames between keyframes (250) |
| | `bFrames` | `true` or `false`: reordered frames compress better; turn them off for players that cannot decode them (`true`). Baseline never has them |
| | `hardware` | `true` to use the GPU's encoder when Windows has one, or `false` for Microsoft's software encoder (`true`) |
| `mediafoundation/hevc` | `rateControl`, `quality`, `bitrate`, `keyframeInterval`, `bFrames`, `hardware` | as for `mediafoundation/h264` |
| | `bitDepth` | `8` for Main, or `10` for Main 10 (`8`) |
| `mediafoundation/aac` | `bitrate` | `96000`, `128000`, `160000`, or `192000` bits per second (`192000`) |

`bFrames` asks for reordered frames; an encoder that cannot make them, such as NVIDIA's, writes the video without them. When the GPU's encoder does not take the chosen `rateControl`, the export uses the next encoder Windows lists, in the end Microsoft's software one. Windows' software HEVC encoder comes with the HEVC Video Extensions from the Microsoft Store and is 8-bit only, so 10-bit HEVC needs the GPU's encoder: with `bitDepth=10` and `hardware=false` the export fails with `component_unavailable`. AAC is encoded from 16-bit samples, in mono or stereo, at 44.1 or 48 kHz; a soundtrack mixed at another rate is encoded at 48 kHz.

`--loop` works with these encoders: the lead-in, and the short silence `mediafoundation/aac` starts with, are hidden by the MP4's edit list, as FFmpeg's AAC delay is. Colors are BT.709 with limited range and tagged, as with FFmpeg; the plugin also writes the tags into the H.264 and HEVC stream itself, where Microsoft's software encoders leave them out. When Windows has no encoder for a codec, the component reports that it does not work here (`Media Foundation has no HEVC encoder on this system; install a GPU driver with one or the HEVC Video Extensions`), and naming it fails with `component_unavailable`; `--list-components --check` shows which work. On Windows Server without the Media Foundation feature, or on an N edition of Windows without the Media Feature Pack, none of them work.

The plugin also has a decoder, `mediafoundation/mediafoundation`, for MP4, MOV, and M4A files. FFmpeg's decoder goes first, so it reads only the files FFmpeg cannot, or every such file when the `ffmpeg` plugin is turned off. It takes Media Foundation's own color conversion, so an HDR video read through it is not tone-mapped as FFmpeg's decoder does it and can look different, and it drops alpha.

```sh title="Export HEVC and AAC with Media Foundation"
& "C:\path\to\Celesta\Celesta-export.exe" --react --video-encoder mediafoundation/hevc --video-option quality=80 --audio-encoder mediafoundation/aac --audio-option bitrate=160000 first-scene.tsx output.mp4
```

The MCP `export_video` tool and `@celesta.studio/exporter` take the same names: `"videoEncoder": { "id": "mediafoundation/hevc", "options": { "quality": 80 } }` and `"audioEncoder": { "id": "mediafoundation/aac", "options": { "bitrate": "160000" } }`. AAC's `bitrate` is a choice, so MCP takes it as a string.
