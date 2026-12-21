# Accent notation and prosody for VOICEVOX narration lines

## Intent

`prepareNarration()` lets a line set only the top-level AudioQuery values
(`speedScale`, `pitchScale`, `intonationScale`, ...). The accent phrases
and the moras' pitch and lengths come from the engine's reading of the
text and cannot be changed per line. The user wants to shape a line for
emphasis and emotion in two ways:

- fix its accent by writing marks in VOICEVOX's AquesTalk-like notation
  (`'` for the accent, `/` for a phrase boundary), the main use;
- raise or lower the pitch of some moras and lengthen or shorten them,
  as the VOICEVOX editor allows.

Lines are written and edited by an agent; a take tuned in the VOICEVOX
editor can be turned into these fields by the agent as well.

- **Goals:** a line can give its reading in AquesTalk-like notation; a
  line can adjust the pitch and length of the moras of a part of its
  reading, relative to what the engine made; the WAV, the lip sync, the
  timing and the cache follow both; an agent can read the engine's
  current notation for a line, change it, and write it back.
- **Non-goals:** setting absolute per-mora values; the length of each
  pause on its own (pause positions come from `、` in the notation, their
  lengths from the existing `pauseLength` / `pauseLengthScale`);
  importing VOICEVOX editor projects (`.vvproj`) directly; AivisSpeech and
  COEIROINK, which have no `prepareNarration()` on this path.
- **Anti-goals:** existing cache entries all invalidated by the change;
  a notation the engine rejects surfacing as a vague error that does not
  name the line; an adjustment that silently lands on another part of
  the line after the line is reworded.

## Approaches

### Accent

| Approach | Trade-off |
| --- | --- |
| **A. The line gives the whole reading in AquesTalk-like notation** (picked) | VOICEVOX's own notation: nothing new to learn, documented by VOICEVOX. The notation must be rewritten when the line's wording changes. |
| B. Override the accent of some accent phrases by their kana (`accents: { 'アケチャ': 0 }`) | Survives wording changes; a notation of Celesta's own, ambiguous when two phrases read the same, and cannot move phrase boundaries. |
| C. Override `accent_phrases` with raw JSON | Simplest to build; unreadable, and breaks on any wording change. |

A was picked: an agent writes the lines, so writing the whole reading is
cheap, and the notation being VOICEVOX's own outweighs B's robustness.

### Pitch and length

| Approach | Trade-off |
| --- | --- |
| **1. Relative adjustments targeted by a part of the reading** (picked) | Readable in the script, writable by an agent, survives small rewording and a change of style (only the base pitch moves). Coarser than the VOICEVOX editor, and heard only after the preview reloads. |
| 2. Import a take tuned in the VOICEVOX editor (`.vvproj`) | Tuned by ear with full control; the script and the take drift apart when the wording changes, the truth lives in two places, and `.vvproj` has no published specification. |
| 3. Override `accent_phrases` with raw JSON | As C above. |

