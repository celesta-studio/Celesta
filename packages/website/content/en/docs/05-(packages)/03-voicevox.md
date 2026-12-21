`@celesta-plugin/voicevox` reads the AudioQuery used by VOICEVOX synthesis: where each mora, phoneme, and pause falls in the WAV, and a LipSyncTrack built from that timing. It can also synthesize a whole script with a local VOICEVOX Engine and cache the voices. Dialogue components, WAV-based lip sync, and LipSyncTrack are in `@celesta.studio/character`. Import the adapter from its own package; @celesta.studio/character does not re-export it. For SHAREVOX voices, use [@celesta-plugin/sharevox](/en/docs/sharevox/), which is built on this plugin; for AivisSpeech, [@celesta-plugin/aivis-speech](/en/docs/aivis-speech/). COEIROINK v2 does not serve VOICEVOX's API; use [@celesta-plugin/coeiroink](/en/docs/coeiroink/).

> [!NOTE]
> **Add the plugin**
> `@celesta-plugin/voicevox` is a first-party plugin from Celesta's [plugin registry](/en/docs/plugin-registry/). Add it to the project with the `celesta` command, which declares it in `celesta.config.json`, locks it in `celesta.lock`, and downloads it:
>
> ```sh
> celesta plugin add voicevox
> ```
>
> The plugin's versions follow Celesta's. On a pre-release of Celesta, name that version, as in `celesta plugin add voicevox@0.10.0-alpha.4`: a requirement without a pre-release matches none. The desktop app reads the `celesta.lock` of a project you trust (saved trust, with `celesta.config.json`) and runs the locked versions; when you open such a project and its locked plugins are not downloaded, it offers to download them.
>
> A composition that imports `@celesta.studio/voicevox` keeps working: Celesta still includes that package, and warns with the import to use and the `celesta plugin add` command to run.

The browser playground does not support it.

## Drive a dialogue line from its synthesis query

Use the exact AudioQuery that produced the WAV, including speed and pause settings. Pass the track to Dialogue or CharacterView as lipSync, or read it with useLipSync(). These functions do not synthesize audio or call a VOICEVOX server. Save that AudioQuery as voicevox-query.json beside voicevox.tsx, and use your own voice and mouth images in the example below.

```tsx file=examples/voicevox.tsx title="voicevox.tsx"
```

## Synthesize a script

Call prepareNarration(lines, options) in prepare() to have a running local VOICEVOX Engine read each line. It returns the lines with audio, lipSync, and narration set, ready for planDialogue(). Celesta never installs or starts the engine; start it yourself, for example with `docker run --rm -p 127.0.0.1:50021:50021 voicevox/voicevox_engine:cpu-ubuntu24.04-latest`.

```tsx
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

Voices are cached in cacheDir, relative to the entry file. A line is synthesized again only when its spoken text (or, when it has one, its kana), prosody, style, query settings, synthesis flags, or revision change; editing the subtitle while spokenText stays the same (or any text of a line with kana), or changing the expression, order, or gaps, reuses the voice. Cached lines are read from disk without the engine, so an unchanged script previews and exports while the engine is off. The cache cannot see changes to the engine’s user dictionary, the engine, or its voice models: after one, change revision or pass refresh. Lines that already have audio are never synthesized. Failures throw a NarrationError naming the line, its speaker, and the stage that failed: `config` (before any request), `audio_query`, `accent_phrases`, `prosody`, `synthesis`, or `write`. The repository’s packages/cli/examples/with-narration.tsx is a runnable two-speaker example.

| Option | Use it for |
| --- | --- |
| `speakers` | Voices by speaker key: `baseUrl`, `styleId` (from the engine’s `GET /speakers`), and optional `query` settings (`speedScale`, `pitchScale`, `pauseLengthScale`, …), `interrogativeUpspeak`, `katakanaEnglish`, and `revision`. A line’s `voice` overrides them for that line. |
| `cacheDir` | Where the WAV and the final query of each line are kept. Defaults to `./.celesta/voices`. |
| `concurrency`, `timeout`, `signal` | Lines synthesized at once (default 2), milliseconds per engine request (default 60000), and an AbortSignal to cancel. |
| `revision`, `refresh` | Invalidate every line, or synthesize again regardless of the cache (`true` or a list of line ids). |

### Fix the accent and shape the intonation

A line can set its accent with `kana` and adjust the pitch and length of parts of its reading with `prosody`, as the VOICEVOX editor does.

```tsx
{ id: 'warn', speaker: 'zunda', text: '絶対に開けちゃダメなのだ！',
  kana: "ゼッタイニ'/アケチャ'/ダ'メナノダ",
  prosody: [
    { match: 'ゼッタイ', pitch: 0.3, length: 1.2 },   // stressed: higher, a little longer
    { match: 'ダメ', pitch: 0.2 },
    { match: 'ノダ', pitch: [0, 0.4], length: 1.5 },  // the ending rises and is drawn out
  ] }
