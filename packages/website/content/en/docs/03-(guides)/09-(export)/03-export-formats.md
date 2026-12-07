Besides an ordinary MP4, Celesta exports videos that loop without a seam, animated GIFs, the soundtrack alone, video with a transparent background, and still images.

## Videos that play on repeat

Shorts and TikTok play a video on repeat. When its last frame runs into its first, add `--loop` so the sound does too. An AAC encoder starts from silence, so without it a hit on the first frame, such as a kick, comes out smeared for about 10 ms, and the player repeats that on every pass. With `--loop`, the encoder first takes the end of the soundtrack, and the MP4's edit list hides that lead-in: the sound still lasts exactly as long as the video. The soundtrack itself must loop, with anything that rings past the end mixed into the start. `--loop` is accepted for any video: MP4 and MOV hide the lead-in, while a muxer that cannot hide it, such as WebM's, ignores `--loop`. A `.mov`'s PCM audio loops without it, since PCM has no encoder delay.

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Export a video that plays on repeat"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --loop first-scene.tsx loop.mp4
```

:::
:::tab[Windows]

```sh title="Export a video that plays on repeat"
& "C:\path\to\Celesta\Celesta-export.exe" --react --loop first-scene.tsx loop.mp4
```

:::
::::

## Animated GIF

A `.gif` output is an animated GIF, for a short loop in a README or a post. Celesta writes it itself, with the built-in encoder `builtin/gif` and muxer `builtin/gifFile`, so it needs no media plugin. A GIF has no sound: the soundtrack is left out, and `--loudness` warns that there is no audio. In the app, choose **GIF · Built-in** as the export page's **Container**; its settings are in the **Video** section.

```sh
Celesta-export --react loop.tsx loop.gif
Celesta-export --react loop.tsx loop.gif --video-option scale=50 --video-option frameRate=25
Celesta-export --react badge.tsx badge.gif --video-option transparent=true
```

| Setting | Values | Default |
| --- | --- | --- |
| `frameRate` | `source`, `50`, `30`, `25`, `24`, `20`, `15`, `12`, `10`, `5` | `source`: every frame up to 50 fps, every second (or third, …) frame above it |
| `scale` | 1–100 (%) | 100 |
| `palette` | `global` (one for the whole GIF), `frame` (one per frame) | `global` |
| `colors` | 2–256 | 256, one of them kept for transparency |
| `dither` | `true`, `false` | `true` (Floyd–Steinberg) |
| `plays` | 0–65536; 0 plays forever | 0 |
| `transparent` | `true`, `false` | `false` |

- GIF times frames in hundredths of a second, and browsers play a frame shorter than 2 hundredths at 10, so a GIF plays at 50 fps at most, and no frame is kept less than 2 hundredths after the one before. Delays are rounded on each frame's time, so 30 fps alternates 3 and 4 hundredths and the GIF keeps the composition's length.
- A frame identical to the one before is folded into it, which then lasts longer. With `palette=global`, each frame stores only the rectangle that changed, so a still background costs almost nothing; with `palette=frame`, each frame is stored whole, because its palette shows an unchanged pixel in a different colour than the palette before.
- A frame with no more colours than the palette holds keeps them exactly; otherwise the palette is learned from the pixels (NeuQuant). `palette=global` keeps colours steady from frame to frame and makes the smallest files, but holds every frame in memory until the end; `palette=frame` writes each frame as it comes and suits scenes whose colours change.
- `scale` sets the GIF's size from the composition's (rendered at full size, then scaled down); a GIF holds at most 65535 pixels on a side.
- `transparent=true` keeps what nothing draws on transparent. GIF transparency is one bit: a pixel with alpha under 128 is transparent, the rest opaque, so soft edges come out hard. Each frame then clears the one before and is stored whole.
- `--loop` changes nothing for a GIF, which has no sound; whether it repeats is `plays`.
- The export warns when the GIF will be long or large (over 30 seconds, or over 100 million pixels across its frames) and when a global palette would hold over 1 GB of frames. Lower `scale` or `frameRate`, or export a span with `--from` and `--to`.
- Presets take it like any other output: `{ "name": "README loop", "muxer": "builtin/gifFile", "video": { "options": { "scale": 50, "frameRate": "25" } } }`. `--describe builtin/gif` lists the settings, and the `--json` result's video is `{"component": "builtin/gif", "codec": "gif"}`.
- Animated WebP and APNG are not written yet: `.webp` and `.png` still need a frame selection.

## Audio only

A `.m4a`, `.wav`, or `.mp3` output holds the soundtrack alone: the composition's mix over the exported range, with no video. `.m4a` is AAC (`ffmpeg/m4a` with `ffmpeg/aac`), `.wav` is 24-bit PCM (`ffmpeg/wav` with `ffmpeg/pcm`; `--audio-option format=s16le` or `format=f32le` for 16-bit integer or 32-bit float), and `.mp3` is MP3 encoded by LAME at a constant 192 kbit/s (`ffmpeg/mp3` with `ffmpeg/libmp3lame`; `--audio-option bitrate=320000` for another bitrate, at most 320 kbit/s). No frame is rendered, so it needs no GPU and takes far less time than a video of the same length. In the app, choose **M4A · FFmpeg**, **WAV · FFmpeg**, or **MP3 · FFmpeg** as the export page's **Container**.

```sh
Celesta-export --react film.tsx soundtrack.m4a
Celesta-export --react film.tsx soundtrack.wav --loudness streaming
Celesta-export --react film.tsx narration.wav --from 10 --to 40 --subtitles narration.srt
Celesta-export --react film.tsx soundtrack.mp3 --audio-option bitrate=320000
```

- `--from` and `--to`, `--loudness`, `--true-peak`, `--peak-handling`, and `--subtitles` work as they do for a video. `--loop` starts an M4A's sound from the end of the soundtrack, as an MP4's; a WAV or MP3 is written as without it.
- An MP3 holds the sound sample for sample: its LAME tag tells a player the encoder's delay and padding to leave out, as players that read the tag, FFmpeg's among them, do; a player that does not plays a few hundredths of a second of silence at either end.
- A composition with no sound is written as silence as long as the composition, with a warning.
- `--audio-encoder none` is refused with the error code `audio_required`. A video encoder or `--video-option` is refused, since the file has no video. A preset's video settings are left out, and a preset that leaves the audio out has it kept, each with a warning.
- `--frame`, `--frames`, `--every`, and `--contact-sheet` cannot write with an audio-only muxer.
- In the `--json` result, the file's `"video"` is `null`.

## Transparent video

The file extension picks the video format. A `.mp4` file is H.264 with AAC audio (see [Choosing encoders and settings](/en/docs/export-settings/#choosing-encoders-and-settings)). A `.mov` file is ProRes 4444 (`yuva444p10le`) with 24-bit PCM audio, and a `.webm` file is VP9 with alpha (`yuva420p`, CRF 20) with 48 kHz Opus audio. In the app, choose **QuickTime** or **WebM** as the export page's **Container**. On the command line, run the export command ([From the command line](/en/docs/export/#from-the-command-line)) with an output such as `overlay.mov` or `overlay.webm`. The encoder decides whether the video keeps alpha: ProRes 4444 and VP9 do, unless you give `--video-option profile=hq` or `--video-option alpha=false`, and H.264 never does.

Only areas nothing draws on are transparent, so a layer that fills the whole frame, such as a full-frame background, makes the output opaque. The alpha is straight (unassociated), and colors are converted and tagged as BT.709 (limited range).

Celesta encodes through its [media plugins](/en/docs/media-plugins/). If the plugin's FFmpeg build lacks an encoder the video needs, or an optional encoder plugin is missing (H.264 needs a native encoder or `ffmpeg-x264`), the export fails with the error code `component_unavailable` and the reason. Without a media plugin, no muxer writes the extension, and the export fails with `unsupported_output` and a hint to install one.

On Ubuntu 22.04 x86-64, the 0.10.0 Linux `ffmpeg-x264` archives from the release and the registry require a newer glibc. If 0.10.0 is the available version, [build the plugin from source](/en/docs/build-from-source/) on that system instead.

## Still frames and contact sheets

--frame / --frames selects zero-based frame numbers. Multiple frames create names such as check-000090.png. --every N selects every Nth frame of the --from/--to range (or the whole composition) and its last frame. Add --contact-sheet to place them in one labelled grid; --columns and --tile-width control its layout. Explicit frame numbers cannot be combined with --every, --from, or --to.

The file extension picks the image format, which Celesta writes with its built-in image components, so stills need no media plugin: `.png` is lossless PNG (`builtin/png`), `.jpg` or `.jpeg` is JPEG (`builtin/jpeg`), and `.webp` is WebP (`builtin/webp`), lossy unless you set `lossless=true` (below). JPEG and WebP are smaller, which suits thumbnails; `--quality` sets their quality from 1 to 100 (default 90), and PNG does not take it. By default, frames are drawn over the same opaque background as an MP4, so a JPEG, which has no alpha channel, loses nothing; `transparent=true` (below) keeps a PNG or WebP transparent. A contact sheet is at most 16384 pixels on each side, and a larger one fails with `invalid_selection` before rendering. WebP holds at most 16383 pixels on each side, so a WebP sheet 16384 pixels wide or high fails with `invalid_option`, also before rendering.

`--video-option key=value` sets the image encoder's settings, as it does a video encoder's. `--describe builtin/png` shows them:

| Component | Key | Values (default) |
| --- | --- | --- |
| `builtin/png` | `compression` | `none`, `fastest`, `fast`, `balanced`, or `high`; every level is lossless, and a smaller file takes longer to write (`balanced`) |
| | `depth` | `8`, or `16` for 16-bit PNG (`8`); a contact sheet is 8-bit only |
| | `transparent` | `true` to leave the background transparent (`false`) |
| `builtin/jpeg` | `quality` | 1–100, the same as `--quality` (90) |
| `builtin/webp` | `lossless` | `true` for lossless WebP (`false`) |
| | `quality` | 1–100, the same as `--quality`, when not lossless (90) |
| | `transparent` | as for PNG (`false`) |

Give the quality with `--quality` or `--video-option quality=`, not both. With `transparent=true`, areas nothing draws on stay transparent, as in a transparent video: the alpha is straight (unassociated), and a layer that fills the whole frame makes the image opaque. JPEG has no alpha channel, so it has no such setting. In a contact sheet, transparent areas show over a gray checkerboard, and the sheet itself is opaque.

A media plugin can add other image formats, or its own writer for these, as components. Celesta uses them only when you name them, with `--muxer` and `--video-encoder`: a muxer that writes one image, such as `builtin/image`, takes one frame or a contact sheet, and several frames need a sequence muxer, such as `builtin/imageSequence`. Stills take no export preset: `--preset`, `--preset-file`, the project's default preset, and the audio flags apply to video only. Several frames are written one at a time, so when a frame fails or the export is cancelled, the files already written stay; a single image is written only once it is whole, so a cancelled export leaves none. The MCP `render_frames` and `contact_sheet` tools and `@celesta.studio/exporter`'s `exportStills` take `muxer` and `videoEncoder` (`{ "id": "builtin/webp", "options": { "lossless": true } }`), as a video export does; a choice setting such as `depth` takes a string there (`"16"`).

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Export selected frames"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --frames 0,90 first-scene.tsx check.png
```

