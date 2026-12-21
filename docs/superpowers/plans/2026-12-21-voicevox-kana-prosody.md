# VOICEVOX narration: accent notation and prosody Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a `prepareNarration()` line give its reading in AquesTalk-like notation (`kana`) and adjust the pitch and length of parts of its reading (`prosody`).

**Architecture:** A new pure module `prosody.ts` validates, normalizes and applies `prosody` entries to accent phrases. `narration.ts` gains the two line fields: `kana` switches a job to `/audio_query` (for defaults) + `/accent_phrases?is_kana=true`, `prosody` is applied to the accent phrases before the voice's `query` settings and `/synthesis`. Both enter the cache key only when set. SHAREVOX inherits both through `prepareNarrationWith()`.

**Tech Stack:** TypeScript, Vitest 5, Node `http` mock engine (existing in `test/narration.test.ts`), pnpm workspaces.

**Spec:** `docs/superpowers/specs/2026-12-21-voicevox-kana-accent-design.md`

## Global Constraints

- Tests are TypeScript with Vitest and import `../src`; the package's `test` script runs `tsc -b test && vitest run`.
- Narrow red/green runs: `pnpm --dir externals/voicevox/js exec vitest run <file> -t '<name>'`. Full run once per task: `pnpm --dir externals/voicevox/js test`.
- `CACHE_FORMAT` stays `1`. A line without `kana` and without a non-empty `prosody` keeps exactly today's key input (no new fields, not even `null`).
- No parameter pair is mutually exclusive. On a line with `audio`, `voice`, `kana` and `prosody` are ignored, not refused.
- A line with `kana` does not need a string `spokenText ?? text`.
- `NarrationStage` is `'config' | 'audio_query' | 'accent_phrases' | 'prosody' | 'synthesis' | 'write'`.
- Notation marks: `'`, `/`, `、`, `_`, `？` (full-width question mark).
- User-guide changes go to both `packages/website/content/en/` and `packages/website/content/ja/`. Japanese docs use established terms (アクセント句, モーラ, AquesTalk風記法); do not coin words.
- Every fix is a new commit; never amend.

## Review Focus

- A `match` copied straight from `kana` with marks or spaces (`"ダ'メ"`, `"ダ メ"`) is expected to match `ダメ`; one that is only marks fails at `config` (Task 1).
- `nth: 'all'` with overlapping occurrences (`'ダダ'` in `ダダダ`) is expected to adjust each mora once, not twice (Task 1).
- A pitch ramp across an unvoiced mora is expected to keep that mora at 0 while the voiced moras around it keep their place on the ramp (Task 1).
- `prosody: []` is expected to behave exactly like no `prosody`, cache key included (Task 3).
- A typographic apostrophe in `kana` (`ゼッタイニ’`), which the engine refuses, is expected to fail at `accent_phrases` with the engine's own explanation (`detail.text`), not a raw JSON dump (Task 2).

---

## File Structure

- Create `externals/voicevox/js/src/prosody.ts` — `NarrationProsody` type; config-time validation; normalization for the cache key; matching and applying to accent phrases. Pure, no I/O.
- Create `externals/voicevox/js/test/prosody.test.ts` — unit tests for the above with hand-built accent phrases.
- Modify `externals/voicevox/js/src/query.ts` — `VoicevoxAudioQuery.kana?: string`.
- Modify `externals/voicevox/js/src/narration.ts` — line fields, stages, key input, request flow, asset `spokenText`, error detail extraction.
- Modify `externals/voicevox/js/src/index.ts` — export `NarrationProsody`.
- Modify `externals/voicevox/js/test/narration.test.ts` — mock `/accent_phrases`; integration tests.
- Modify `externals/sharevox/js/test/narration.test.ts` — one `kana` + `prosody` test.
- Docs: `packages/website/content/{en,ja}/docs/05-(packages)/03-voicevox.md`, `05-sharevox.md`; `externals/voicevox/js/README.md`; `externals/sharevox/js/README.md`; `externals/voicevox/skills/celesta-voicevox/SKILL.md`; `externals/sharevox/skills/celesta-sharevox/SKILL.md`; `skills/celesta/references/speech-plugins.md`, `errors.md`, `dialogue.md`; `packages/website/content/{en,ja}/docs/03-(guides)/07-dialogue.md`.
- Create `docs/handoff/2026-12-21-voicevox-kana-prosody.md` — the handoff note `AGENTS.md` asks for.

