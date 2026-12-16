`@celesta-plugin/coeiroink` synthesizes a script with a local COEIROINK v2 and caches the voices, with each line's lip sync and the times of its moras, phonemes, and pauses. Dialogue components and LipSyncTrack are in `@celesta.studio/character`.

> [!NOTE]
> **Add the plugin**
> `@celesta-plugin/coeiroink` is a first-party plugin from Celesta's [plugin registry](/en/docs/plugin-registry/). Add it to the project with the `celesta` command, which declares it in `celesta.config.json`, locks it in `celesta.lock`, and downloads it:
>
> ```sh
> celesta plugin add coeiroink
> ```
>
> The plugin's versions follow Celesta's; on a pre-release of Celesta, name that version, as in `celesta plugin add coeiroink@0.12.0-alpha.1`. It is in the registry from Celesta 0.12.0. To try changes that are not released yet, build it from a checkout with `node scripts/plugins/build.mts externals/coeiroink` and pass `--plugin-dir externals/dist` to `Celesta-export`, or put that folder in `CELESTA_PLUGIN_PATH`.

The browser playground does not support it.

## COEIROINK and VOICEVOX

COEIROINK v2 does not serve VOICEVOX's API (`/audio_query`, `/synthesis`), so [@celesta-plugin/voicevox](/en/docs/voicevox/) cannot synthesize with it. This plugin uses COEIROINK's own API, checked with COEIROINK v2 (engine 2.14.0):

- The engine reads the text, then predicts the voice together with the stretch of the WAV each mora covers. The lip sync and mora times come from those stretches, so they match the WAV to the sample (`exact: true`), at any speed, pitch, intonation, volume, processing algorithm, or output rate.
- The COEIROINK app cuts the silence before, after, and inside pauses to a fixed length, by how loud the voice is. That would move the voice away from its predicted times, so this plugin keeps the engine's own silence instead: each line starts and ends with the short silence the voice was predicted with (about 0.1 to 0.25 s), and its pauses are as long as predicted. A line can therefore sound slightly longer than the same text in the app. `prePhonemeLength` and `postPhonemeLength` add silence to that; there is no `pauseLength`.
- A voice is named by its speaker's `speakerUuid` and a `styleId`, not a style id alone.
- The default port is 50032 (VOICEVOX: 50021).

COEIROINK v1, which served a VOICEVOX-like API on port 50031, was not checked.

## Synthesize a script

Call prepareNarration(lines, options) in prepare() to have COEIROINK read each line. Start the COEIROINK app before the first preview; Celesta does not install or start it. Find a voice's `speakerUuid` and `styleId` with the engine's `GET /v1/speakers`:

```sh
curl http://127.0.0.1:50032/v1/speakers
```

```tsx
import { planDialogue } from '@celesta.studio/character';
import { prepareNarration } from '@celesta-plugin/coeiroink';

export async function prepare() {
  const lines = await prepareNarration([
    { id: 'intro', speaker: 'tsukuyomi', text: 'こんにちは、今日はいい天気ですね。' },
    { id: 'reply', speaker: 'tsukuyomi', text: '本当ですか？', expression: 'surprised', voice: { settings: { pitchScale: 0.05 } } },
  ], {
    speakers: {
      tsukuyomi: { speakerUuid: '3c37646f-3881-5374-2a83-149267990abc', styleId: 0, settings: { speedScale: 1.1 } },
    },
    cacheDir: './.celesta/voices',
  });
  plan = await planDialogue(lines, { fps: 30 });
}
```

