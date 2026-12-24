# Licensing


Celesta's own source code is declared under MIT OR Apache-2.0. The root
`LICENSE-MIT` and `LICENSE-APACHE` apply to that source. Third-party FFmpeg
license texts live with the relevant plugins and describe their linked builds.

Celesta's executables (the app, `celesta-exporter`, `Celesta-mcp`, and `Celesta-cli`) link
no FFmpeg. Video and audio files are read and written by a separate program,
the media plugin `celesta-codec-ffmpeg`, which Celesta starts and talks to
through its documented plugin protocol. Requests and answers, including audio
samples and encoded packets, go over standard input and output. Raw video
frames (both decoded frames and frames to encode) can instead go through shared
memory between Celesta and the plugin. When shared memory is unavailable, turned
off, or declined, or when a frame does not fit in it, raw video frames also go
over standard input and output. The executables are distributed under MIT OR
Apache-2.0 alone.

Of the FFmpeg builds, app packages ship only `ffmpeg`, a standard LGPL build
for decoding, ProRes, VP9, AV1, AAC, Opus, PCM, MP3 and muxing (libopus, libvpx,
and SVT-AV1 are BSD licensed and LAME is LGPL 2.0 or later, so the build stays
LGPL). On Linux it can also encode H.264 on the GPU, through NVENC or VA-API.
The one optional encoder,
`ffmpeg-x264`, is a separate ZIP download on the
[release page](https://github.com/celesta-studio/Celesta/releases/latest), needed for
software H.264 encoding on Linux outside the [Docker image](../packaging/linux/README.md),
which bundles both plugins. When installing the ZIP, copy the extracted plugin
folder into the user plugin folder and allow it in Celesta; see the
[plugin guide](https://celesta.natsuneko.cat/en/docs/media-plugins/#optional-codec-downloads).
The standard package can read H.264 files and export ProRes/MOV and WebM
without it.
`ffmpeg-x264` alone links GPL FFmpeg with libx264 and provides H.264 encoding;
its program is distributed under GPL-2.0-or-later, with
[`LICENSE-GPL-2.0`](../plugins/ffmpeg-x264/LICENSE-GPL-2.0) and the
[corresponding-source offer](../packaging/GPL-SOURCE-OFFER.md) in its own folder.
The LGPL plugin includes [`LICENSE-LGPL-2.1`](../plugins/ffmpeg/LICENSE-LGPL-2.1) and its
[source and relinking notice](../packaging/FFMPEG-SOURCE.md). Their Celesta source
remains MIT OR Apache-2.0. Each plugin has its own native FFmpeg prefix and
process. GPL H.264 encoding is provided by `ffmpeg-x264`;
H.264 decoding, ProRes, and WebM need no optional plugin. See the
[build guide](https://celesta.natsuneko.cat/en/docs/build-from-source/) for native
library setup. A system FFmpeg 8.1.x, including a GPL build, works for local use.
Distribution builds use `--distribution` to enforce the separate license profiles.
macOS and Windows also bundle their system-codec plugins, whose H.264 encoders
can write MP4 without x264; explicitly name `ffmpeg-x264/libx264` to select it.