---

### Task 1: `prosody.ts` — validate, normalize, match and apply

**Files:**
- Create: `externals/voicevox/js/src/prosody.ts`
- Test: `externals/voicevox/js/test/prosody.test.ts`

**Interfaces:**
- Consumes: `VoicevoxAccentPhrase`, `VoicevoxMora` from `./query.js`.
- Produces:
  ```ts
  export interface NarrationProsody {
    match: string;
    nth?: number | 'all';
    pitch?: number | readonly [number, number];
    length?: number;
  }
  /** Throws fail(message) for a malformed `prosody`; returns the normalized entries (empty array for undefined). */
  export function checkProsody(prosody: unknown, fail: (message: string) => Error): NarrationProsody[];
  /** A copy of `phrases` with every entry applied. Throws fail(message) when an entry cannot be placed. */
  export function applyProsody(
    phrases: readonly VoicevoxAccentPhrase[],
    prosody: readonly NarrationProsody[],
    fail: (message: string) => Error,
  ): VoicevoxAccentPhrase[];
  ```
  "Normalized" means: `match` folded (hiragana U+3041–U+3096 → katakana by +0x60) and stripped of `'`, `/`, `、`, `_`, `？` and whitespace; keys in the order `match, nth, pitch, length`; absent fields omitted. Later tasks put the normalized array in the cache key as is.

- [ ] **Step 1: Write the failing tests** in `test/prosody.test.ts`. Build phrases with a helper `phrase(...moras: [text: string, pitch: number][])` that sets `vowel: 'a'`, `vowel_length: 0.1`, `consonant: 'k'`, `consonant_length: 0.05` (use `consonant: null, consonant_length: null` for `ン`). Readings used below: `ダメ|ダメ|ゼッタイ|ダメナノダ` (phrases as separated, `ッ` pitch 0) and `ダダダ`.

  - `checkProsody` returns `[]` for `undefined` and for `[]`.
  - `checkProsody([{ match: "だ'め " , nth: 2, pitch: [0, 0.4], length: 1.5 }])` deep-equals `[{ match: 'ダメ', nth: 2, pitch: [0, 0.4], length: 1.5 }]`.
  - `checkProsody` throws, each matching the regex: not an array → `/prosody must be an array/`; `{ match: "'/" , pitch: 1 }` → `/prosody\[0\]\.match must be a non-empty string of kana/`; `nth: 0`, `nth: 1.5`, `nth: 'first'` → `/prosody\[0\]\.nth must be a positive integer or 'all'/`; `pitch: NaN`, `pitch: [0]`, `pitch: [0, Infinity]` → `/prosody\[0\]\.pitch must be a finite number or a pair of them/`; `length: 0`, `length: -1` → `/prosody\[0\]\.length must be a finite number above 0/`; `{ match: 'ダ' }` → `/prosody\[0\] sets neither pitch nor length/`.
  - Single match: on `コンニチワ|ズンダモンナ|ノダ`, `{ match: 'ズンダ', pitch: 0.3, length: 2 }` adds 0.3 to the pitch of `ズ`,`ン`,`ダ` only, doubles their `vowel_length`, doubles `consonant_length` where not null, keeps null as null, and leaves every other mora and every `pause_mora` deep-equal to the input. The input array is not mutated.
  - Span across phrases: `{ match: 'ワズ', pitch: 0.1 }` adjusts `ワ` and `ズ`.
  - Inside a mora: on a phrase `アケチャ` (mora texts `ア`,`ケ`,`チャ`), `{ match: 'ャ', pitch: 0.1 }` throws `/prosody\[0\]: 'ャ' is not in the reading 'アケチャ'/`.
  - Ambiguous: on `ダメ|ダメ|ゼッタイ|ダメナノダ`, `{ match: 'ダメ', pitch: 0.1 }` throws with exactly the message
    `prosody[0]: 'ダメ' matches 3 times: (1) [ダメ]ダメゼッ… (2) ダメ[ダメ]ゼッタイ… (3) …ゼッタイ[ダメ]ナノダ; add \`nth\``.
  - `nth: 3` adjusts only the third `ダメ`; `nth: 4` throws `/prosody\[0\]: 'ダメ' matches 3 times, so `nth` 4 has none/`; `nth: 'all'` adjusts all three.
  - Overlap within one entry: on `ダダダ`, `{ match: 'ダダ', nth: 'all', pitch: 0.1 }` adds exactly 0.1 to each of the three moras.
  - Overlap across entries: `[{ match: 'ゼッタイ', pitch: 0.2, length: 2 }, { match: 'タイ', pitch: 0.1, length: 1.5 }]` gives `タ` and `イ` +0.3 and ×3; reversing the array gives the same result (`assert.deepEqual`).
  - Ramp with an unvoiced mora: `{ match: 'ゼッタイ', pitch: [0, 0.3] }` adds 0, —, 0.2, 0.3 to `ゼ`, `ッ`, `タ`, `イ` (k counts `ッ`), and `ッ` stays exactly 0. A one-mora ramp `{ match: 'ゼ', pitch: [0.2, 0.5] }` adds 0.2.
  - Pitch at or below 0: `{ match: 'ゼ', pitch: -10 }` throws `/prosody\[0\]: the pitch of 'ゼ' would be -?\d+\.\d\d; keep it above 0/`.