The lines, options, and cache work as [VOICEVOX's prepareNarration](/en/docs/voicevox/#synthesize-a-script): a cached line is read from disk without the engine, a line's `voice` overrides its speaker field by field, and `refresh` and `revision` synthesize lines again. Each line becomes `<key>.wav` and `<key>.json` in `cacheDir`; the JSON keeps what the WAV was synthesized from (`narration.synthesis`). Cache keys name the engine, so a COEIROINK voice never reuses another engine's entry. Follow the terms of each COEIROINK voice, including how to credit it.

A speaker takes:

| Field | Meaning |
| --- | --- |
| `speakerUuid`, `styleId` | The voice, from `GET /v1/speakers`. Required. |
| `baseUrl` | The engine. Defaults to `COEIROINK_DEFAULT_URL`, `http://127.0.0.1:50032`. |
| `settings` | `speedScale` (1), `pitchScale` (0), `intonationScale` (1), `volumeScale` (1), `prePhonemeLength` (0), `postPhonemeLength` (0), `outputSamplingRate` (44100), and `processingAlgorithm` (`'td-psola'`, `'world'`, or `'resampling'`; the engine's default when unset). |
| `revision` | Any string; change it after editing the engine's dictionary or updating a voice model, which the cache cannot see. |

`pauseLength` and the trim settings (`startTrimBuffer`, `endTrimBuffer`, `pauseStartTrimBuffer`, `pauseEndTrimBuffer`) fail before any request, since they would move the voice away from its predicted times. Lengthen pauses with a line's `gap`, or slow the line with `speedScale`.

A failure throws a NarrationError that names the line, its speaker, and the stage: `config`, `prosody` (`/v1/estimate_prosody`), `predict` (`/v1/predict_with_duration`), `process` (`/v1/process`), or `write`. An engine that is not running fails with “could not reach the COEIROINK engine at http://127.0.0.1:50032”. Each new WAV's length is checked against the prediction; an engine that processes differently fails at `process` rather than giving a line whose mouth and subtitles are off.

## Timing and lip sync

`line.narration.synthesis` holds the prosody, the predicted mora durations, the predicted WAV's sample rate, and the silence added around it. timingFromCoeiroink(synthesis) gives where each mora, phoneme, pause, and accent phrase falls in the WAV, and lipSyncFromCoeiroink(synthesis) the LipSyncTrack that prepareNarration already set as `line.lipSync`.

```tsx
import { timingFromCoeiroink } from '@celesta-plugin/coeiroink';

const timing = timingFromCoeiroink(lines[0].narration!.synthesis);
timing.pauses[0].start; // seconds from the start of the WAV
```

**@celesta-plugin/coeiroink**

| API | Use it for |
| --- | --- |
| `prepareNarration(lines, options)` | Synthesize and cache a script’s voices with COEIROINK v2, returning lines for planDialogue(). |
| `timingFromCoeiroink(synthesis)` | Seconds from the start of the WAV for every mora, phoneme, pause, and accent phrase. A pause, which COEIROINK gives as an accent phrase of its own, is the `pause` of the phrase before it. Throws when the mora durations are not from the prosody. |
| `lipSyncFromCoeiroink(synthesis)` | Convert a synthesis record into a LipSyncTrack, with time zero at the start of the WAV. |
| `lipSyncFromCoeiroink(timing)` | The same track from a timing already computed. |

The timing is a `SpeechTiming` from `@celesta.studio/character` with `exact: true`. Phonemes have VOICEVOX's names ('k', 'o', 'N', 'cl', 'pau', and 'sil' for the silence before and after the voice); a mora's `text` is its hiragana as COEIROINK gives it ('こ').

Exports also include COEIROINK_DEFAULT_URL, NarrationError, NarratedLine, NarrationAsset, NarrationStage, CoeiroinkNarrationLine, PrepareCoeiroinkNarrationOptions, CoeiroinkVoice, CoeiroinkVoiceSettings, CoeiroinkSettings, CoeiroinkSynthesis, CoeiroinkMoraDuration, CoeiroinkPhonemeDuration, CoeiroinkProsodyDetail, CoeiroinkProsodyMora, CoeiroinkWavRange, CoeiroinkTiming, CoeiroinkTimedMora, and CoeiroinkTimedAccentPhrase. LipSyncTrack is imported from @celesta.studio/character.
