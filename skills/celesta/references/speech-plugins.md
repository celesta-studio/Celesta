# Speech synthesis plugins, voice folders, and loudness matching

Synthesizing narration, extracting phoneme/mora timing, importing voice-tool folders, and normalizing/ducking dialogue audio in `prepare()`. Pairs with [dialogue.md](dialogue.md).

## Contents

- [Choose a voice pipeline](#choose-a-voice-pipeline)
- [VOICEVOX (@celesta-plugin/voicevox)](#voicevox-celesta-pluginvoicevox)
- [SHAREVOX (@celesta-plugin/sharevox)](#sharevox-celesta-pluginsharevox)
- [COEIROINK v2 (@celesta-plugin/coeiroink)](#coeiroink-v2-celesta-plugincoeiroink)
- [AivisSpeech (@celesta-plugin/aivis-speech)](#aivisspeech-celesta-pluginaivis-speech)
- [Shared SpeechTiming and clause/mora animation](#shared-speechtiming-and-clausemora-animation)
- [Importing WAV + TXT voice folders (importVoiceFolder)](#importing-wav--txt-voice-folders-importvoicefolder)
- [Matching voice levels and speech-gated ducking](#matching-voice-levels-and-speech-gated-ducking)

## Choose a voice pipeline

| Source | Package / Plugin | Synthesis in `prepare()` | Lip-sync & mora timing |
| --- | --- | --- | --- |
| VOICEVOX Engine (`:50021`) | `@celesta-plugin/voicevox` (`celesta plugin add voicevox`) | `prepareNarration` | Exact (`timingFromVoicevox`, `lipSyncFromVoicevox`) |
| SHAREVOX Engine (`:50025`) | `@celesta-plugin/sharevox` (`celesta plugin add sharevox`) | `prepareNarration` | Exact + post-pause WAV onset alignment (`timingFromSharevox`, `lipSyncFromSharevox`) |
| COEIROINK v2 (`:50032`) | `@celesta-plugin/coeiroink` (`celesta plugin add coeiroink`) | `prepareNarration` | Exact predicted mora durations (`timingFromCoeiroink`, `lipSyncFromCoeiroink`) |
| AivisSpeech (`:10101`) | `@celesta-plugin/aivis-speech` (`celesta plugin add aivis-speech`) | External HTTP synthesis | Query moras + WAV loudness alignment (`timingFromAivisSpeech`, `lipSyncFromAivisSpeech`) |
| VOICEROID / A.I.VOICE / Yukkuri folder | `@celesta.studio/character` | Pre-exported `.wav` + `.txt` | `importVoiceFolder` (`'waveform'` / `'amplitude'`) |
| Plain WAV recordings | `@celesta.studio/character` | Pre-recorded `.wav` | `loadDialogueLipSync` / `loadLipSync` ([dialogue.md](dialogue.md)) |

Never `npm install` `@celesta-plugin/*` packages; declare them with `celesta plugin add <id>`.

## VOICEVOX (`@celesta-plugin/voicevox`)

Synthesizes and content-address-caches lines in `./.celesta/voices` (keep out of Git). Once cached, reopening or exporting does **not** require the engine to be running:

```tsx
import { DialogueSeries, planDialogue } from '@celesta.studio/character';
import type { DialoguePlan } from '@celesta.studio/character';
import { prepareNarration } from '@celesta-plugin/voicevox';
import type { NarratedLine, NarrationLine } from '@celesta-plugin/voicevox';

const SCRIPT: NarrationLine[] = [
  { id: 'intro', speaker: 'zunda', text: 'HPが1です。', spokenText: 'エイチピーがいちです。' },
  { id: 'reply', speaker: 'metan', text: '危ないわね。', expression: 'surprised' },
];

let plan: DialoguePlan<NarratedLine>;
export async function prepare() {
  const lines = await prepareNarration(SCRIPT, {
    speakers: {
      zunda: { baseUrl: 'http://127.0.0.1:50021', styleId: 3 },
      metan: { baseUrl: 'http://127.0.0.1:50021', styleId: 2, query: { speedScale: 1.1 } },
    },
    cacheDir: './.celesta/voices',
  });
  plan = await planDialogue(lines, { fps: 30 });
}
```

- Lines that already set `audio` pass through untouched. Bump `revision` or pass `refresh: true | string[]` after changing user dictionaries or engine versions.
- Pre-synthesized query JSON + WAV: call `timingFromVoicevox(query, { interrogativeUpspeak?, frameRate? })` and `lipSyncFromVoicevox(queryOrTiming)`. Also exports `voicevoxVowelShape` and `prepareNarrationWith`.
- Accent and intonation per line: `kana` (the reading in VOICEVOX's AquesTalk-like notation, e.g. `"ゼッタイニ'/アケチャ'/ダ'メナノダ"`; every accent phrase needs one `'`) and `prosody` (`[{ match: 'ダメ', pitch: 0.2 }, { match: 'ノダ', pitch: [0, 0.4], length: 1.5 }]`, relative to the engine's moras; `nth` when `match` occurs more than once). Start from `line.narration.query.kana` and keep `spokenText` as the source of `kana`. The `celesta-voicevox` skill has the rules.
- Failures throw `NarrationError` (`lineId`, `speaker`, `stage`: `'config' | 'audio_query' | 'accent_phrases' | 'prosody' | 'synthesis' | 'write'`).

## SHAREVOX (`@celesta-plugin/sharevox`)

Bundles `@celesta-plugin/voicevox` internally (no need to add `voicevox` separately). Default `baseUrl` is `SHAREVOX_DEFAULT_URL` (`'http://127.0.0.1:50025'`):

```tsx
import { prepareNarration } from '@celesta-plugin/sharevox';

const lines = await prepareNarration(SCRIPT, {
  speakers: { black: { styleId: 21 }, ami: { styleId: 14, query: { speedScale: 1.1 } } },
});
```

- Rejects `query.pauseLength`, `query.pauseLengthScale`, and `katakanaEnglish` at `config` stage (unsupported by SHAREVOX; use line `gap` and kana `spokenText`).
- A line's `kana` and `prosody` work as with VOICEVOX (SHAREVOX 0.2.1 reads the same notation).
- Adjusts post-pause mora start times against the WAV so voices with leading consonant silence do not open their mouths early. Standalone helpers: `timingFromSharevox(query, wav, opts?)`, `lipSyncFromSharevox(query, wav, opts?)` / `lipSyncFromSharevox(timing)`.

## COEIROINK v2 (`@celesta-plugin/coeiroink`)

Uses COEIROINK v2's native `/v1/*` API (`COEIROINK_DEFAULT_URL` = `'http://127.0.0.1:50032'`). Speakers require **both** `speakerUuid` and `styleId` from `GET /v1/speakers`, and configure audio via `settings` (not `query`):

```tsx
import { prepareNarration, timingFromCoeiroink } from '@celesta-plugin/coeiroink';

const lines = await prepareNarration(SCRIPT, {
  speakers: {
    tsukuyomi: {
      speakerUuid: '3c37646f-3881-5374-2a83-149267990abc',
      styleId: 0,
      settings: { speedScale: 1.1, pitchScale: 0, intonationScale: 1 },
    },
  },
});
// Mora timing: timingFromCoeiroink(lines[0].narration.synthesis)
```

- Disables loudness trimming so WAV samples match predicted mora durations (`exact: true`). Standalone helpers: `timingFromCoeiroink(synthesis)` and `lipSyncFromCoeiroink(synthesis | timing)`.

## AivisSpeech (`@celesta-plugin/aivis-speech`)

AivisSpeech (`:10101`) returns zeroed dummy phoneme lengths in `/audio_query`, so timing requires **both** the query JSON and the synthesized WAV bytes:

```tsx
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { lipSyncFromAivisSpeech, timingFromAivisSpeech } from '@celesta-plugin/aivis-speech';
import helloQuery from './voices/hello.json';

let helloLipSync: LipSyncTrack;
export async function prepare() {
  const wav = await readFile(join(import.meta.dirname, 'voices/hello.wav'));
  const timing = timingFromAivisSpeech(helloQuery, wav);
  helloLipSync = lipSyncFromAivisSpeech(timing);
}
```

- Punctuation stays in `timing.moras` with `m.vowel.phoneme === 'pau'`; filter those out when displaying mora text. Never pass VOICEVOX WAVs to `timingFromAivisSpeech`.

## Shared SpeechTiming and clause/mora animation

All four `timingFrom*` functions return `SpeechTiming` (`@celesta.studio/character`): `{ moras, pauses, phonemes, accentPhrases, speech, durationInSeconds, exact }`, and `lipSyncFromSpeechTiming(timing)` converts any of them into a `LipSyncTrack` (`speechVowelShape` maps phonemes to mouths):

```ts
const timing = timingFromVoicevox(line.narration.query);
// Switch expression on the first comma pause:
const expression = [{ at: 0, expression: 'calm' }, { at: timing.pauses[0]?.start ?? Infinity, expression: 'smile' }];
```

## Importing WAV + TXT voice folders (`importVoiceFolder`)

```tsx
import { importVoiceFolder, planDialogue } from '@celesta.studio/character';

export async function prepare() {
  const lines = await importVoiceFolder({
    directory: './voices/akane',
    speaker: 'akane',
    encoding: 'utf-8',                        // 'utf-8' | 'utf-16le' | 'shift_jis' | custom decoder
    manifest: './voices/akane/manifest.json', // optional per-file overrides (id, speaker, spokenText, scene, expression, gap)
  });
  plan = await planDialogue(lines, { fps: 30 });
}
```

- Pairs `<name>.wav` + `<name>.txt` case-insensitively in natural sort order (`voice-2` before `voice-10`). Missing pairs fail unless `incomplete: 'skip'`.

## Matching voice levels and speech-gated ducking

Normalize disparate local uncompressed WAVs before `planDialogue()`, and optionally duck BGM solely over active gated speech (ignoring leading/trailing silence inside WAV files):

```tsx
import { duckingVolume, matchVoiceLevels, planDialogue } from '@celesta.studio/character';

export async function prepare() {
  const matched = await matchVoiceLevels(rawLines, {
    targetRmsDbfs: -20, peakCeilingDbfs: -1, maxBoostDb: 12, maxCutDb: 12,
    speakers: { zunda: { offsetDb: -1 } },
  });
  plan = await planDialogue(matched.lines, { fps: 30 });
  bgmVolume = duckingVolume(plan, { volume: 0.7, to: 0.25 }, { levels: matched.report });
}
```

- Per-line opt-out or override on `DialogueLine`: `voiceLevel: false | { offsetDb } | { targetRmsDbfs } | { gainDb }`.
- Lower-level helpers: `analyzeVoiceLevel(wavPath)`, `measureVoiceLevel(samplesOrWav)`, `scaleVolume(volume, gain)`, `speechIntervals(plan, { levels? })`.
