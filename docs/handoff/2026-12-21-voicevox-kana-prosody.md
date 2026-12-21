# VOICEVOX narration lines take `kana` and `prosody`

`prepareNarration()` (and SHAREVOX's, through `prepareNarrationWith()`)
could set only the top-level AudioQuery values of a line. A line can now
fix its accent with `kana`, its reading in VOICEVOX's AquesTalk-like
notation, and adjust the pitch and length of parts of its reading with
`prosody`. The design, the approaches weighed, and the parameter
relationships are in
`docs/superpowers/specs/2026-12-21-voicevox-kana-accent-design.md`; the
plan is `docs/superpowers/plans/2026-12-21-voicevox-kana-prosody.md`.

## Change

- `externals/voicevox/js/src/prosody.ts` (new, no I/O): `NarrationProsody`;
  `checkProsody()` validates a line's entries at the `config` stage and
  normalizes them (`match` with hiragana folded to katakana and the
  notation's marks and whitespace removed; fields in a fixed order);
  `applyProsody()` matches each entry on whole moras of the joined reading
  (pause moras out, spanning accent phrases allowed), requires `nth` when a
  part occurs more than once, adds pitch (constant or a `[start, end]` ramp
  over the occurrence's moras) and multiplies consonant and vowel lengths.
  Moras with pitch 0 stay 0. Under `nth: 'all'` an overlapped mora is
  adjusted once per entry; across entries pitches add and lengths multiply.
- `narration.ts`:
  - `NarrationLine.kana` and `NarrationLine.prosody`. A line with `kana`
    needs no string `spokenText ?? text`; the guide says to keep one as the
    source of the reading.
  - With `kana`, a job calls `/audio_query` with the bare reading (no
    `enable_katakana_english`) for the engine's defaults, then
    `/accent_phrases?is_kana=true`, and replaces `accent_phrases` and
    `kana` in the query. `prosody` is applied to the final accent phrases
    before the voice's `query` settings and `/synthesis`.
  - `NarrationStage` gains `accent_phrases` and `prosody`.
  - Cache key: unchanged for lines without `kana` and with an empty or no
    `prosody` (pinned by a test on today's key). With `kana`, the key's
    `text` is the notation, `katakanaEnglish` is null, and `kana: true` is
    added; a non-empty normalized `prosody` is added. `CACHE_FORMAT` stays 1.
  - An engine error body with a string `detail.text` (VOICEVOX's answer to
    a malformed notation) is shown as that text.
  - `NarrationAsset.spokenText` is the source text, or the notation when
    the line has `kana` and no string source.
- `query.ts`: `VoicevoxAudioQuery.kana`.
- SHAREVOX needs no source change: SHAREVOX Engine 0.2.1 accepts
  `is_kana` with the same notation (`run.py` at tag 0.2.1).
- Docs: the VOICEVOX and SHAREVOX pages and the dialogue guide (en, ja),
  both READMEs, the `celesta-voicevox` skill (an "Accent and prosody"
  section with the agent's read-edit-write loop and how to turn a VOICEVOX
  editor take into `kana` and `prosody`), the SHAREVOX skill's narration
  reference, and the core skill's `speech-plugins.md`, `errors.md` and
  `dialogue.md`.

## Fixes from the whole-branch review

- A pitch pushed to 0 or below names every entry that moved that mora, not
  only the first.
- A `match` present in the reading but not on whole moras (`チ` in
  `アケチャ`) says so and shows the moras (`ア|ケ|チャ`), instead of "not in
  the reading".
- Lines sharing one `kana` (one synthesis) keep their own
  `narration.spokenText`.
- `@celesta.studio/sharevox` re-exports `NarrationProsody`.
- The guide and skills say plainly that Celesta neither updates nor checks
  `kana` (editing only the source text reuses the voice), and that `match`
  follows the engine's spelling (long vowels as the vowel, は/を as ワ/オ).
- Stale comments on the cache key and `spokenText` were brought up to date.

## Checks

- `pnpm --dir externals/voicevox/js test`: typecheck and 63 tests pass
  (`test/prosody.test.ts` for matching and applying,
  `test/narration.test.ts` for the request flow, keys, stages and the
  pass-through of lines with `audio`).
- `pnpm --dir externals/sharevox/js test`: 24 tests pass, including a
  `kana` + `prosody` line against the mock engine. SHAREVOX resolves
  `@celesta.studio/voicevox` through its built `dist`, so build that
  package first (`pnpm --dir externals/voicevox/js run build`).
- `pnpm run lint`: no findings in the changed packages.
- Against a local VOICEVOX Engine 0.25.2 (by hand, before implementing):
  `/accent_phrases?is_kana=true` returns phrases with pitch and lengths;
  a phrase without `'` answers 400 with `detail.text`
  `アクセントを指定していないアクセント句があります: …`; unvoiced moras
  (`デ_ス`'s `ス`) and `ッ` have pitch 0; `/audio_query` reports `kana`.
- A fresh worktree needs `pnpm --dir packages/react run codegen` and
  `pnpm run build:runtime` before the VOICEVOX package's typecheck and
  runtime tests pass (generated bindings and `packages/cli/dist` are
  gitignored).
