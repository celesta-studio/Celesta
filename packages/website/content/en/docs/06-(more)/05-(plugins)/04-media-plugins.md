Celesta's executables link no FFmpeg. Of the two FFmpeg builds, app packages
bundle only standard `ffmpeg` (LGPL): decoding, ProRes,
VP9, AAC, Opus, PCM and MP4/MOV/WebM muxing. An optional download adds
`ffmpeg-x264/libx264` (GPL H.264). The Linux Docker image bundles both plugins
and can export MP4 without the download. The base package can decode H.264 and
export ProRes/MOV and WebM (VP9 with alpha, Opus) without addons.

macOS also bundles `avfoundation`, and Windows `mediafoundation`, using their
system media frameworks under MIT/Apache-2.0. Their H.264 encoders outrank a
user-installed x264 download and provide default MP4 video when available;
the standard FFmpeg plugin supplies the muxer and AAC. On Linux, MP4 needs
`ffmpeg-x264`. Explicitly name `ffmpeg-x264/libx264` to choose it on any OS.
See the [export guide](/en/docs/export/).

Only `ffmpeg/libx264` moved: presets and commands that name it must use
`ffmpeg-x264/libx264`, which has no alias. `ffmpeg/opus` and `ffmpeg/vp9` keep
the IDs they had in earlier releases. Local builds may link a system FFmpeg
8.1.x, including GPL. Distribution builds check the license explicitly; the
optional program also rejects a build missing libx264. See [Build from source](/en/docs/build-from-source/).

## Optional codec downloads

Open the [release downloads](celesta:download/all) for your Celesta version and
choose the ZIP matching your OS and CPU architecture:

| Download | Adds | Needed for |
| --- | --- | --- |
| `ffmpeg-x264` | `ffmpeg-x264/libx264` (GPL) | libx264 H.264; required for MP4 on Linux |

Files are named `Celesta-plugin-ffmpeg-x264-<version>-<os>-<arch>.zip`
(for example `Celesta-plugin-ffmpeg-x264-0.10.0-macos-arm64.zip`). Use the same
release as the app. The ZIP contains one `ffmpeg-x264` folder with its
manifest, executable, native libraries and license notices; no separate FFmpeg
installation is needed.
From the release after 0.10.0, the Linux x64 download needs glibc 2.35 or
later: Ubuntu 22.04 LTS, Debian 12 or a later release. The 0.10.0 download
needs glibc 2.38 (Ubuntu 24.04 or later).

Extract it and copy the entire folder into your user plugin folder listed
above. Keep all files together. Open Celesta, choose **Reload Plugins** and
allow the added plugin when prompted. For command-line use, allow it in the
app first, pass `--allow-plugin ffmpeg-x264`, or pass its parent folder with
`--plugin-dir`.

Linux MP4 needs x264. macOS/Windows can use bundled native H.264. WebM needs
no download. Without an H.264 encoder, choose **QuickTime · ffmpeg** for
ProRes/MOV or **WebM · ffmpeg** for VP9, or export still images. Media decoding stays in the standard plugin. Browser
MP4 export uses WebCodecs and does not use these native plugins.