```sh title="Export a contact sheet"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --every 30 --contact-sheet --columns 4 --tile-width 320 first-scene.tsx sheet.png
```

```sh title="Export a JPEG thumbnail"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --frame 90 --quality 85 first-scene.tsx thumbnail.jpg
```

```sh title="Export a transparent PNG"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --frame 90 --video-option transparent=true first-scene.tsx overlay.png
```

:::
:::tab[Windows]

```sh title="Export selected frames"
& "C:\path\to\Celesta\Celesta-export.exe" --react --frames 0,90 first-scene.tsx check.png
```

```sh title="Export a contact sheet"
& "C:\path\to\Celesta\Celesta-export.exe" --react --every 30 --contact-sheet --columns 4 --tile-width 320 first-scene.tsx sheet.png
```

```sh title="Export a JPEG thumbnail"
& "C:\path\to\Celesta\Celesta-export.exe" --react --frame 90 --quality 85 first-scene.tsx thumbnail.jpg
```

```sh title="Export a transparent PNG"
& "C:\path\to\Celesta\Celesta-export.exe" --react --frame 90 --video-option transparent=true first-scene.tsx overlay.png
```

:::
::::

Add `--debug-guides` to draw a React composition's `<DebugOverlay>` and `<DebugBounds>` into the still frames or contact sheet, as the preview shows them. A video export never draws them.

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Check the safe area in a contact sheet"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --every 30 --contact-sheet --debug-guides first-scene.tsx sheet.png
```

:::
:::tab[Windows]

```sh title="Check the safe area in a contact sheet"
& "C:\path\to\Celesta\Celesta-export.exe" --react --every 30 --contact-sheet --debug-guides first-scene.tsx sheet.png
```

:::
::::