1 was picked. Lines are edited through an agent, and a take tuned in the
VOICEVOX editor can be turned into relative adjustments by the agent (the
difference from the engine's own values), so 2's advantage is kept
without its drift.

## Design

### Accent: line field

`NarrationLine` gains `kana?: string`, the line's reading in AquesTalk-like
notation, for example:

```ts
{ id: 'warn', speaker: 'zunda', text: '絶対に開けちゃダメなのだ！', kana: "ゼッタイニ'/アケチャ'/ダ'メナノダ" }
```

- When set, the engine reads `kana` instead of `spokenText ?? text`.
- `kana` is derived from `spokenText ?? text`, which stays the source to
  derive it again from when the line changes, so it coexists with
  `spokenText`. A line with `kana` does not need a string source (a
  line whose `text` holds `<Span>`s may omit `spokenText`), but the user
  guide and the skill say to keep one, so the reading can be derived
  again.
- Celesta does not check that `kana` still reads as its source; after
  editing `spokenText` or `text`, the agent derives `kana` again (the
  skill says so).
- `text` (the subtitle) is unaffected.
- An empty or non-string `kana` fails at the `config` stage.
- Every accent phrase needs a `'`; a flat (heiban) phrase has it after
  its last mora (`ゼッタイニ'`). The engine refuses a phrase without one
  (`ACCENT_NOTFOUND`); the skill states the rule, since it is the easiest
  to get wrong.

### Accent: requests

With `kana` set, a job:

1. Calls `POST /audio_query` with `text` = the notation with its marks
   (`'`, `/`, `、`, `_`, `？`) removed, to get the engine's own defaults
   for every other AudioQuery field. This keeps engines that lack fields
   (SHAREVOX has no `pauseLength`) and future fields correct without
   Celesta hard-coding them.
2. Calls `POST /accent_phrases?text=<kana>&speaker=<styleId>&is_kana=true`;
   its moras already carry the speaker's pitch and lengths.
3. Replaces the query's `accent_phrases` with that result and sets its
   `kana` to the line's notation, then goes on as every job does (below).

`katakanaEnglish` is not sent to `/accent_phrases` when `is_kana` is true
(it does not apply to notation).

### Prosody: line field

`NarrationLine` gains `prosody?: readonly NarrationProsody[]`:

```ts
interface NarrationProsody {
  /** A part of the line's reading, in katakana: the moras' `text` joined. */
  match: string;
  /** Which occurrence, from 1, or 'all'. Required when `match` occurs more than once. */
  nth?: number | 'all';
  /** Added to the engine's pitch of each mora; [start, end] changes linearly across the part. */
  pitch?: number | readonly [number, number];
  /** Multiplies each mora's consonant and vowel length. */
  length?: number;
}
```

```ts
{ id: 'warn', speaker: 'zunda', text: '絶対に開けちゃダメなのだ！',
  kana: "ゼッタイニ'/アケチャ'/ダ'メナノダ",
  prosody: [
    { match: 'ゼッタイ', pitch: +0.3, length: 1.2 },   // stressed: higher, a little longer
    { match: 'ダメ', pitch: +0.2 },
    { match: 'ノダ', pitch: [0, +0.4], length: 1.5 },  // the ending rises and is drawn out
  ] }
```

It works with or without `kana`: without it, the parts are matched
against the engine's own reading (`query.kana` shows it).

Checked at the `config` stage, before any request: `match` is a
non-empty string; `nth` is a positive integer or `'all'`; `pitch` is a
finite number or a pair of them; `length` is a finite number above 0; an
entry sets `pitch`, `length`, or both.

### Prosody: matching

The reading is the `text` of every mora of every accent phrase, in order,
joined. Pause moras are not part of it; the mora interrogative upspeak
adds is not in the query and cannot be targeted. `match` is compared
with hiragana folded to katakana, so `'だめ'` matches `ダメ`, and with
the notation's marks (`'`, `/`, `、`, `_`, `？`) and whitespace removed,
so a part copied from `kana` (`ダ'メ`) works; a `match` left empty by
this fails at `config`.

- An occurrence counts only when it starts and ends on mora boundaries:
  `'ャ'` does not match inside `チャ`. It may span accent phrase
  boundaries.
- Occurrences may overlap (`'メダ'` inside `ダメダメ`); every one on mora
  boundaries is counted.
- Without `nth`, `match` must occur exactly once. With `nth: n` there
  must be at least n occurrences, and the n-th is used; `nth: 'all'` uses
  every occurrence and needs at least one.
- Anything else fails at the `prosody` stage. When `match` is ambiguous
  the message lists every occurrence with the reading around it, so the
  agent can pick an `nth` or lengthen `match`. For
  `ダメ、ダメ、絶対ダメなのだ` (reading `ダメダメゼッタイダメナノダ`):

  ```
  prosody[0]: 'ダメ' matches 3 times: (1) [ダメ]ダメゼッ… (2) ダメ[ダメ]ゼッタイ… (3) …ゼッタイ[ダメ]ナノダ; add `nth`
  ```

  Each occurrence shows up to four characters of the reading on each
  side, with `…` where the reading goes on.

  Failing rather than taking the first occurrence keeps an adjustment
  from moving silently to another part when the line is reworded.

### Prosody: applying

- `pitch` is added to each matched mora's `pitch`. With `[start, end]`,
  the k-th of n moras (k from 0, counting every mora of the occurrence,
  unvoiced ones included) gets `start + (end - start) * k / (n - 1)`; a
  single mora gets `start`. Under `nth: 'all'`, a mora covered by two
  overlapping occurrences of the same entry is adjusted once, by the
  first occurrence that covers it. Moras whose engine pitch is 0 (unvoiced) stay
  0, so an adjustment never voices them. A resulting pitch at or below 0
  fails at the `prosody` stage.
- `length` multiplies each matched mora's `consonant_length` (when it is
  not null) and `vowel_length`. Pause moras are untouched.
