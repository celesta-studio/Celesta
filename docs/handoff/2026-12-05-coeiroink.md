# COEIROINK narration (2026-12-05)

Issue #946, part of #943.

## Question

Does COEIROINK v2 (and v1, if possible) answer the `/audio_query`,
`/synthesis` and `/version` that `@celesta-plugin/voicevox` uses? If so, do
synthesis, subtitle timing and lip sync work; if not, should Celesta support
its own API?

## What COEIROINK v2 does

Checked against COEIROINK v2 for macOS (engine `2.14.0`, `/v1/engine_info`,
on `http://127.0.0.1:50032`) with the one voice installed, つくよみちゃん
(`3c37646f-3881-5374-2a83-149267990abc`, style 0). The engine's sources are
not published; this is from its OpenAPI document (`/openapi.json`), the
COEIROINK app's requests, and experiments.

- **It does not serve VOICEVOX's API.** `/audio_query`, `/synthesis` and
  `/version` answer 404. The API is `/v1/*`: `estimate_prosody` (text →
  accent phrases of moras, a pause being a phrase of one `_` mora),
  `predict` / `predict_with_duration` (prosody → a 44.1 kHz WAV, and with
  `_with_duration` the WAV samples each mora and phoneme covers),
  `process` (pitch, intonation, volume, silence, output rate), and
  `synthesis` (predict + process, WAV only). A voice is a `speakerUuid` and a
  `styleId` (style ids alone may collide between speakers).
- **`moraDurations` place every phoneme exactly.** They are contiguous,
  cover the predicted WAV from sample 0 to its end (a 512-sample grid at
  44.1 kHz) with a leading and trailing `pau`, and every `_` of the prosody
  is a `pau`; at speeds 0.7 and 1.5 too. Phoneme names are VOICEVOX's
  (`k`, `ky`, `ch`, `N`, `cl`, `pau`). No interrogative upspeak.
- **`/v1/process` trims silence by loudness.** With the app's defaults
  (`startTrimBuffer` 0, `endTrimBuffer` 0.1, `pauseStartTrimBuffer` 0.1,
  `pauseEndTrimBuffer` 0) the silence before, after and inside pauses is cut
  to those lengths, from the samples, not the durations: with every buffer
  0 and `pauseLength` 0, a line kept up to 3072 samples of its `pau`s or
  lost up to 3584 samples of the moras next to them (a `k` closure). `pauseLength` then adds that much silence
  to each pause, at a place inside the silent stretch the durations do not
  give. So durations from the prediction do not tell where the voice is in
  a trimmed WAV.
- **Untrimmed, processing moves nothing.** With every trim buffer far
  longer than the voice (3600 s), `process` returns the predicted samples
  unchanged when nothing else is set, and otherwise exactly
  `prePhonemeLength` of silence, the predicted WAV, and `postPhonemeLength`
  of silence. Pitch, intonation, volume, `td-psola` and `resampling` keep
  the length to the sample; `world` with a pitch or intonation change pads
  the end by 5–31 samples (≤ 0.7 ms); resampling to 24000 / 48000 Hz rounds
  up by one sample.
- **Onsets.** Over 24 lines (6 texts × 4 settings including speed 0.8–1.4,
  WORLD and pitch, 24 kHz), the voice started at most 69 ms after a mora
  that follows silence (きょ: the silent closure of a `k`), never inside a
  pause, and ended at most 16 ms after the last mora. Nothing like
  SHAREVOX's 0.15–0.35 s silent onsets.
- The prediction is deterministic for a given engine and text.

COEIROINK v1 (a VOICEVOX-engine fork on port 50031) is not installed here
and was not checked.

So COEIROINK v2 cannot go through `@celesta.studio/voicevox` (as the
maintainer asked, an engine with another API gets its own plugin), and it
does not need WAV analysis: its own durations are exact once nothing is
trimmed.

## Change

### `@celesta.studio/coeiroink` (`packages/coeiroink`, plugin `coeiroink`)

Independent of `@celesta.studio/voicevox`; depends on
`@celesta.studio/character` (peer) only.

