---
name: celesta-voicevox
description: Synthesize narration and character dialogue with a local VOICEVOX Engine, fix a line's accent and intonation, and lip-sync mouths to VOICEVOX phoneme and mora timing. Use when a Celesta project imports `@celesta-plugin/voicevox` (prepareNarration, lipSyncFromVoicevox, timingFromVoicevox), mentions VOICEVOX, or needs voices generated from a script.
---

# VOICEVOX voices for Celesta (`@celesta-plugin/voicevox`)

`@celesta-plugin/voicevox` is a first-party Celesta plugin. **Never `npm install` it**: a project declares it with `celesta plugin add voicevox` when the user wants it added, and Celesta copies its declarations for **File > Set Up TypeScript** / `--init`. The old `@celesta.studio/voicevox` import still works and warns.

It makes voices with a local VOICEVOX Engine and times a character's mouth to the engine's own phoneme timing. Characters, subtitles, timing a script from its voices, voice folders, ducking, PSD portraits and blinking are engine-neutral and live in the core `celesta` skill (its dialogue reference); this skill covers only what is VOICEVOX-specific.

- [Synthesizing a script](#synthesizing-a-script): `prepareNarration()` in `prepare()`.
- [Accent and prosody](#accent-and-prosody): a line's `kana` (AquesTalk-like notation) and `prosody` (pitch and length of parts of the reading).
- [Lip sync and mora timing](references/lip-sync.md): `lipSyncFromVoicevox()` and `timingFromVoicevox()` for a query you already have.
- Other engines that serve VOICEVOX's API have their own skills: `celesta-sharevox` (`@celesta-plugin/sharevox`), `celesta-aivis-speech` (`@celesta-plugin/aivis-speech`), `celesta-coeiroink` (`@celesta-plugin/coeiroink`).

## Synthesizing a script

`prepareNarration(lines, options)` from `@celesta-plugin/voicevox` makes the voices
for a script with a local VOICEVOX Engine in `prepare()`, so no WAV paths or
query files are written by hand. It returns the lines with `audio`,
`lipSync`, and `narration` set, in order, ready for `planDialogue()`. The
engine is never installed or started for you; start it first, e.g.
`docker run --rm -p 127.0.0.1:50021:50021 voicevox/voicevox_engine:cpu-ubuntu24.04-latest`.

```tsx
import { planDialogue } from '@celesta.studio/character';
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
    cacheDir: './.celesta/voices', // the default; relative to the entry file
  });
  plan = await planDialogue(lines, { fps: 30 });
}
// <DialogueSeries plan={plan} views={{ zunda: zundaView, metan: metanView }} />
```

Each line is a `DialogueLine` plus:

| Field | Notes |
| --- | --- |
| `id` | Required and unique; errors name it. |
| `speaker` | Key of `options.speakers` (and of `<DialogueSeries views>`). |
| `spokenText` | What the engine reads, e.g. a reading for `HP` or text without `<Span>`s; the `DialogueLine` field (see "Spoken text and subtitle text" in the `celesta` skill's dialogue reference). Defaults to `text`, which must then be a string (unless `kana` is set). |
| `kana` | The reading in AquesTalk-like notation; the engine reads it in place of `spokenText ?? text`. See [Accent and prosody](#accent-and-prosody). |
| `prosody` | Relative pitch and length adjustments to parts of the reading. See [Accent and prosody](#accent-and-prosody). |
| `voice` | Per-line override of the speaker's settings (`styleId`, `query`, `interrogativeUpspeak`, `katakanaEnglish`, `revision`); `query` merges field by field. |

A line that already has `audio` is returned as it is and never synthesized,
so recorded and synthesized lines mix in one script. Its `kana`, `prosody`
and `voice` are kept and ignored; they may record how the audio was made.

A speaker (`VoicevoxVoice`): `baseUrl` (required), `styleId` (from the
engine's `GET /speakers`, `styles[].id`), `query` (`speedScale`,
`pitchScale`, `intonationScale`, `volumeScale`, `prePhonemeLength`,
`postPhonemeLength`, `pauseLength`, `pauseLengthScale`,
`outputSamplingRate`, `outputStereo`, set over the engine's query before
`/synthesis`), `interrogativeUpspeak` (default true; also used for the lip
sync), `katakanaEnglish`, `revision`.

Options: `speakers` (required), `cacheDir` (default `./.celesta/voices`),
`concurrency` (lines synthesized at once, default 2), `timeout` (ms per
engine request, default 60000), `signal` (an `AbortSignal`), `revision`
(part of every line's key), `refresh` (`true` or line ids: synthesize again
even when cached), `frameRate` (lip-sync phoneme grid, as in
`lipSyncFromVoicevox`).

`line.narration`: `audio` and `metadata` (absolute paths of the WAV and its
JSON), `duration` (seconds measured from the WAV), `query` (the full query
that was synthesized, unknown fields included; pass it to
`timingFromVoicevox(query, { interrogativeUpspeak })` for mora times),
`spokenText`, `interrogativeUpspeak`, `key`, `cached`.

**Cache.** A line's key is its spoken text, `styleId`, `query` settings,
`interrogativeUpspeak`, `katakanaEnglish`, the speaker's, line's, and
script's `revision`, and a cache format version. With `kana`, the notation
takes the spoken text's place and `katakanaEnglish` drops out, so editing
only `spokenText`/`text` synthesizes nothing; a non-empty `prosody` is part
of the key (hiragana and marks in `match` fold away). Display `text` (when
`spokenText` is set), expression, order, gaps, scenes, and `baseUrl` are not
in it, so changing them synthesizes nothing; changing one spoken line
synthesizes only that line, and identical lines share one synthesis. A hit
reads files only: **the engine need not be running** to reopen or export an
unchanged script. The cache cannot see the engine's user dictionary, an
engine update, or new voice models; bump `revision` (on the speaker for
one voice, in the options for all) or pass `refresh` after changing them.
Keep `cacheDir` out of version control.

Entries are `<key>.wav` and `<key>.json`, each written to a temporary file
and renamed; the JSON records the WAV's size and hash and is written last.
A missing, mismatched, or undecodable entry is synthesized again, and a
failed or cancelled line leaves no entry.

**Errors.** A failure rejects with a `NarrationError` that names the line,
its speaker, and the `stage` (`config`, `audio_query`, `accent_phrases`,
`prosody`, `synthesis`, `write`), e.g. `prepareNarration(): line "reply" (speaker "metan") failed
at synthesis: http://127.0.0.1:50021/synthesis answered 422: …`. An unknown
speaker or a line without spoken text fails before any request. Lines that
succeeded stay cached, so fixing the cause and reloading redoes only the
failed ones. Nothing is written to stdout.

## Accent and prosody

Use `kana` to fix a line's accent and `prosody` for emphasis and emotion
(raise a word, draw out an ending), as a user would in the VOICEVOX editor.

```tsx
{ id: 'warn', speaker: 'zunda', text: '絶対に開けちゃダメなのだ！',
  kana: "ゼッタイニ'/アケチャ'/ダ'メナノダ",
  prosody: [
    { match: 'ゼッタイ', pitch: 0.3, length: 1.2 },
    { match: 'ダメ', pitch: 0.2 },
    { match: 'ノダ', pitch: [0, 0.4], length: 1.5 },
  ] }
```

**`kana` (AquesTalk-like notation).** Katakana moras with: `'` right after
the accented mora — **every accent phrase needs exactly one**, and a flat
phrase has it after its last mora (`ゼッタイニ'`), else the engine refuses
it (`ACCENT_NOTFOUND`); `/` between accent phrases; `、` between phrases with
a pause; `_` before an unvoiced mora; `？` at the end of a question phrase.
Use the ASCII `'`, never `’`.

Workflow:

1. Synthesize the line once without `kana`; `line.narration.query.kana` (also
   `query.kana` in the entry JSON under `cacheDir`) is the engine's reading,
   e.g. `ゼッタイニ'/アケチャ'/ダメ'ナ/ノダ'`.
2. Move or add marks there and put the result in the line's `kana`.
3. **Keep `spokenText` (or a string `text`)**: it is what the reading is
   derived from. Editing it alone on a line with `kana` reuses the cached
   voice: Celesta neither updates `kana` nor checks it against the text, so
   derive `kana` again from the engine's new reading yourself.

**`prosody`.** Entries `{ match, nth?, pitch?, length? }`, applied to the
moras the engine made (from `kana` when set) before synthesis:

- `match`: a part of the reading in katakana, on whole moras (`ャ` never
  matches inside `チャ`); it may span accent phrases. Hiragana, the notation's
  marks and spaces are ignored, so a part copied from `kana` works. Spell it
  as the engine does — copy from `query.kana`: long vowels as the vowel
  (`ラアメン`, `ホントオ`; never `ー`), particles は/を as `ワ`/`オ`, づ as `ズ`.
- `nth`: which occurrence (from 1) or `'all'`; required when `match` occurs
  more than once. A longer `match` that occurs once works too.
- `pitch`: added to each mora's pitch (VOICEVOX pitch is around 5–6.5; 0.1–0.5
  is a noticeable change); `[start, end]` ramps across the part. Unvoiced
  moras (pitch 0) stay unvoiced.
- `length`: multiplies each mora's consonant and vowel length.
- At least one of `pitch` and `length`. Entries on the same mora add pitches
  and multiply lengths. The lip sync and timing follow the new lengths.

Failures at `prosody` say what to do: `'ダメ' matches 3 times: (1) [ダメ]ダメゼッ… …; add \`nth\``,
`'X' is not in the reading '…'` (read `query.kana`), or a pitch pushed to 0
or below.

**From a VOICEVOX editor take.** Write its accent phrases as `kana`; then,
for the moras the user tuned, compare the take's `pitch` and lengths with the
engine's query for that `kana` (`narration.query` of a line with the same
`kana` and no `prosody`) and write the differences as `prosody` entries
(`pitch` as the difference, `length` as the ratio).

Limits: VOICEVOX Engine only (for SHAREVOX, use the same call from
`@celesta-plugin/sharevox` (the `celesta-sharevox` skill); for COEIROINK v2,
`@celesta-plugin/coeiroink` (the `celesta-coeiroink` skill); for AivisSpeech,
synthesize yourself and use `@celesta-plugin/aivis-speech` (the
`celesta-aivis-speech` skill)); the user
dictionary is not synchronized; frames never call the engine, so all
synthesis happens in `prepare()`. `packages/cli/examples/with-narration.tsx`
in the Celesta repository is a runnable two-speaker example.
