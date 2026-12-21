# @celesta.studio/voicevox

VOICEVOX AudioQuery timing, lip sync, and cached script synthesis for Celesta
React compositions, for VOICEVOX Engine. Engines that accept the same query
but choose their own phoneme lengths are not timed exactly; for AivisSpeech,
use `@celesta.studio/aivis-speech`. For SHAREVOX, use `@celesta.studio/sharevox`,
which is built on this package.
Dialogue components, WAV lip sync, and `LipSyncTrack` are in `@celesta.studio/character`.

```tsx
import { Dialogue } from '@celesta.studio/character';
import { lipSyncFromVoicevox } from '@celesta.studio/voicevox';
import helloQuery from './voices/hello.json';

const hello = lipSyncFromVoicevox(helloQuery);
// Inside the sequence that starts the voice:
<Dialogue character={view} audio="./voices/hello.wav" lipSync={hello}>
  こんにちは、ずんだもんなのだ。
</Dialogue>;
```

Use the query that produced the WAV. The track reflects speed, pauses, and
interrogative upspeak, with phoneme lengths rounded to the engine's frame grid.
Pass `{ frameRate: null }` to use unrounded lengths, or
`{ interrogativeUpspeak: false }` when synthesis disables upspeak.

## Synthesizing a script

`prepareNarration(lines, options)` synthesizes a script with a running local
VOICEVOX Engine during `prepare()` and returns the lines with `audio`,
`lipSync`, and `narration` (the WAV's measured `duration` and the full final
`query`) set, ready for `planDialogue()` from `@celesta.studio/character`.

```ts
const lines = await prepareNarration([
  { id: 'intro', speaker: 'zunda', text: 'HPが1です。', spokenText: 'エイチピーがいちです。' },
  { id: 'reply', speaker: 'metan', text: '危ないわね。', expression: 'surprised' },
], {
  speakers: {
    zunda: { baseUrl: 'http://127.0.0.1:50021', styleId: 3 },
    metan: { baseUrl: 'http://127.0.0.1:50021', styleId: 2, query: { speedScale: 1.1 } },
  },
  cacheDir: './.celesta/voices',
});
plan = await planDialogue(lines, { fps: 30 });
```

A line can also give its reading in AquesTalk-like notation (`kana`), which
the engine reads in place of `spokenText ?? text` through
`/accent_phrases?is_kana=true`, and relative pitch and length adjustments to
parts of that reading (`prosody`), applied before `/synthesis`:

```ts
{ id: 'warn', speaker: 'zunda', text: '絶対に開けちゃダメなのだ！',
  kana: "ゼッタイニ'/アケチャ'/ダ'メナノダ",
  prosody: [{ match: 'ダメ', pitch: 0.2 }, { match: 'ノダ', pitch: [0, 0.4], length: 1.5 }] }
```

Voices are cached in `cacheDir` (relative to the entry file) by spoken text
(or `kana`), `prosody`, style, query settings, synthesis flags, and `revision`; subtitle text,
expression, order, and gaps are not in the key. Cache hits read files only,
so an unchanged script reopens and exports without the engine. Bump a
`revision` or pass `refresh` after changing the engine's user dictionary,
the engine, or its models. Lines with their own `audio` are not synthesized.
Failures throw a `NarrationError` with `lineId`, `speaker`, and `stage`.
See `skills/celesta/references/speech-plugins.md` (and `dialogue.md`) for every option and
`packages/cli/examples/with-narration.tsx` for a runnable example.

## Mora and phoneme timing

`timingFromVoicevox(query)` returns where every mora, phoneme, and pause of
the query falls in the WAV, in seconds from its first sample. It is the same
timing the lip-sync track uses, so lit moras or a face change at a pause stay
in step with the mouth.

```ts
import { lipSyncFromVoicevox, timingFromVoicevox } from '@celesta.studio/voicevox';

const timing = timingFromVoicevox(helloQuery);
const hello = lipSyncFromVoicevox(timing);

timing.moras;           // [{ text: 'コ', start, end, consonant, vowel, accentPhrase, upspeak }, ...]
timing.pauses[0].start; // where the 、 pause begins
timing.speech;          // { start, end } without the leading and trailing silence
```

`timing.accentPhrases[i].moras[j]` is `query.accent_phrases[i].moras[j]`, so
fields such as `pitch` are read from the query at the same index. With
interrogative upspeak, the 0.15 s mora the engine appends comes last in its
phrase with `upspeak: true` and the vowel's kana as `text`. Phonemes rounded to
zero frames stay in the lists with `start === end`. Pass options to
`timingFromVoicevox`, not to `lipSyncFromVoicevox(timing)`, which throws when
given both.

The timing is a `SpeechTiming` from `@celesta.studio/character` with `exact: true`,
the shape `@celesta.studio/aivis-speech` returns too (with `exact: false`), so code
that reads timings takes either engine's. Its mouth rules are
`lipSyncFromSpeechTiming`'s, and `voicevoxVowelShape` is `speechVowelShape`.

`prepareNarrationWith(engine, lines, options)` is `prepareNarration()` for
another engine that serves VOICEVOX's API: a `NarrationEngine` gives the id
in its cache keys, its name in errors, a default `baseUrl`, a check of the
settings it lacks, and how to build the lip sync from the query and the WAV.
It is for the packages of such engines (`@celesta.studio/sharevox`), not for
compositions.

Exports: `prepareNarration`, `prepareNarrationWith`, `NarrationError`, `timingFromVoicevox`,
`lipSyncFromVoicevox`, `voicevoxVowelShape`, the narration types
`NarrationLine`, `NarrationProsody`, `NarratedLine`, `NarrationAsset`, `NarrationStage`,
`PrepareNarrationOptions`, `NarrationEngine`, `NarrationVoice`,
`EngineNarrationOptions`, `VoicevoxVoice`, `VoicevoxVoiceSettings`,
`VoicevoxQuerySettings`, and the types `VoicevoxAudioQuery`, `VoicevoxAccentPhrase`, `VoicevoxMora`,
`VoicevoxTiming`, `VoicevoxTimedAccentPhrase`, `VoicevoxTimedMora`,
`VoicevoxTimedPause`, `VoicevoxTimedPhoneme`, `VoicevoxSpan`,
`VoicevoxTimingOptions`, and `VoicevoxLipSyncOptions` (the same options).

Building `@celesta.studio/cli` also builds this package and stages its TypeScript
support. Celesta's desktop runtime ships it separately and the CLI resolves it
when a composition imports it. **File > Set Up TypeScript** includes its types
and import mapping, without requiring an install in the composition's project.
The package is private and has not been published to npm.

```sh
pnpm install
pnpm --dir packages/react run codegen
pnpm --filter "@celesta.studio/cli..." run build
pnpm --dir externals/voicevox/js run test
```

`@celesta.studio/character` does not depend on or re-export the adapter.
