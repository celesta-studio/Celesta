# Accent notation for VOICEVOX narration lines

## Intent

`prepareNarration()` lets a line set only the top-level AudioQuery values
(`speedScale`, `pitchScale`, `intonationScale`, ...). The accent phrases
come from the engine's reading of the text and cannot be changed per line.
The user wants to fix a line's accent, mainly for emphasis and emotion, by
writing marks in VOICEVOX's AquesTalk-like notation (`'` for the accent,
`/` for a phrase boundary). Lines are written and edited by an agent; a
take tuned in the VOICEVOX editor can be turned into this notation by the
agent as well.

- **Goals:** a line can give its reading in AquesTalk-like notation; the
  WAV, the lip sync, the timing and the cache follow it; an agent can read
  the engine's current notation for a line, change a mark, and write it
  back.
- **Non-goals:** per-mora pitch or length edits (a later addition on the
  same path); importing VOICEVOX editor projects (`.vvproj`) directly;
  AivisSpeech and COEIROINK, which have no `prepareNarration()` on this
  path.
- **Anti-goals:** existing cache entries all invalidated by the change;
  a notation the engine rejects surfacing as a vague error that does not
  name the line.

## Approaches

| Approach | Trade-off |
| --- | --- |
| **A. The line gives the whole reading in AquesTalk-like notation** (picked) | VOICEVOX's own notation: nothing new to learn, documented by VOICEVOX. The notation must be rewritten when the line's wording changes. |
| B. Override the accent of some accent phrases by their kana (`accents: { 'アケチャ': 0 }`) | Survives wording changes; a notation of Celesta's own, ambiguous when two phrases read the same, and cannot move phrase boundaries. |
| C. Override `accent_phrases` with raw JSON | Simplest to build; unreadable, and breaks on any wording change. |

A was picked: an agent writes the lines, so writing the whole reading is
cheap, and the notation being VOICEVOX's own outweighs B's robustness.

## Design

### Line field

`NarrationLine` gains `kana?: string`, the line's reading in AquesTalk-like
notation, for example:

```ts
{ id: 'warn', speaker: 'zunda', text: '絶対に開けちゃダメなのだ！', kana: "ゼッタイニ/アケチャ'/ダメ'ナノダ" }
```

- When set, the engine reads `kana` instead of `spokenText ?? text`, and
  the line's `text` no longer has to be a string (a line with `<Span>`s
  needs no `spokenText`).
- `text` (the subtitle) is unaffected.
- An empty or non-string `kana` fails at the `config` stage.

### Requests

With `kana` set, a job:

1. Calls `POST /audio_query` with `text` = the notation with its marks
   (`'`, `/`, `、`, `_`, `？`) removed, to get the engine's own defaults
   for every other AudioQuery field. This keeps engines that lack fields
   (SHAREVOX has no `pauseLength`) and future fields correct without
   Celesta hard-coding them.
2. Calls `POST /accent_phrases?text=<kana>&speaker=<styleId>&is_kana=true`;
   its moras already carry the speaker's pitch and lengths.
3. Replaces the query's `accent_phrases` with that result and sets its
   `kana` to the line's notation, then applies the voice's `query`
   settings and calls `/synthesis` as today.

`katakanaEnglish` is not sent to `/accent_phrases` when `is_kana` is true
(it does not apply to notation).

### Errors

`NarrationStage` gains `'accent_phrases'`. The engine answers a malformed
notation with an error status and a message; the `NarrationError` names
the line, the speaker, the stage, and the engine's message.

### Cache

`kana` is part of the key input, added only when the line sets it, so
every existing entry keeps its key. `CACHE_FORMAT` stays 1. Entries store
the final query as today, whose `kana` is the notation the WAV was made
from.

### Reading the current notation

Every AudioQuery the engine returns has a read-only `kana` with the
engine's own notation for the text (VOICEVOX Engine 0.25.2 reads
`絶対に開けちゃダメなのだ！` as `ゼッタイニ'/アケチャ'/ダメ'ナ/ノダ'`). It is
already in `narration.query.kana` and in the entry JSON. `VoicevoxAudioQuery`
gains `kana?: string` so the field is typed. The skill tells an agent to
read it, move a mark, and put the result in the line's `kana`.

`NarrationAsset.spokenText` ("the text the engine read") is the notation
when the line sets `kana`.

### SHAREVOX

`@celesta.studio/sharevox` goes through `prepareNarrationWith()`, so its
lines get `kana` too. Whether SHAREVOX Engine 0.2.1 accepts `is_kana` on
`/accent_phrases` is to be checked against the engine; if it does not,
`SHAREVOX_ENGINE.check` refuses `kana` at the `config` stage with a
message saying so, like it refuses `katakanaEnglish`.

## Documentation

- User guide, `packages/website/content/en/` and `ja/`: the VOICEVOX and
  SHAREVOX package pages (the `kana` field and the `accent_phrases` stage).
- Skill `externals/voicevox/skills/celesta-voicevox/`: the field, the
  notation's marks, and the read-edit-write loop with `query.kana`; the
  SHAREVOX skill if SHAREVOX supports it.
- `skills/celesta/references/speech-plugins.md` where it lists line fields.

## Tests

Vitest, in TypeScript, against the existing engine fixture: a line with
`kana` makes the `/audio_query` → `/accent_phrases` → `/synthesis`
requests with the right parameters; the synthesized query has the
notation's phrases and `kana`; a line without `kana` keeps its old key; a
`kana` change changes the key; an engine error on `/accent_phrases`
becomes a `NarrationError` at `accent_phrases`.

## Left to the builder

- The exact fixture data for `/accent_phrases` (record it from a real
  engine, as the existing fixtures are).
- Wording of errors and docs.