- When entries cover the same mora, their pitches add and their lengths
  multiply, so the order of `prosody` does not matter.
- The engine's `pitchScale` and `intonationScale` still apply on top at
  synthesis, as in the VOICEVOX editor.

### Every job

1. The accent phrases: from `/audio_query` (no `kana`) or from the steps
   above (`kana`).
2. `prosody`, when the line sets it.
3. The voice's `query` settings over the top-level fields, as today.
4. `/synthesis`, as today.

The lip sync and the timing are computed from the final query, so they
follow both the notation and the adjusted lengths without changes.

### Errors

`NarrationStage` gains `'accent_phrases'` and `'prosody'`. The engine
answers a malformed notation with status 400 and a JSON body whose
`detail.text` explains it (VOICEVOX Engine 0.25.2:
`アクセントを指定していないアクセント句があります: ゼッタイニ`); the
`NarrationError` names the line, the speaker, the stage, and the engine's
message. `prosody` failures (no occurrence, ambiguous, `nth` too large, a
pitch at or below 0) name the entry by its index.

### Cache

`kana` and `prosody` are part of the key input, each added only when the
line sets it (`prosody` only when non-empty), so every existing entry
keeps its key. The key follows what the WAV depends on: for a line with
`kana`, the key's `text` is the notation (not `spokenText ?? text`, which
the engine does not read), and `katakanaEnglish` is left out, so editing
the source alone or toggling `katakanaEnglish` on the speaker does not
synthesize the line again. `CACHE_FORMAT` stays 1. Entries store the final query as
today: its `kana` is the notation the WAV was made from, and its moras
carry the adjusted pitch and lengths. A cache hit skips matching, as it
skips every request.

### Reading the current notation

Every AudioQuery the engine returns has a read-only `kana` with the
engine's own notation for the text (VOICEVOX Engine 0.25.2 reads
`絶対に開けちゃダメなのだ！` as `ゼッタイニ'/アケチャ'/ダメ'ナ/ノダ'`). It is
already in `narration.query.kana` and in the entry JSON. `VoicevoxAudioQuery`
gains `kana?: string` so the field is typed. The skill tells an agent to
read it, move a mark, and put the result in the line's `kana`; and, for
`prosody`, to take `match` from the same reading. To turn a take tuned in
the VOICEVOX editor into `kana` and `prosody`, the agent compares its
moras with the engine's own query for the same notation and writes the
differences.

`NarrationAsset.spokenText` stays `spokenText ?? text`, the source; its
description changes from "the text the engine read" to "the text the
line's reading comes from, or the notation when the line has `kana` and
no string source". What the engine read is the query's `kana`.

### SHAREVOX

`@celesta.studio/sharevox` goes through `prepareNarrationWith()`, so its
lines get `kana` and `prosody` too. `prosody` needs nothing from the
engine beyond the query it already returns, and SHAREVOX synthesizes the
lengths as VOICEVOX does. SHAREVOX Engine 0.2.1 accepts `is_kana` on
`/accent_phrases` with the same notation and the same 400 answer for a
malformed one (`run.py` at tag 0.2.1), so no check is added.

## Parameter relationships

No two parameters are mutually exclusive. Fields that do not affect a
line are kept and ignored, not refused: on a line with `audio`, `voice`,
`kana` and `prosody` record how the audio was made, and `spokenText` is
the source `kana` is derived from.

Legend: **required**, **required if** (a condition), **optional**,
**ignored** (accepted, no effect), **not allowed**.

### Line fields