- `prepareNarration(lines, options)`: VOICEVOX's lines, options (`cacheDir`,
  `concurrency`, `timeout`, `signal`, `revision`, `refresh`), cache layout
  (`<key>.wav` committed by `<key>.json`) and error shape, with a
  COEIROINK request flow: `estimate_prosody` → `predict_with_duration`
  (`speedScale`) → `process` (`volumeScale` 1, `pitchScale` 0,
  `intonationScale` 1, `prePhonemeLength` 0, `postPhonemeLength` 0,
  `outputSamplingRate` = the predicted rate, optional
  `processingAlgorithm`, every trim buffer 3600). A speaker is
  `{ speakerUuid, styleId, settings?, revision?, baseUrl? }`; `baseUrl`
  defaults to `COEIROINK_DEFAULT_URL`, `http://127.0.0.1:50032`.
  `pauseLength` and the four trim buffers fail at `config` with a hint;
  unknown settings fail naming the known ones. Stages: `config`,
  `prosody`, `predict`, `process`, `write`. Each new WAV is checked: the
  durations must cover the predicted WAV, and the processed WAV must be
  `pre + predicted + post` within 10 ms, else `process` fails (an engine
  that changed how it processes). The entry's JSON keeps
  `synthesis` (`prosodyDetail`, `moraDurations`, `sampleRate`, pre/post) and
  the engine's `/v1/engine_info` version. Cache keys hold `coeiroink`, the
  text, `speakerUuid`, `styleId`, the sorted settings and the revisions.
- `timingFromCoeiroink(synthesis)`: a `SpeechTiming` (`exact: true`) built
  by walking the prosody and the durations together; a `_` pause becomes
  the previous accent phrase's `pause`; leading / trailing `pau` plus
  pre / post are `sil`. Mora `text` is the engine's hiragana. Throws when the
  durations have gaps or do not match the prosody.
- `lipSyncFromCoeiroink(synthesis | timing)`: `lipSyncFromSpeechTiming`.
- The result types are named as VOICEVOX's (`NarrationError`,
  `NarratedLine`, `NarrationAsset`, `NarrationStage`), but are this
  package's own: `NarrationAsset` has `synthesis` where VOICEVOX's has
  `query`, and there is no `interrogativeUpspeak`.

What this gives up: the COEIROINK app's silence trimming. A line keeps the
predicted ~0.1–0.25 s at each end and its predicted pause lengths, so it can
sound slightly longer than the app's. If that matters, a later change could
trim the processed WAV itself at the `pau` boundaries it knows.

### Elsewhere

- `@celesta.studio/voicevox`'s `query.ts` comment: COEIROINK v2 does not
  share VOICEVOX's API.
- Registered like `sharevox`: `plugins/coeiroink`, `FOLLOWS_CELESTA`,
  `COMPONENTS` in `package-media-plugins.py`, `plugin-release.yml`, and
  their tests.
- Docs: new `04-(packages)/06-coeiroink` page (en/ja); lottie and score
  move to 07 / 08; the dialogue guide, the VOICEVOX page and the plugin
  list mention it. Agent Skill: package table row and a COEIROINK section
  in `references/dialogue.md`.

## Tests and checks

- `packages/coeiroink`: 36 tests. `test/fixtures/coeiroink-engine.json` is
  recorded from engine 2.14.0 by `scripts/make-fixtures.mjs` (prosodies,
  durations, predicted and processed WAV lengths for plain text, pauses,
  っ/ん, speed 1.5 and 0.7, pre/post silence, WORLD with pitch, 24 kHz). They
  cover the timing's length against every recorded processed WAV, the
  phoneme coverage, pause attachment, the added silence, mismatched
  durations, the lip sync, the requests' bodies, the cache and its key,
  the config errors (an unparsable `baseUrl` included), an engine error, a trimmed WAV and mismatched
  durations refused, and the unreachable-engine message.
- `scripts/plugins` 312 (with the mbx cargo shim on `PATH`; one test failed
  once in a cold 12-minute run and passed on the rerun),
  `scripts/test_package_media_plugins.py` 20, `packages/website` 57: pass.
- Live, against COEIROINK v2: 24 lines synthesized with every length check
  passing and 24/24 cache hits on the rerun; the built plugin bundle
  imports only `@celesta.studio/character` and `node:*`; the CLI with
  `CELESTA_PLUGIN_PATH=plugins/dist` synthesized a line in `prepare()` with
  no warning, and the mouth was closed in the leading silence (0.1 s), `o`
  in こ (0.44 s), closed in the pause (1.07 s); the registry `any.zip`
  packaged.

Not checked: COEIROINK v1, other COEIROINK voices, Windows / Linux builds
of COEIROINK, the GPUI editor preview, the release workflow on CI, and a
desktop export.
