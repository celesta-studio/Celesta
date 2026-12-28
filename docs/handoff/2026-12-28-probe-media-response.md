# Media probe response out of the bridge startup (2026-12-28)

## Scope

`ReactBridge::spawn_with_options` built the `probeMedia` answer inline, while
`measureText` and `decodeAudio` in the same `match` call a function. Move it
to `probe.rs` with no change to the messages the runtime receives.

## Changes

- `probe_media_response` builds the answer, as `decode_audio_response` does.
  Its private `probe_media` resolves the path, tries `probe_animation`, and
  then asks the media backend. A failed `probe_animation` still falls through
  to the backend, and an unresolved path still reaches neither.
- A unit test covers the error answer. The runtime tests
  `prepare_can_preload_media_metadata` and
  `animated_images_report_their_length_and_play` cover the other two.

## Checks

```sh
cargo fmt --all --check
cargo clippy -p celesta-react-bridge --all-targets --features runtime-tests --locked -- -D warnings
cargo nextest run -p celesta-react-bridge --features runtime-tests --locked
```

The last needs `pnpm run build:runtime` first. All passed on Linux.