For other codecs and containers, the standard `ffmpeg` components take priority;
native components are used when explicitly named. H.264 is the exception:
AVFoundation and Media Foundation provide the default MP4 video when available.
Their decoders read files that FFmpeg cannot (see
[AVFoundation components on macOS](/en/docs/export-settings/#avfoundation-components-on-macos)
and [Media Foundation components on Windows](/en/docs/export-settings/#media-foundation-components-on-windows)).

A media plugin's manifest has `"roles": ["media"]` and `"protocol": 2`, and lists the components the plugin offers under `media`, each with an `id` and a `name` to show:

- `decoders` read files. Each lists the file types it reads in `extensions` (without the dot).
- `videoEncoders` and `audioEncoders` compress pictures and sound. Each lists the codecs it writes in `codecs`, as the part of a WebCodecs codec string before its first dot (`avc1` for H.264, `mp4a` for AAC), and a video encoder may list the pixel formats it takes in `inputFormats`.
- `muxers` write files. Each lists the `extensions` it writes, the codecs it takes in `video` and `audio` (a muxer without `audio` writes no sound), the codecs it writes by default in `defaultVideo` and `defaultAudio`, and `"trimsLeadingAudio": true` when it can hide sound placed before the start, which `--loop` uses.
- `priority` is optional: a whole number, `0` when absent. Among plugins from the same place (the ones you installed, or the ones that come with Celesta), a plugin with a higher `priority` has its decoders asked first and its muxers and encoders chosen as defaults first. The `ffmpeg` plugin that comes with Celesta has `"priority": 1`, so it goes before the other plugins that come with Celesta. A `priority` that is not a whole number is skipped with a reason, and the plugin is read as `0`.

```json
{
  "id": "ffmpeg",
  "name": "FFmpeg",
  "version": "0.10.0",
  "celesta": ">=0.10.0, <0.11.0",
  "protocol": 2,
  "roles": ["media"],
  "executable": { "macos-aarch64": "bin/celesta-codec-ffmpeg" },
  "media": {
    "decoders": [
      { "id": "ffmpeg", "name": "FFmpeg", "extensions": ["mp4", "mov", "webm", "mp3", "wav"] }
    ],
    "videoEncoders": [
      { "id": "prores", "name": "ProRes", "codecs": ["ap4h"], "inputFormats": ["rgba16"] }
    ],
    "audioEncoders": [
      { "id": "aac", "name": "AAC", "codecs": ["mp4a"] }
    ],
    "muxers": [
      { "id": "mp4", "name": "MP4", "extensions": ["mp4"], "video": ["avc1"], "audio": ["mp4a"],
        "defaultVideo": "avc1", "defaultAudio": "mp4a", "trimsLeadingAudio": true }
    ]
  }
}
```

The plugin's own `name` is optional: the display name the editor's export page shows beside a component, the plugin's `id` when absent. A component's `id` follows the rules for a plugin's id (see [Write a plugin](/en/docs/plugins/#write-a-plugin)) and is not used by another component of the same kind in the same plugin; Celesta skips a component that breaks this, says why, and keeps the plugin's other components. Components are named `<plugin>/<component>`, such as `ffmpeg-x264/libx264`. When a plugin runs, Celesta asks it to describe its components: whether each works on this computer (an FFmpeg built without libvpx says so for `vp9`, with the reason) and its settings. A plugin is either a media plugin or a content plugin: a manifest with both roles is skipped. A plugin made for the older `"roles": ["codec"]` is ignored, and Celesta reads no media through it: install a release of it made for your Celesta, or, in a source build, build `plugins/ffmpeg` again.

## Which decoder reads a file

Celesta uses every media plugin it may run, not only the first. To read a file, it asks the decoders that list the file's extension, in this order:

1. The decoders of plugins you installed: those from `--plugin-dir`, `CELESTA_PLUGIN_PATH`, your user plugin folder, and folders you added.
2. The decoders of the plugins that come with Celesta.
3. The decoders of a project's own plugins, once you trust the project and allow them.

Within each group, plugins with a higher `priority` go first, then plugins go in the search order above (so among the plugins that come with Celesta, `ffmpeg` goes first), and a plugin's decoders in the order its manifest lists them. A file whose extension no decoder lists, or that has none, goes to every decoder in this order. Project plugins come last, so a project's decoder gets a file only when the decoders before it that list the file's extension do not read it; a file whose extension only a project's decoders list goes to them alone. For the same reason, a project's media plugin cannot replace Celesta's bundled one: a project plugin with the id of a media plugin that comes with Celesta is not used.

When a decoder says the file is not one it reads, fails to read it, or its program does not start, Celesta asks the next one. A decoder whose program does not answer in time, or one stopped because you cancelled an export, ends the search: the file fails with that error, and no later decoder is asked. The first decoder that reads the file keeps it: its frames and audio come from that decoder from then on, and a later error there does not move on to another. A file that is known not to exist fails before any plugin starts; a path Celesta cannot check (for example, one that goes through a file as if it were a folder) is passed to the decoders. When no decoder reads a file, the error says the most it can: that the file was not found, that it has no video stream, or the first other error a decoder gave; when every decoder only said the file is not one it reads, the error names the decoders it tried, such as `no decoder could read <file> (tried ffmpeg/ffmpeg)`, and an export fails with the error code `unsupported_media`.

When a project's own plugin decodes files, the desktop app tells you: the Problems tab lists it as information, such as `my-decoder decodes 2 files in this project`, with the files, and the plugin's row in the [Plugins tab](/en/docs/plugins/#the-plugins-tab) says how many files it decodes.

## Which components write a video

An export takes its muxer from the output's extension, unless you name one with `--muxer`: the first muxer listing that extension among the plugins that come with Celesta, then among the plugins you installed, each by `priority` and then in the search order above (so `ffmpeg` goes first among the plugins that come with Celesta). Its `defaultVideo` and `defaultAudio` codecs then pick the encoders, unless you name them with `--video-encoder` and `--audio-encoder`: the first encoder that writes that codec and works on this computer, from the muxer's own plugin, then the plugins that come with Celesta, then the plugins you installed, each by `priority`. A project's own components are used only in the app, which loads the project's plugins: when you choose them on the export page, which marks them **(project)**, or when the project's [default preset](/en/docs/export-settings/#export-presets) names them (and, for its encoders, when you choose its muxer). The command line and the MCP server never load a project's plugins. `--list-components` lists every installed component, and `--describe <plugin/id>` one component's settings; see [Choosing encoders and settings](/en/docs/export-settings/#choosing-encoders-and-settings).

## With `cargo install`

Celesta also uses each media plugin program beside its own executable whose name starts with `celesta-codec-`, where `cargo install` leaves them, such as `celesta-codec-ffmpeg`, in name order. It asks each program for its manifest with `--manifest`, uses it only when none of the plugins Celesta found has the id it prints, other than a project's own, and counts it among the plugins that come with Celesta, so a project's plugin with that id cannot replace it either. It does not look there when that executable is in a Cargo build folder such as `target/release`: a source build uses the media plugin you build (see [Build from source](/en/docs/build-from-source/)). If you install Celesta with `cargo install`, install the media plugin too, so it lands beside the app; installing only `celesta-editor` or `celesta-exporter` leaves none. Until `celesta-codec-ffmpeg` is published to crates.io, install it from the repository with `cargo install --git https://github.com/celesta-studio/Celesta celesta-codec-ffmpeg` (FFmpeg 8.1.x development libraries are needed, as in [Build from source](/en/docs/build-from-source/)).

With `cargo install`, install optional encoders separately with their matching native environment, such as `celesta-codec-ffmpeg-x264`, which Celesta finds beside its executable in the same way. Installing the standard plugin alone does not add libx264 H.264 encoding. A `celesta-codec-ffmpeg-x264` built against an FFmpeg without libx264 (Fedora's `ffmpeg-free`, for example) refuses `--manifest`, so Celesta leaves it out. A program that gives no manifest counts as serving the plugin its name gives after `celesta-codec-` (`ffmpeg-x264` here), so naming `ffmpeg-x264/libx264` fails with `component_unavailable` and the reason `skipped at discovery (<program>): --manifest failed (…): <what the program said>` rather than `not installed`. Install it again against an FFmpeg with libx264. Each FFmpeg program (`celesta-codec-ffmpeg` and `celesta-codec-ffmpeg-x264`) takes only `--manifest`, `--check-build`, `--check-license`, `--help`, or `--version`, or no argument when Celesta starts it; any other argument prints its usage and exits with status 2, so a misspelled check fails rather than passing. `--help` (or `-h`) says that the program is a plugin Celesta starts as a subprocess, not a command to run by hand, and points to `celesta doctor`, `celesta export --list-components --check`, and `celesta export`; `--version` (or `-V`) prints the program's name and version. Both exit 0 without checking FFmpeg's components, so they work on a machine whose FFmpeg cannot export.

## Without a decoder

Without any media decoder, video and audio cannot be shown or exported. The Problems tab shows **No media decoder can run** and says why: a media plugin has no program for this computer, waits for your approval, or is turned off, the media plugins found declare no decoder, or none was found. With no media plugin at all, no muxer writes a video, so a video export fails at once with the error code `unsupported_output` and a hint to install the media plugin; a still export, or a video export whose media plugins have no decoder, fails with `no_decoder` when it reads a video or audio file.

## Shared memory and other FFmpeg builds

Video frames cross memory Celesta shares with the media plugin's process, which no other process or user can open, rather than the plugin's pipes, when the plugin supports it (the `ffmpeg` plugin does from Celesta 0.10): the frames a decoder sends Celesta, and the frames an export sends a video encoder. An export sends its video encoder up to three frames ahead, in shared memory or through the pipe, so Celesta renders the next frames while the plugin encodes the earlier ones; for very large frames, such as 8K, it sends fewer, so that the frames waiting stay within 256 MiB. A plugin or video encoder that does not support it and decoded frames larger than 4096×2560 go through the pipe. So do exported frames of more than about 33 megapixels (such as 8192×4320): the shared memory holds a frame in the largest format the encoder accepts (16-bit RGBA for the `ffmpeg` plugin's encoders) and stays within 256 MiB. When Celesta cannot set up the shared memory itself (the system refuses to create it or to hand it to the plugin's process), the frames go through the pipe, and Celesta prints `celesta: frames go through the pipe:` with the reason once on stderr. If a media plugin misbehaves with it, set the environment variable `CELESTA_CODEC_SHARED_MEMORY=0` where you start Celesta to keep every frame, decoded or exported, in the pipe.

For an A/B comparison of the same export, set `CELESTA_DECODE_YUV=0` before starting Celesta to request only RGBA8 decoded frames, even when the GPU path would accept YUV. Unset or any other value keeps the usual pixel-format negotiation. This does not change encoding or the plugin's RGBA conversion.

For GPU export, opaque `ffmpeg/vp9` can take YUV420P readback directly, without the plugin's RGB→YUV conversion, when the GPU supports it and is not a software renderer. VP9 with **Keep alpha** enabled (the default) and ProRes still take RGBA16. Set `CELESTA_EXPORT_YUV=0` before starting Celesta to disable YUV readback offers for every encoder: VP9 falls back to RGBA16, and x264 to RGBA8 (RGBA16 for 10-bit). Unset or any other value preserves normal negotiation. This switch does not affect decoding.

The `ffmpeg` decoder can answer NV12 or I420. On macOS, `avfoundation`, and on Windows, `mediafoundation`, can answer NV12 for offered, even-sized, upright 8-bit 4:2:0 H.264 and HEVC Main SDR video with a supported BT.601/709 matrix, BT.601/709-compatible primaries and transfer (or untagged), and left chroma siting. Other sources and RGBA-only offers keep its existing RGBA conversion; alpha, rotated, HDR and 10-bit sources do not take this NV12 path. Media Foundation disables its video processor for NV12 and verifies the negotiated matrix/range; its other sources keep the existing RGB32 reader.

To use your own build, use a separate prefix for each variant and the environment variables in [Build from source](/en/docs/build-from-source/). Build the desired plugin with `node scripts/plugins/build.mts plugins/ffmpeg-x264 --out <your user plugin folder>` (or `plugins/ffmpeg` for the standard build). The user folder is searched before bundled plugins, and the app asks before running them. Only `ffmpeg-x264` ships `LICENSE-GPL-2.0` and `GPL-SOURCE-OFFER.md`; `ffmpeg` ships `LICENSE-LGPL-2.1` and `FFMPEG-SOURCE.md`. Both builds retain `LICENSE-MIT` and `LICENSE-APACHE`. The repository root contains only Celesta's MIT/Apache license texts; FFmpeg GPL/LGPL texts live under the relevant plugin folders. In a package, they remain in each plugin's `licenses/` folder and describe the linked FFmpeg build. Update source and relinking materials to match any build you distribute.