- [ ] **Step 2: Run them to see them fail**

  Run: `pnpm --dir externals/voicevox/js exec vitest run test/prosody.test.ts`
  Expected: FAIL — cannot resolve `../src/prosody.js`.

- [ ] **Step 3: Implement `checkProsody` and `applyProsody` in `src/prosody.ts`.**

  Matching: flatten the moras of all phrases (not `pause_mora`) into one list, join their `text` into the reading, record each mora's start and end offset. An occurrence is every index `i` (stepping by 1, so overlaps count) where `reading.startsWith(match, i)`, `i` is a mora start and `i + match.length` is a mora end. Not-found message: `prosody[${index}]: '${match}' is not in the reading '${reading}'`. Ambiguity context: up to four characters before and after, `…` where the reading continues. Applying: for each entry, collect the set of mora indexes to adjust (first covering occurrence wins under `'all'`, so each mora appears once with its own k and n from that occurrence); accumulate pitch deltas (sum) and length factors (product) per mora across entries; then build the copy, skipping pitch for moras whose input pitch is 0, and check every adjusted pitch is above 0 (`toFixed(2)` in the message).

- [ ] **Step 4: Run them to see them pass**

  Run: `pnpm --dir externals/voicevox/js exec vitest run test/prosody.test.ts`
  Expected: PASS.

- [ ] **Step 5: Commit**

  ```bash
  git add externals/voicevox/js/src/prosody.ts externals/voicevox/js/test/prosody.test.ts
  git commit -m "feat(voicevox): match and apply prosody adjustments to accent phrases"
  ```

---

### Task 2: `kana` in `prepareNarrationWith()`

**Files:**
- Modify: `externals/voicevox/js/src/query.ts`, `externals/voicevox/js/src/narration.ts`
- Test: `externals/voicevox/js/test/narration.test.ts`

**Interfaces:**
- Consumes: nothing from Task 1.
- Produces:
  - `VoicevoxAudioQuery.kana?: string` (read-only AquesTalk-like notation the engine reports).
  - `NarrationLine.kana?: string`.
  - `NarrationStage` with `'accent_phrases'` and `'prosody'` added (Task 3 uses `'prosody'`).
  - `ResolvedSettings`/`Job` carry `kana: string | undefined`; `keyInput(engine, text, settings, revision)` where, for a job with `kana`, `text` is the notation, `katakanaEnglish` is `null`, and the object gains `kana: true` after the existing fields.

