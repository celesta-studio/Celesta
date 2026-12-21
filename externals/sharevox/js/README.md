# @celesta.studio/sharevox

SHAREVOX AudioQuery timing, lip sync, and cached script synthesis for Celesta
React compositions, for SHAREVOX Engine; the module of the `sharevox` plugin,
imported as `@celesta-plugin/sharevox`. It is built on `@celesta.studio/voicevox`:
SHAREVOX synthesizes a query exactly as VOICEVOX does (the same 93.75 Hz
phoneme grid; checked with SHAREVOX 0.2.1), so this package adds only what
differs.

- `prepareNarration(lines, options)`: VOICEVOX's, through
  `prepareNarrationWith`, with `baseUrl` defaulting to
  `http://127.0.0.1:50025` (`SHAREVOX_DEFAULT_URL`), `pauseLength`,
  `pauseLengthScale`, and `katakanaEnglish` refused at the `config` stage
  (SHAREVOX has none of them), `sharevox` in the cache keys, and the lip sync
  below. A line's `kana` and `prosody` work as with VOICEVOX: SHAREVOX 0.2.1
  reads the same AquesTalk-like notation on `/accent_phrases`.
- `timingFromSharevox(query, wav, options?)`: `timingFromVoicevox` without
  `pauseLength` and `pauseLengthScale`, then, for the first mora after the
  leading silence or a pause, the start moved to where the WAV's voice
  begins when that is 50 ms or more later. Some voices (らごぱすブラック and
  ホワイト) start those moras with 0.15–0.35 s of silence.
- `lipSyncFromSharevox(query, wav, options?)` or `lipSyncFromSharevox(timing)`.

```sh
pnpm install
pnpm run build:runtime
pnpm --dir externals/sharevox/js run test
```

The tests use `test/fixtures/sharevox-engine.json`, which
`scripts/make-fixtures.mjs` records from a running SHAREVOX Engine: queries,
WAV lengths, and each voice's loudness every 5 ms, not the voices
themselves. See [`docs/handoff/2026-12-05-sharevox.md`](../../../docs/handoff/2026-12-05-sharevox.md).
