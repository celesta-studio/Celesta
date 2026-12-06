---
name: celesta-aivis-speech
description: Time a character's mouth to AivisSpeech voices with lip sync and mora timing estimated from an AivisSpeech Engine audio_query and its WAV. Use when a Celesta project imports `@celesta-plugin/aivis-speech` (lipSyncFromAivisSpeech, timingFromAivisSpeech) or uses AivisSpeech voices.
---

# AivisSpeech lip sync for Celesta (`@celesta-plugin/aivis-speech`)

Characters, subtitles, timing a script from its voices, voice folders and ducking are engine-neutral and live in the core `celesta` skill (its dialogue reference); this skill covers only what is AivisSpeech-specific.

AivisSpeech Engine serves VOICEVOX's API (default port 10101), but its model
chooses every phoneme length itself: the `audio_query` lengths are dummy
zeros, so `@celesta-plugin/voicevox` cannot time it. Use `@celesta-plugin/aivis-speech`
(`celesta plugin add aivis-speech`; **never `npm install` it**), which reads the query **and the WAV synthesized from it**: the query gives
the moras in order (punctuation included), the WAV where they fall. The
voice's start and end are exact; times inside it are estimated from the
WAV's loudness (pauses land on the model's silences; mora starts are
typically within a few tens of milliseconds, worse in the middle of a long
clause voiced without a break). The desktop runtime includes
the package; **File > Set Up TypeScript** installs its declarations.

```tsx
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { LipSyncTrack } from '@celesta.studio/character';
import { lipSyncFromAivisSpeech, timingFromAivisSpeech } from '@celesta-plugin/aivis-speech';
import helloQuery from './voices/hello.json';

let hello: LipSyncTrack;
export async function prepare() {
  const wav = await readFile(join(import.meta.dirname, 'voices/hello.wav'));
  const timing = timingFromAivisSpeech(helloQuery, wav); // same shape as timingFromVoicevox
  hello = lipSyncFromAivisSpeech(timing);                // or lipSyncFromAivisSpeech(helloQuery, wav)
}
```

- **Use the query that produced the WAV**: its `speedScale`,
  `prePhonemeLength` and `postPhonemeLength` locate the voice in the WAV.
  Pass the WAV's bytes (or `decodeWav`'s result); it is synchronous and
  takes under 10 ms per second of voice, so call it in `prepare()`.
- Both engines' timings are a `SpeechTiming` from `@celesta.studio/character`
  (`moras`, `pauses`, `phonemes`, `accentPhrases`, `speech`,
  `durationInSeconds`): `exact: true` from `timingFromVoicevox` (the `celesta-voicevox` skill),
  `exact: false` from `timingFromAivisSpeech`. Type shared code (lit moras,
  faces at pauses) as `SpeechTiming` and it takes either;
  `lipSyncFromSpeechTiming(timing)` builds the mouth from any of them.
  AivisSpeech moras have no `upspeak` (it ignores interrogative upspeak).
- AivisSpeech keeps punctuation as moras with vowel `pau` and the normalized
  mark as `text` (`,` `.` `!` `?` `…`). They stay in `moras` (skip them for
  display with `m.vowel.phoneme !== 'pau'`) and are listed in `pauses`
  together with any `pause_mora`, **sentence-final marks included**; a mark
  the model did not pause at is short or has `start === end`.
- Mouth shapes follow VOICEVOX's rules: vowels `a i u e o` (and devoiced
  `A I U E O`) map to their shapes; `N` (ん), `cl` (っ), pauses and silence
  are `closed`; a consonant shows its mora's vowel, except `m`/`b`/`p`,
  which close the lips.
  `lipSyncFromAivisSpeech(query)` without the WAV, or
  `lipSyncFromAivisSpeech(timing, wav)`, throws.
- Don't time VOICEVOX voices with it: their queries leave out the upspeak
  mora the WAV contains, so the estimate drifts at questions. Use
  `timingFromVoicevox`, which is exact.


For a script of many lines, synthesize the WAVs yourself (AivisSpeech has no `prepareNarration()` plugin), save each query next to its WAV, then time and plan them as in the `celesta` skill's dialogue reference ("Timing a script from its voices").