- [ ] **Step 1: Extend the mock and write the failing tests.** In `mockEngine`, answer `/accent_phrases` by default with `structuredClone(fixture.accent_phrases)` whose first phrase has `accent: 3` and first mora `pitch: 6.5` (a marker the `/audio_query` answer lacks). New tests:

  - `a line with kana is synthesized from its notation`: line `{ id: 'k', speaker: 'zunda', text: 'こんにちは、ずんだもんなのだ', kana: "コンニチワ'、ズンダ'モンナ/ノダ'" }`, speaker `zunda` with `katakanaEnglish: true`. Assert request paths are `['/audio_query', '/accent_phrases', '/synthesis']` in that order; `/audio_query` params are `{ text: 'コンニチワズンダモンナノダ', speaker: '3' }` (no `enable_katakana_english`); `/accent_phrases` params are `{ text: "コンニチワ'、ズンダ'モンナ/ノダ'", speaker: '3', is_kana: 'true' }`; the synthesized query's first mora pitch is 6.5 and its `kana` is the notation; `futureField` survives; `narration.spokenText` is `'こんにちは、ずんだもんなのだ'`; the saved entry's `input.text` is the notation, `input.kana` is `true`, `input.katakanaEnglish` is `null`.
  - `kana lines are keyed by their notation`: after the line above is cached, changing `text`, adding `spokenText`, or toggling the speaker's `katakanaEnglish` makes no request; changing `kana` makes one `/accent_phrases` and one `/synthesis`.
  - `a line without kana keeps its key`: `script[0]`'s `narration.key` is exactly `'844c68c3d510d4ca5a445b4946bde7e9'` (today's key; `baseUrl` is not in it), and its saved `input` has exactly the keys `['format','engine','text','styleId','query','interrogativeUpspeak','katakanaEnglish','revision','scriptRevision']`.
  - `kana needs no string source`: `{ id: 's', speaker: 'zunda', text: ['a', 'b'], kana: "ア'" }` is synthesized, its `narration.spokenText` is `"ア'"`, and the narrated line goes through `planDialogue([line], { fps: 30 })` from `@celesta.studio/character` without throwing (it skips `spokenTextOf()` because the line has `lipSync`).
  - In `configuration errors fail before any request`, add: `kana: ''` and `kana: 3` reject with `/failed at config: `kana` must be a non-empty string in AquesTalk-like notation/`.
  - In `an unavailable engine and malformed answers are reported by stage`, add a mock answering `/accent_phrases` with status 400 and body `{"detail":{"text":"アクセントを指定していないアクセント句があります: ゼッタイニ’","error_name":"ACCENT_NOTFOUND"}}`; a line with `kana: 'ゼッタイニ’'` rejects with an error whose `stage` is `'accent_phrases'` and whose message matches `/answered 400: アクセントを指定していないアクセント句があります: ゼッタイニ’$/`.
  - In `lines with their own audio are passed through without synthesis`, give `handWritten` `kana: "ア'"`, `prosody: [{ match: 'ア', pitch: 1 }]` and `voice: { styleId: 1 }`, and keep the existing assertions (same object back, no request for it).

- [ ] **Step 2: Run them to see them fail**

  Run: `pnpm --dir externals/voicevox/js exec vitest run test/narration.test.ts -t 'kana'`
  Expected: FAIL — requests go to `/audio_query` with the text; no `/accent_phrases`. `a line without kana keeps its key` PASSES already: it pins today's key before `narration.ts` changes. If it fails here, fix the test's literal from today's code before going on.