```

`kana` is the line's reading in VOICEVOX's AquesTalk-like notation, and the engine reads it in place of `spokenText ?? text`:

- `'` follows the accented mora. Every accent phrase needs one; a flat phrase has it after its last mora (`ゼッタイニ'`). Type the ASCII apostrophe, not `’`.
- `/` separates accent phrases; `、` separates them with a pause.
- `_` before a mora makes it unvoiced; `？` at the end of a phrase makes it a question.

`text` stays the subtitle. Celesta neither updates `kana` nor checks it against the text: on a line with `kana`, editing `spokenText` or `text` alone reuses the cached voice. Still keep the text the reading comes from, in `spokenText` or a string `text`; after editing it, write `kana` again, starting from the engine’s new reading. A synthesized line’s `narration.query.kana` shows the notation the engine made from its text (synthesize the line once without `kana` to see it), which is the place to start.

`prosody` adjusts the moras the engine made (from `kana` when set) before synthesis. Each entry names a part of the reading in `match`, in katakana; hiragana, the notation’s marks, and spaces are ignored, so a part copied from `kana` works. Write it as the engine spells the reading, which `query.kana` shows: long vowels as the vowel (`ラアメン`, `ホントオ`, not `ー`), the particles は and を as `ワ` and `オ`, and づ as `ズ`. `pitch` is added to each mora’s pitch, and `[start, end]` changes it linearly across the part; `length` multiplies each mora’s consonant and vowel length. Values are relative, so they survive a change of style. A part matches only on whole moras (`ャ` does not match inside `チャ`) and may span accent phrases. When it occurs more than once, `nth` picks one (from 1) or `'all'` takes every one; without `nth` the line fails at `prosody` and the message lists each occurrence. Entries on the same mora add their pitches and multiply their lengths. Unvoiced moras (pitch 0) stay unvoiced. The lip sync and timing follow the adjusted lengths.

| Line field | Synthesized line (no `audio`) | Line with `audio` |
| --- | --- | --- |
| `speaker` | required, and in `speakers` | optional |
| `text` | required; a string unless `spokenText` or `kana` is given | required |
| `spokenText` | required when `text` holds `<Span>`s and there is no `kana`; with `kana`, optional but keep it as the source of the reading | optional |
| `kana`, `prosody`, `voice` | optional | kept and ignored: they can record how the audio was made |

**@celesta-plugin/voicevox**

| API | Use it for |
| --- | --- |
| `prepareNarration(lines, options)` | Synthesize and cache a script’s voices, returning lines for planDialogue(). |
| `lipSyncFromVoicevox(query, options?)` | Convert an AudioQuery into a LipSyncTrack, with time zero at the start of the WAV, including leading silence. |
| `lipSyncFromVoicevox(timing)` | The same track from a timing already computed, so the mouth and the timing cannot disagree. Pass options to timingFromVoicevox instead. |
| `timingFromVoicevox(query, options?)` | Seconds from the start of the WAV for every mora, phoneme, pause, and accent phrase, shaped like the query (accentPhrases[i].moras[j] is accent_phrases[i].moras[j]). Use it to light moras as they are spoken or change a face at a pause. |
| `voicevoxVowelShape(vowel)` | Map a phoneme to a/i/u/e/o/closed. Uppercase devoiced vowels keep their shape; N, cl, pau, sil, and unknown values map to closed. |

**Timing options**

| API | Use it for |
| --- | --- |
| `frameRate` | Defaults to 93.75 Hz, the VOICEVOX phoneme frame grid. Set null for unrounded lengths or the engine’s own rate; this is not the composition’s fps. |
| `interrogativeUpspeak` | Defaults to true. Set false when the WAV was synthesized with interrogative upspeak disabled. |

Exports also include NarrationError, NarrationLine, NarrationProsody, NarratedLine, NarrationAsset, NarrationStage, PrepareNarrationOptions, VoicevoxVoice, VoicevoxVoiceSettings, VoicevoxQuerySettings, VoicevoxAudioQuery, VoicevoxAccentPhrase, VoicevoxMora, VoicevoxTiming, VoicevoxTimedAccentPhrase, VoicevoxTimedMora, VoicevoxTimedPause, VoicevoxTimedPhoneme, VoicevoxSpan, VoicevoxTimingOptions, and VoicevoxLipSyncOptions. LipSyncTrack is imported from @celesta.studio/character.
