---
name: celesta-sharevox
description: Synthesize narration and character dialogue with a local SHAREVOX Engine, fix a line's accent and intonation, and lip-sync mouths to its timing. Use when a Celesta project imports `@celesta-plugin/sharevox` (prepareNarration, timingFromSharevox, lipSyncFromSharevox) or uses SHAREVOX voices.
---

# SHAREVOX for Celesta (`@celesta-plugin/sharevox`)

Characters, subtitles, timing a script from its voices, voice folders and ducking are engine-neutral and live in the core `celesta` skill (its dialogue reference); this skill covers only what is SHAREVOX-specific. Add the plugin with `celesta plugin add sharevox`; **never `npm install` it**.

SHAREVOX Engine (default port **50025**, served while the SHAREVOX app is
open) serves VOICEVOX's API and synthesizes a query as VOICEVOX does: the
same 93.75 Hz phoneme grid, so the WAV's length equals the query timing to
the sample (checked on SHAREVOX 0.2.1, every voice, speeds 0.7–1.5, upspeak
on and off, 24000 Hz output). Use `@celesta-plugin/sharevox`, built on
`@celesta-plugin/voicevox` (it bundles it):

```ts
import { prepareNarration } from '@celesta-plugin/sharevox';

export async function prepare() {
  const lines = await prepareNarration(SCRIPT, {
    speakers: {
      black: { styleId: 21 },                                 // らごぱすブラック; baseUrl defaults to http://127.0.0.1:50025
      ami: { styleId: 14, query: { speedScale: 1.1 } },       // 小春音アミ ノーマルv3
    },
  });
  plan = await planDialogue(lines, { fps: 30 });
}
```

The lines, options, cache, `line.narration`, and `NarrationError` follow
[references/narration.md](references/narration.md), which is the whole
reference for `prepareNarration()`. Where SHAREVOX differs from a VOICEVOX
Engine:

- `baseUrl` is optional (`SHAREVOX_DEFAULT_URL`, `http://127.0.0.1:50025`).
- `query.pauseLength`, `query.pauseLengthScale`, and `katakanaEnglish` fail
  at the `config` stage: SHAREVOX has none of them and would ignore them
  while the mouth would not. Lengthen pauses with a line's `gap` or
  `speedScale`; write English readings in kana in `spokenText`.
- Cache keys include the engine, so a SHAREVOX voice never reuses a VOICEVOX
  entry with the same style id and text.
- Same as VOICEVOX: a line's `kana` (accent, in AquesTalk-like notation) and
  `prosody` (pitch and length of parts of the reading); see
  [Accent and prosody](references/narration.md#accent-and-prosody).
- The lip sync is built from the query **and the WAV**: some voices
  (らごぱすブラック/ホワイト) start the first mora after a pause or the
  leading silence with 0.15–0.35 s of silence, so the start of such a mora
  is moved to where the WAV's voice begins (mouth closed until then).
  Every other boundary is the engine's.

For a WAV synthesized elsewhere: `timingFromSharevox(query, wav, options?)`
(a `SpeechTiming` like `timingFromVoicevox`'s; `exact: false` when a start
was moved; `pauseLength`/`pauseLengthScale` in the query are ignored, as
SHAREVOX ignores them; throws when the WAV's length is not the query's) and
`lipSyncFromSharevox(query, wav, options?)` or `lipSyncFromSharevox(timing)`.
`@celesta-plugin/voicevox` pointed at port 50025 also synthesizes SHAREVOX
voices with correct subtitle lengths, but the mouth opens early after
pauses with those voices; prefer the SHAREVOX plugin.