- [ ] **Step 3: Implement in `narration.ts`.**
  - Validation: when `line.kana !== undefined` and it is not a non-empty string, `fail('`kana` must be a non-empty string in AquesTalk-like notation')`. The string-source check (`text` not a string → "give the line a `spokenText`", empty spoken text) runs only when there is no `kana`. The job's engine text is `kana ?? spokenText ?? text`.
  - Request flow when `kana` is set: `/audio_query` with `text` = notation minus the marks (do not send `enable_katakana_english`), then `/accent_phrases` with `text`, `speaker`, `is_kana=true` under stage `'accent_phrases'`; the answer must be a JSON array (else `fail('accent_phrases', 'the engine returned accent phrases that are not a JSON array')`); set `query.accent_phrases` to it and `query.kana` to the notation. Then the existing `Object.assign(query, settings.query)` and `/synthesis`.
  - `request()`: when the error body parses as JSON with a string `detail.text`, use that string as the detail instead of the raw body.
  - `NarrationAsset.spokenText`: `spokenText ?? text` when it is a string, else the notation; update its doc comment to "The text the line's reading comes from, or the notation when the line has `kana` and no string source."
  - Doc comments on `NarrationLine.kana` (what it is, that it wins over `spokenText ?? text` for the engine, that the guide says to keep the source).

- [ ] **Step 4: Run them to see them pass**

  Run: `pnpm --dir externals/voicevox/js exec vitest run test/narration.test.ts`
  Expected: PASS (new and existing).

- [ ] **Step 5: Full package run**

  Run: `pnpm --dir externals/voicevox/js test`
  Expected: typecheck clean, all tests PASS.

- [ ] **Step 6: Commit**

  ```bash
  git add externals/voicevox/js/src/query.ts externals/voicevox/js/src/narration.ts externals/voicevox/js/test/narration.test.ts
  git commit -m "feat(voicevox): synthesize narration lines from AquesTalk-like kana"
  ```

---

### Task 3: `prosody` in `prepareNarrationWith()`

**Files:**
- Modify: `externals/voicevox/js/src/narration.ts`, `externals/voicevox/js/src/index.ts`
- Test: `externals/voicevox/js/test/narration.test.ts`

**Interfaces:**
- Consumes: `NarrationProsody`, `checkProsody`, `applyProsody` from Task 1; stage `'prosody'` and the `kana` flow from Task 2.
- Produces: `NarrationLine.prosody?: readonly NarrationProsody[]`; `export type { NarrationProsody } from './prosody.js'` in `index.ts`; key input gains `prosody: <normalized array>` after `kana` (or after `scriptRevision` when there is no `kana`) only when the normalized array is non-empty.

- [ ] **Step 1: Write the failing tests.**

  - `prosody adjusts the synthesized moras and the lip sync follows`: `script[0]`-like line with `prosody: [{ match: 'ズンダ', pitch: 0.3, length: 2 }]`. The `/synthesis` body's `ズ`,`ン`,`ダ` moras equal the fixture's +0.3 pitch and ×2 lengths; other moras equal the fixture; `lines[0].lipSync!.durationInSeconds` equals `lipSyncFromVoicevox(lines[0].narration!.query, { interrogativeUpspeak: true }).durationInSeconds` and is greater than the same computed from the unadjusted fixture.
  - `prosody applies after kana`: with the Task 2 mock marker, `kana` plus `prosody: [{ match: 'コ', pitch: 0.1 }]` gives a first-mora pitch of 6.6 in the `/synthesis` body.
  - `prosody enters the key only when set`: `prosody: []` makes no request after the plain line is cached and the entry key is unchanged; adding `[{ match: 'ズンダ', pitch: 0.3 }]` synthesizes once; the same entry written as `[{ match: 'ずんだ', pitch: 0.3 }]` is then a cache hit; the saved `input.prosody` is `[{ match: 'ズンダ', pitch: 0.3 }]`.
  - `prosody that cannot be placed fails at prosody`: `[{ match: 'ン', pitch: 0.1 }]` rejects with `error.stage === 'prosody'` and a message matching `/'ン' matches 3 times: .*; add `nth`/`; no entry is written.
  - In `configuration errors fail before any request`: `prosody: [{ match: 'ダ' }]` rejects with `/failed at config: prosody\[0\] sets neither pitch nor length/` and no request is made.