| Field | Synthesized line (no `audio`) | Line with `audio` |
| --- | --- | --- |
| `id` | required | required |
| `speaker` | required, and in `speakers` | optional (the dialogue uses it) |
| `text` | required; a string unless `spokenText` or `kana` is given | required |
| `spokenText` | required if `text` is not a string (holds `<Span>`s) and there is no `kana`; with `kana`, optional but recommended by the guide as the source of the reading | optional (the waveform lip sync takes its vowels) |
| `lipSync` | optional; wins over the synthesized one | optional |
| `voice` | optional; overrides the speaker's settings | ignored |
| `kana` (new) | optional | ignored |
| `prosody` (new) | optional | ignored |

### Synthesis parameters with each other

| | `spokenText ?? text` | `katakanaEnglish` | `interrogativeUpspeak` | `query.*` | `prosody` |
| --- | --- | --- | --- | --- | --- |
| **`kana`** | both kept; the engine reads `kana`, the source stays for deriving it again | ignored, and left out of the key | both apply; `？` in the notation marks the phrase interrogative | both apply | both apply; `match` is matched against the notation's reading |
| **`prosody`** | both apply; without `kana`, `match` is matched against the engine's reading | both apply | both apply; the upspeak mora cannot be targeted | both apply; the engine applies `pitchScale`, `intonationScale` and `speedScale` after `prosody` | — |

### Fields of a `prosody` entry

| Field | Rule |
| --- | --- |
| `match` | required |
| `nth` | required if `match` occurs more than once |
| `pitch`, `length` | at least one required; both allowed |

### Speaker settings and a line's `voice`

| Field | Speaker (`speakers`) | Line `voice` |
| --- | --- | --- |
| `baseUrl` | required (optional for SHAREVOX, default port 50025) | not allowed (excluded by the type) |
| `styleId` | required | optional |
| `query.*` | optional | optional; merged field by field |
| `interrogativeUpspeak`, `revision` | optional | optional; `revision`s are joined |
| `katakanaEnglish`, `query.pauseLength`, `query.pauseLengthScale` | optional (not allowed for SHAREVOX) | as the speaker |

## Documentation

- User guide, `packages/website/content/en/` and `ja/`: the VOICEVOX and
  SHAREVOX package pages (the `kana` and `prosody` fields, the
  `accent_phrases` and `prosody` stages, and that a line with `kana`
  should keep the text its reading comes from, in `spokenText` or a
  string `text`).
- Skill `externals/voicevox/skills/celesta-voicevox/`: both fields, the
  notation's marks, the matching rules, the read-edit-write loop with
  `query.kana`, and turning a VOICEVOX editor take into `kana` and
  `prosody`; the SHAREVOX skill likewise.
- `skills/celesta/references/speech-plugins.md` where it lists line fields.

## Tests

Vitest, in TypeScript, against the existing engine fixture: a line with
`kana` makes the `/audio_query` → `/accent_phrases` → `/synthesis`
requests with the right parameters; the synthesized query has the
notation's phrases and `kana`; a line without `kana` keeps its old key; a
`kana` change changes the key, while a change of the source
(`spokenText ?? text`) or of `katakanaEnglish` alone does not; a line
with `kana` and a `<Span>` `text` but no `spokenText` is synthesized,
and its asset's `spokenText` is the notation;
a line with `audio` and `kana`, `prosody` or `voice` is passed through
untouched; an engine error on `/accent_phrases` becomes a
`NarrationError` at `accent_phrases`.

For `prosody`: a single match shifts pitch and scales lengths of exactly
the matched moras; a ramp interpolates as specified; unvoiced moras stay
at pitch 0; overlapping entries add and multiply; matches inside a mora
are refused; a part spanning two accent phrases matches; hiragana
matches katakana; no occurrence, an ambiguous `match` without `nth`, and
an `nth` past the last occurrence fail at `prosody` with the messages
above; `nth: 'all'` covers every occurrence; invalid shapes fail at
`config` before any request; a line without `prosody` keeps its old key;
the lip sync of a line with `length` follows the longer moras.

## Left to the builder

- The exact fixture data for `/accent_phrases` (record it from a real
  engine, as the existing fixtures are).
- Wording of errors and docs.
