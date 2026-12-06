# Audio-only export (2026-12-06)

`Celesta-export … out.m4a` or `… out.wav`, the editor's export page
(**M4A · FFmpeg**, **WAV · FFmpeg**), MCP's `export_video`, and
`@celesta.studio/exporter`'s `exportVideo` write the composition's mix
alone, with no video track and no frame rendered. Issue #954, a part of
#301.

## Decisions

- **Audio-only is a muxer with no video codecs**, not a new output kind. A
  manifest muxer whose `video` is empty and whose `audio` lists a codec
  writes only audio (`normalize_muxer` in `crates/plugin-host/src/media.rs`;
  a `sequence: true` muxer still needs a video codec). Everything that
  resolves an output (presets, `--muxer`, the extension lookup, the export
  page) works unchanged, and a plugin can add other audio-only formats
  (FLAC, Opus in Ogg) with a manifest entry. This is deviation 80 of the
  media components spec.
- **The plugin side: `ffmpeg/m4a` and `ffmpeg/wav`** in the standard (LGPL)
  `plugins/ffmpeg`. `m4a` is libavformat's `ipod` muxer (brand `M4A `,
  `faststart` like MP4's, `trimsLeadingAudio`, AAC only), `wav` is
  libavformat's `wav` (no settings, `lpcm` from `ffmpeg/pcm`: `s24le` by
  default, `s16le` or `f32le` through `--audio-option format=`). Both
  muxers are in every FFmpeg build Celesta ships (the build scripts disable
  no muxer).
- **MP3 is not in this change.** The user's rule: if LAME needs a licence
  other than the standard build's, it cannot go into the standard
  `ffmpeg`; ship it as its own plugin (such as `ffmpeg-mp3`) in a separate
  PR. LAME is LGPL v2 or later, so whether it can join the LGPL 2.1
  standard build is that PR's first question.
- **The audio cannot be left out.** `--audio-encoder none` (MCP
  `audioEncoder: "none"`) for an audio-only muxer fails with the new error
  `ExportError::AudioRequired`, JSON code `audio_required`. A preset that
  says `"audio": "none"` is not an error: its audio is kept with the
  `AudioKept` resolve warning, since a preset is written for many outputs.
- **A video request is refused, a preset's video is dropped.** Naming a
  video encoder for an audio-only muxer is `incompatible_components`
  (`{muxer} writes only audio`); `--video-option` is `invalid_option`; a
  preset's video component and options are left out with the `NoVideo`
  resolve warning. Still options with an audio-only `--muxer` are
  `invalid_selection`.
- **A silent composition is written, with a warning**
  (`the composition has no sound, so the audio-only file is silent`),
  rather than failing: an empty mix is silence of the composition's length,
  as a video's would be.

## Implementation

- `ResolvedOutput.video` and `OutputPlan.video` are `Option`s; `None` means
  the muxer writes only audio. `resolve_preset_output` checks
  `entry.video.is_empty()`.
- `ExportSession` (`crates/exporter/src/encode.rs`): `encodes_video()`, and
  `open_audio_output(staged)`, which makes an `Interleaver::audio_only` (no
  video expected; audio packets go to track 0, since the audio is the
  file's only track) and records the staged path. `try_open_muxer_inner`
  builds the track list from the video when there is one, then the audio.
  `ExportedTracks.video` and `ExportedFile::Video.video` are `Option`s.
- `Exporter::encode_audio_output` (`crates/exporter/src/exporter.rs`) mixes
  the graph, applies the loudness target (`finish_mix`), and encodes it,
  with the silent warning. A project export branches to it right after the
  `Output` progress event, before dimensions are checked or a renderer is
  made, so no GPU is needed. A React export (`encode_react_audio` in
  `react_entry.rs`) evaluates the range's frames one by one with
  `sweep_react_frames`, as the video render loop does but rendering
  nothing: each frame gets the companion project's layers (so
  `<ProjectTimeline />` works), and only the range's frames are evaluated
  (so a sound declared only outside the range is not heard, as in a video
  export of that range). Its `<Audio>` and subtitle reports make the mix
  and the `--subtitles` files. The bridge's whole-composition
  `collectAudio` sweep is not used here: it evaluates every frame and
  passes no project layers. Each frame goes through
  `ReactBridge::evaluate_sound_at`, which skips the animated-image check
  (`AnimatedImages`): that check reads every `<Image>`, downloading a
  remote one, for a scene the audio-only file never draws. (Review of
  #965.)
- The report: `outputs[].video` and the `output` event's `video` are
  `null` for an audio-only file; the TS types say so
  (`packages/exporter/src/types.ts`).
- The CLI progress line reads `{muxer} · {audio}` with no video.
- The editor's export page: `DialogChoice.video` is an `Option`. A switch to
  an audio-only container sets the chosen video aside (`Chosen.video_aside`)
  and gives it back at the next video container that takes it; an audio
  choice of **None** is turned back on for the audio-only container. The
  audio select has no **None** there, and the **Video** section shows only
  "No video is exported: the container writes only audio."
- The test codec gained the audio-only muxer `celesta-test-codec/audio`
  (`.ctsa`, `lpcm`), which refuses a video track.

## Checks

- `cargo test -p celesta-exporter --lib` (resolver: an audio-only muxer has
  no video encoder; a preset's video and `"audio": "none"` give way;
  session: one audio track at index 0, `no_audio` is `AudioRequired`).
- `cargo test -p celesta-exporter --test integration` (a `.ctsa` export
  holds the mix and renders nothing; a silent one is written with the
  warning; `AudioChoice::None` is `AudioRequired`; the CLI's `--json` has
  `video: null`; `--audio-encoder none` is `audio_required`; `--frame` with
  the audio muxer is `invalid_selection`).
- `cargo test -p celesta-exporter --features runtime-tests --test runtime
  sound_alone` (a React entry's tone over a range, with its subtitles; a
  sound declared only past the range stays out; an entry with
  `<ProjectTimeline />` and a companion project exports its sound; a
  remote `<Image>` is not requested).
- `cargo test -p celesta-editor --bins export_page` (the container switch
  sets the video aside and restores it; the preset wording).
- `PKG_CONFIG_PATH=/opt/homebrew/opt/ffmpeg@8/lib/pkgconfig node
  scripts/plugins/run-cargo.mts plugins nextest -p celesta-codec-ffmpeg`
  (`audio_only_files_hold_the_mix_alone`: `.m4a` is AAC in an `M4A ` file,
  `.wav` 24-bit PCM, each about a second and with no video stream;
  `an_m4a_takes_aac_and_needs_it`).
- `pnpm exec tsc -p test && pnpm exec vitest run` in `packages/exporter`.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets
  --features runtime-tests -- -D warnings`, the plugins workspace's clippy
  and fmt, and `git diff --check`.

## Not done

- MP3 (see Decisions).
- WAV over 4 GiB (RF64): libavformat's `wav` muxer can write it with its
  `rf64` option, which `ffmpeg/wav` does not set.
- The editor's export page was not checked by eye: the GUI does not start
  from this session's shell.
