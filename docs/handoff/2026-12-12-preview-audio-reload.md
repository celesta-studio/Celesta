# Refresh preview audio after a same-path overwrite

## Scope

[Issue #1020](https://github.com/celesta-studio/Celesta/issues/1020) covers a
local file referenced directly by a React composition, such as
`<Audio src="./score.wav" />`. After **File → Reload**, playback and the
timeline waveform should use the replacement, including when its duration
is unchanged. Reuse cached audio for unchanged sources.

## Implementation

- A successful `apply_react_reload` already calls `refresh_audio_preview`.
  It supersedes both audio jobs, clears the old preview and requests a new
  React graph. `take_react_audio` sends that graph to the same mix worker.
  The worker previously returned PCM by path and format before checking
  whether the file had changed. The reload and cancellation paths are unchanged.
- The worker keeps one PCM and source-peaks pair per path and output format.
  It checks the disk cache's existing identity before accepting a memory
  hit. That identity includes the canonical path, file length, modification
  time, device and inode on Unix, sample rate and channel count. The decoder
  reads it once before decoding and uses it for lookup and storage so an older
  mix cannot store its samples under a subsequent overwrite's identity.
  The disk format and eviction policy are unchanged.
- A missing identity precludes reuse. A failed decode leaves no old entry.
  Muted clips skip decoding, so their waveform lookup checks for a stale
  entry separately. A fresh media backend per mix keeps path-only probes,
  including the duration used for FFmpeg padding removal, within that mix.
  Unchanged files need no plugin decode.
- As with the existing disk cache, an in-place edit that preserves every
  identity field, including size and modification time, is indistinguishable
  from an unchanged source. Remote URL downloads retain their existing policy.

## Checks

- Before the fix, both overwrite cases in `cargo test -p celesta-editor audio_reload`
  returned 0.25 for both PCM and peaks after writing 0.50.
- The regression tests rebuild the graph from a React audio descriptor and
  run the worker's mix function twice with one cache and the test codec.
  They overwrite a 48 kHz stereo PCM WAV with a one-second file at a new
  timestamp or a half-second file at the original timestamp. They check the
  mixed samples and mapped waveform, including silence after the shorter source.
  A seeded disk entry for undecodable input verifies reuse from disk and then
  memory after removing the disk cache. Removing the source must fail the mix.
- `cargo test --locked -p celesta-editor -p celesta-media -p celesta-react-bridge --quiet`
  passed all 1,334 tests on macOS (1,050 editor, 152 media, 132 bridge).
  The linker warned about the size of the editor test binary's unwind table.
- `cargo clippy --locked -p celesta-editor -p celesta-media -p celesta-react-bridge --all-targets --all-features --quiet -- -D warnings`,
  `cargo fmt --all -- --check` and `git diff --check` passed.
- The tests inspect the audio sent to playback and the waveform data sent to
  the timeline. They do not launch Node, the desktop UI or FFmpeg, or play
  through an audio device.