- [ ] **Step 2: Run them to see them fail**

  Run: `pnpm --dir externals/voicevox/js exec vitest run test/narration.test.ts -t 'prosody'`
  Expected: FAIL — the moras are unchanged.

- [ ] **Step 3: Implement.** In validation, `const prosody = checkProsody(line.prosody, fail)` (only for lines without `audio`); carry it on the job; add it to the key input as specified. In `runJob`, after the accent phrases are final (either path) and before `Object.assign(query, settings.query)`, when the array is non-empty: `query.accent_phrases = applyProsody(query.accent_phrases, prosody, (message) => fail('prosody', message))`. Doc comment on `NarrationLine.prosody`. Export the type from `index.ts`.

- [ ] **Step 4: Run them to see them pass**

  Run: `pnpm --dir externals/voicevox/js exec vitest run test/narration.test.ts`
  Expected: PASS.

- [ ] **Step 5: Full package run**

  Run: `pnpm --dir externals/voicevox/js test`
  Expected: typecheck clean, all tests PASS.

- [ ] **Step 6: Commit**

  ```bash
  git add externals/voicevox/js/src/narration.ts externals/voicevox/js/src/index.ts externals/voicevox/js/test/narration.test.ts
  git commit -m "feat(voicevox): adjust narration pitch and length with prosody"
  ```

---

### Task 4: SHAREVOX inherits `kana` and `prosody`

**Files:**
- Test: `externals/sharevox/js/test/narration.test.ts`

**Interfaces:**
- Consumes: `NarrationLine.kana`, `NarrationLine.prosody` (via `SharevoxNarrationLine extends NarrationLine`).

- [ ] **Step 1: Write the test** `kana and prosody reach SHAREVOX Engine`: extend the SHAREVOX mock to answer `/accent_phrases` with the recorded query's `accent_phrases`; a line with `kana` (the recorded query's own `kana` if it has one, else a notation built from its moras with one `'` per phrase) and `prosody: [{ match: <first mora's text>, nth: 1, pitch: 0.1 }]` (`nth: 1`, since that text may occur again in the reading; pitch only, because SHAREVOX's lip sync times the moras from the WAV and throws when the mock WAV's length disagrees with lengthened moras) makes `/audio_query`, `/accent_phrases` (with `is_kana: 'true'`, no `enable_katakana_english`), `/synthesis`, and the synthesized first mora's pitch is the recorded one + 0.1.

- [ ] **Step 2: Run it**

  Run: `pnpm --dir externals/sharevox/js test`
  Expected: PASS without source changes (the behavior comes from Task 2 and 3). If it fails, the failure is a bug in Task 2/3's shared code: fix it there, not in `sharevox`.

- [ ] **Step 3: Commit**

  ```bash
  git add externals/sharevox/js/test/narration.test.ts
  git commit -m "test(sharevox): cover kana and prosody narration lines"
  ```

---

### Task 5: User guide, READMEs and skills

**Files:**
- Modify: `packages/website/content/en/docs/05-(packages)/03-voicevox.md`, `packages/website/content/ja/docs/05-(packages)/03-voicevox.md`, `packages/website/content/en/docs/05-(packages)/05-sharevox.md`, `packages/website/content/ja/docs/05-(packages)/05-sharevox.md`, `externals/voicevox/js/README.md`, `externals/sharevox/js/README.md`, `externals/voicevox/skills/celesta-voicevox/SKILL.md`, `externals/sharevox/skills/celesta-sharevox/SKILL.md`, `skills/celesta/references/speech-plugins.md`

**Interfaces:**
- Consumes: the field names, stages and messages of Tasks 1–3.

