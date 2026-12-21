# Synthesizing a script with SHAREVOX

`prepareNarration(lines, options)` from `@celesta-plugin/sharevox` makes the
voices for a script with a local SHAREVOX Engine in `prepare()`, so no WAV
paths or query files are written by hand. It returns the lines with `audio`,
`lipSync`, and `narration` set, in order, ready for `planDialogue()` (see the
`celesta` skill's dialogue reference). The engine is never installed or
started for you: open the SHAREVOX app first, which serves the engine on
port 50025.

```tsx
import { planDialogue } from '@celesta.studio/character';
import type { DialoguePlan } from '@celesta.studio/character';
import { prepareNarration } from '@celesta-plugin/sharevox';
import type { NarratedLine, SharevoxNarrationLine } from '@celesta-plugin/sharevox';

const SCRIPT: SharevoxNarrationLine[] = [
  { id: 'intro', speaker: 'black', text: 'こんにちは。' },
  { id: 'reply', speaker: 'ami', text: 'よろしくね。', expression: 'happy' },
];

let plan: DialoguePlan<NarratedLine<SharevoxNarrationLine>>;
export async function prepare() {
  const lines = await prepareNarration(SCRIPT, {
    speakers: {
      black: { styleId: 21 },
      ami: { styleId: 14, query: { speedScale: 1.1 } },
    },
    cacheDir: './.celesta/voices', // the default; relative to the entry file
  });
  plan = await planDialogue(lines, { fps: 30 });
}
// <DialogueSeries plan={plan} views={{ black: blackView, ami: amiView }} />
```

Each line is a `DialogueLine` plus:

| Field | Notes |
| --- | --- |
| `id` | Required and unique; errors name it. |
| `speaker` | Key of `options.speakers` (and of `<DialogueSeries views>`). |
| `spokenText` | What the engine reads, e.g. a reading for `HP` or text without `<Span>`s; the `DialogueLine` field. Defaults to `text`, which must then be a string (unless `kana` is set). |
| `kana` | The reading in AquesTalk-like notation; the engine reads it in place of `spokenText ?? text`. See [Accent and prosody](#accent-and-prosody). |
| `prosody` | Relative pitch and length adjustments to parts of the reading. See [Accent and prosody](#accent-and-prosody). |
| `voice` | Per-line override of the speaker's settings (`styleId`, `query`, `interrogativeUpspeak`, `revision`); `query` merges field by field. |

A line that already has `audio` is returned as it is and never synthesized,
so recorded and synthesized lines mix in one script. Its `kana`, `prosody`
and `voice` are kept and ignored; they may record how the audio was made.

A speaker (`SharevoxVoice`): `baseUrl` (optional; defaults to
`SHAREVOX_DEFAULT_URL`, `http://127.0.0.1:50025`), `styleId` (required, from
the engine's `GET /speakers`, `styles[].id`), `query` (`speedScale`,
`pitchScale`, `intonationScale`, `volumeScale`, `prePhonemeLength`,
`postPhonemeLength`, `outputSamplingRate`, `outputStereo`, set over the
engine's query before `/synthesis`), `interrogativeUpspeak` (default true;
also used for the lip sync), `revision`. SHAREVOX has no `pauseLength`,
`pauseLengthScale` or `katakanaEnglish`: they fail at the `config` stage,
because the engine would ignore them while the mouth would not. Lengthen
pauses with a line's `gap` or `speedScale`, and write English readings in
kana in `spokenText`.

Options: `speakers` (required), `cacheDir` (default `./.celesta/voices`),
`concurrency` (lines synthesized at once, default 2), `timeout` (ms per
engine request, default 60000), `signal` (an `AbortSignal`), `revision`
(part of every line's key), `refresh` (`true` or line ids: synthesize again
even when cached), `frameRate` (lip-sync phoneme grid, as in
`lipSyncFromSharevox`; default the 93.75 Hz grid).

`line.narration`: `audio` and `metadata` (absolute paths of the WAV and its
JSON), `duration` (seconds measured from the WAV), `query` (the full query
that was synthesized, unknown fields included; pass it with the WAV to
`timingFromSharevox(query, wav)` for mora times), `spokenText`,
`interrogativeUpspeak`, `key`, `cached`.

**Cache.** A line's key is the engine (`sharevox`), its spoken text,
`styleId`, `query` settings, `interrogativeUpspeak`, the speaker's, line's,
and script's `revision`, and a cache format version; with `kana`, the
notation takes the spoken text's place, and a non-empty `prosody` is part of
the key. Display `text` (when
`spokenText` is set), expression, order, gaps, scenes, and `baseUrl` are not
in it, so changing them synthesizes nothing; changing one spoken line
synthesizes only that line, and identical lines share one synthesis. A hit
reads files only: **the engine need not be running** to reopen or export an
unchanged script. The cache cannot see an engine update or new voice
models; bump `revision` (on the speaker for one voice, in the options for
all) or pass `refresh` after changing them. Keep `cacheDir` out of version
control.

Entries are `<key>.wav` and `<key>.json`, each written to a temporary file
and renamed; the JSON records the WAV's size and hash and is written last.
A missing, mismatched, or undecodable entry is synthesized again, and a
failed or cancelled line leaves no entry.

**Errors.** A failure rejects with a `NarrationError` (also exported by
`@celesta-plugin/sharevox`) that names the line, its speaker, and the
`stage` (`config`, `audio_query`, `accent_phrases`, `prosody`, `synthesis`,
`write`), e.g.
`prepareNarration(): line "reply" (speaker "ami") failed at synthesis:
http://127.0.0.1:50025/synthesis answered 422: ...`. An unknown speaker or a
line without spoken text fails before any request. Lines that succeeded
stay cached, so fixing the cause and reloading redoes only the failed ones.
Nothing is written to stdout.

## Accent and prosody

SHAREVOX 0.2.1 reads VOICEVOX's AquesTalk-like notation, so `kana` and
`prosody` work as with VOICEVOX:

```tsx
{ id: 'ask', speaker: 'ami', text: '本当にそれでいいんですか？',
  kana: "ホントオニ'/ソレデ'/イ'イ/ン'デ_スカ？",
  prosody: [{ match: 'ホントオニ', pitch: 0.3 }, { match: 'デスカ', pitch: [0, 0.4], length: 1.3 }] }
```

- `kana`: katakana moras with `'` right after the accented mora (**every
  accent phrase needs exactly one**; a flat phrase has it after its last
  mora), `/` between accent phrases, `、` between phrases with a pause, `_`
  before an unvoiced mora, `？` at the end of a question. Use the ASCII `'`.
  Start from `line.narration.query.kana`, the engine's own reading; keep
  `spokenText` (or a string `text`) to derive `kana` again when the line
  changes.
- `prosody` entries `{ match, nth?, pitch?, length? }`: `match` is a part of
  the reading in katakana on whole moras (hiragana, marks and spaces are
  ignored; it may span accent phrases; spell it as `query.kana` does: long
  vowels as the vowel, は/を as `ワ`/`オ`); `nth` (from 1, or `'all'`) is
  required when it occurs more than once; `pitch` is added to each mora's
  pitch (`[start, end]` ramps); `length` multiplies consonant and vowel
  lengths; at least one of the two. Unvoiced moras stay unvoiced; entries on
  the same mora add pitches and multiply lengths. A part that is missing or
  ambiguous fails at the `prosody` stage with the occurrences listed.

Limits: frames never call the engine, so all synthesis happens in
`prepare()`; the engine's user dictionary is not synchronized.
