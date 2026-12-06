---
name: celesta-coeiroink
description: Synthesize narration and character dialogue with a local COEIROINK v2 engine and lip-sync mouths to its predicted mora timing. Use when a Celesta project imports `@celesta-plugin/coeiroink` (prepareNarration, timingFromCoeiroink, lipSyncFromCoeiroink) or uses COEIROINK voices.
---

# COEIROINK for Celesta (`@celesta-plugin/coeiroink`)

Characters, subtitles, timing a script from its voices, voice folders and ducking are engine-neutral and live in the core `celesta` skill (its dialogue reference); this skill covers only what is COEIROINK-specific. Add the plugin with `celesta plugin add coeiroink`; **never `npm install` it**.

The shared narration details (lines, options, cache, errors) are written once in the `celesta-voicevox` skill; it arrives with `celesta plugin add voicevox`, or ask for the `voicevox` plugin's docs.

COEIROINK v2 (default port **50032**, served while the COEIROINK app is
open) does **not** serve VOICEVOX's API: no `/audio_query`, `/synthesis`,
or `/version`, so `@celesta-plugin/voicevox` cannot use it. Use
`@celesta-plugin/coeiroink`, its own plugin (no VOICEVOX dependency),
which calls `/v1/estimate_prosody`, `/v1/predict_with_duration` (the voice
plus the WAV samples each mora covers), and `/v1/process` (checked on
engine 2.14.0). A voice is a `speakerUuid` **and** a `styleId`, both from
`GET /v1/speakers`:

```ts
import { prepareNarration } from '@celesta-plugin/coeiroink';

export async function prepare() {
  const lines = await prepareNarration(SCRIPT, {
    speakers: {
      // つくよみちゃん; baseUrl defaults to http://127.0.0.1:50032
      tsukuyomi: { speakerUuid: '3c37646f-3881-5374-2a83-149267990abc', styleId: 0, settings: { speedScale: 1.1 } },
    },
  });
  plan = await planDialogue(lines, { fps: 30 });
}
```

Same lines, options (`cacheDir`, `concurrency`, `timeout`, `signal`,
`revision`, `refresh`), cache layout, and `line.narration` shape as
VOICEVOX's `prepareNarration()` (the `celesta-voicevox` skill), except:

- A voice's sound is `settings` (not `query`): `speedScale` (1),
  `pitchScale` (0), `intonationScale` (1), `volumeScale` (1),
  `prePhonemeLength` (0), `postPhonemeLength` (0), `outputSamplingRate`
  (44100), `processingAlgorithm` (`'td-psola' | 'world' | 'resampling'`).
  A line's `voice.settings` merges field by field.
- The COEIROINK app trims silence by loudness; that would move the voice
  off its predicted times, so the plugin never trims: each line keeps the
  predicted ~0.1–0.25 s of silence at each end and predicted pause lengths
  (it can sound slightly longer than in the app). `pauseLength` and the
  trim buffers fail at the `config` stage; lengthen pauses with `gap` or
  `speedScale`.
- The timing and mouth come from the predicted mora durations:
  `exact: true`, to the sample at every setting. Each new WAV's length is
  checked against the prediction (fails at `process` otherwise).
- `NarrationError` stages: `config`, `prosody`, `predict`, `process`,
  `write`. `line.narration.synthesis` (not `query`) holds the prosody,
  mora durations, predicted sample rate, and added silence;
  `timingFromCoeiroink(synthesis)` and `lipSyncFromCoeiroink(synthesis |
  timing)` read it. Mora `text` is hiragana ('こ'); a COEIROINK pause
  (its own accent phrase in the prosody) becomes the previous phrase's
  `pause`.

No interrogative upspeak (COEIROINK has none); COEIROINK v1 (port 50031)
was not checked.