- [ ] **Step 1: VOICEVOX user guide (en and ja, same content).** Under "Synthesize a script" / 「台本から音声を合成する」, add a subsection on accent and prosody: the `kana` field with the spec's example (`"ゼッタイニ'/アケチャ'/ダ'メナノダ"`), the marks (`'` accent, every phrase needs one, after the last mora for a flat phrase; `/`; `、`; `_`; `？`), that `text` stays the subtitle and that the line should keep the text its reading comes from in `spokenText` or a string `text`; the `prosody` field with the spec's example, relative values, `[start, end]` ramps, the matching rules (katakana reading, hiragana and marks folded, mora boundaries, `nth` / `'all'`), and that unvoiced moras keep pitch 0; the parameter-relationship table for line fields (from the spec, translated for ja); the new `accent_phrases` and `prosody` stages in the error description; `NarrationProsody` in the exported types list.

- [ ] **Step 2: SHAREVOX user guide (en and ja).** One paragraph: `kana` and `prosody` work as in VOICEVOX; link to the VOICEVOX page section.

- [ ] **Step 3: READMEs.** `externals/voicevox/js/README.md`: the two fields in "Synthesizing a script" with a short example and `NarrationProsody` in the exports list. `externals/sharevox/js/README.md`: one line that they are supported.

- [ ] **Step 4: Skills.** `celesta-voicevox/SKILL.md`: add `kana` and `prosody` rows to the line-field table; a section "Accent and prosody" with the agent loop — read `narration.query.kana` (or the entry JSON's `query.kana`) for the engine's current notation, move marks, write `kana`; take `match` from the same reading; after editing `spokenText`/`text`, derive `kana` again; to convert a VOICEVOX editor take, compare its moras with the engine's query for the same notation and write the differences as `prosody`; the every-phrase-needs-`'` rule; the `prosody` stage messages and what to do (`nth`, longer `match`). `celesta-sharevox/SKILL.md`: one line that both fields work as in the VOICEVOX skill. `skills/celesta/references/speech-plugins.md`: mention both fields in the VOICEVOX and SHAREVOX sections. `skills/celesta/references/errors.md`: rows for `failed at accent_phrases` (fix the notation; every phrase needs a `'`; use ASCII `'`, not `’`) and `failed at prosody` (add `nth` or lengthen `match`; the reading is in `query.kana`). `skills/celesta/references/dialogue.md`: next to the `spokenText` bullet, one line that `prepareNarration()` lines can also carry `kana` and `prosody` (see the VOICEVOX skill).

- [ ] **Step 4b: Dialogue guide (en and ja).** In `packages/website/content/{en,ja}/docs/03-(guides)/07-dialogue.md`, the `prepareNarration()` paragraph says only lines whose spoken text or voice changes are synthesized again; add `kana` and `prosody` to that list and link to the VOICEVOX page section.

- [ ] **Step 5: Check**

  Run: `git diff --stat` and read each changed file once.
  Expected: en and ja pages carry the same sections; field names, stage names and the example notation match the code.

- [ ] **Step 6: Commit**

  ```bash
  git add packages/website/content externals/voicevox/js/README.md externals/sharevox/js/README.md externals/voicevox/skills externals/sharevox/skills skills/celesta/references
  git commit -m "docs: document kana and prosody for VOICEVOX and SHAREVOX narration"
  ```

---

### Task 6: Handoff note

**Files:**
- Create: `docs/handoff/2026-12-21-voicevox-kana-prosody.md`

- [ ] **Step 1: Write the note** (as `AGENTS.md` asks): the specification in a few lines with a link to the spec; implementation details (`prosody.ts`, the `kana` request flow, key input rules, `detail.text` in `request()`); the checks run (`pnpm --dir externals/voicevox/js test`, `pnpm --dir externals/sharevox/js test`) and their results; anything verified against a real engine.

- [ ] **Step 2: Commit** (notes only, so CI is skipped)

  ```bash
  git add docs/handoff/2026-12-21-voicevox-kana-prosody.md
  git commit -m "docs: hand off VOICEVOX kana and prosody [ci skip]"
  ```

  If this commit would end up the newest on the pull request, fold the note into Task 5's commit instead, so the required checks still report.
