# @celesta.studio/coeiroink

COEIROINK v2 mora timing, lip sync, and cached script synthesis for Celesta
React compositions; the module of the `coeiroink` plugin, imported as
`@celesta-plugin/coeiroink`. COEIROINK v2 does not serve VOICEVOX's API
(checked with engine 2.14.0), so this package does not build on
`@celesta.studio/voicevox`; it talks to COEIROINK's own `/v1/*` API.

- `prepareNarration(lines, options)`: synthesizes each line with
  `/v1/estimate_prosody`, `/v1/predict_with_duration`, and `/v1/process`,
  and caches it like VOICEVOX's `prepareNarration`. A speaker is a
  `speakerUuid` and a `styleId`; `baseUrl` defaults to
  `http://127.0.0.1:50032` (`COEIROINK_DEFAULT_URL`). `/v1/process` is asked
  to trim no silence, so the WAV is the predicted voice between
  `prePhonemeLength` and `postPhonemeLength` of silence; `pauseLength` and
  the trim buffers are refused at the `config` stage.
- `timingFromCoeiroink(synthesis)`: a `SpeechTiming` from the predicted
  mora durations, exact to the sample.
- `lipSyncFromCoeiroink(synthesis)` or `lipSyncFromCoeiroink(timing)`.

```sh
pnpm install
pnpm run build:runtime
pnpm --dir externals/coeiroink/js run test
```

The tests use `test/fixtures/coeiroink-engine.json`, which
`scripts/make-fixtures.mjs` records from a running COEIROINK v2 engine:
prosodies, mora durations, and the lengths of the predicted and processed
WAVs, not the voices themselves. See
[`docs/handoff/2026-12-05-coeiroink.md`](../../../docs/handoff/2026-12-05-coeiroink.md).
