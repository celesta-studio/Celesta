# Synthesizing a script with COEIROINK

`prepareNarration(lines, options)` from `@celesta-plugin/coeiroink` makes the
voices for a script with a local COEIROINK v2 engine in `prepare()`, so no
WAV paths are written by hand. It returns the lines with `audio`, `lipSync`,
and `narration` set, in order, ready for `planDialogue()` (see the `celesta`
skill's dialogue reference). The engine is never installed or started for
you: open the COEIROINK app first, which serves the engine on port 50032. A
line takes three requests: `/v1/estimate_prosody`,
`/v1/predict_with_duration`, and `/v1/process`.

```tsx
import { planDialogue } from '@celesta.studio/character';
import type { DialoguePlan } from '@celesta.studio/character';
import { prepareNarration } from '@celesta-plugin/coeiroink';
import type { CoeiroinkNarrationLine, NarratedLine } from '@celesta-plugin/coeiroink';

const SCRIPT: CoeiroinkNarrationLine[] = [
  { id: 'intro', speaker: 'tsukuyomi', text: 'こんにちは。' },
  { id: 'reply', speaker: 'tsukuyomi', text: 'よろしくね。', expression: 'happy' },
];

let plan: DialoguePlan<NarratedLine<CoeiroinkNarrationLine>>;
export async function prepare() {
  const lines = await prepareNarration(SCRIPT, {
    speakers: {
      tsukuyomi: { speakerUuid: '3c37646f-3881-5374-2a83-149267990abc', styleId: 0, settings: { speedScale: 1.1 } },
    },
    cacheDir: './.celesta/voices', // the default; relative to the entry file
  });
  plan = await planDialogue(lines, { fps: 30 });
}
// <DialogueSeries plan={plan} views={{ tsukuyomi: tsukuyomiView }} />
```

Each line is a `DialogueLine` plus:

| Field | Notes |
| --- | --- |
| `id` | Required and unique; errors name it. |
| `speaker` | Key of `options.speakers` (and of `<DialogueSeries views>`). Required unless the line has its own `audio`. |
| `spokenText` | What the engine reads, e.g. a reading for `HP` or text without `<Span>`s; the `DialogueLine` field. Defaults to `text`, which must then be a string. |
| `voice` | Per-line override of the speaker's settings (`speakerUuid`, `styleId`, `settings`, `revision`); `settings` merges field by field. |

A line that already has `audio` is returned as it is and never synthesized,
so recorded and synthesized lines mix in one script.

A speaker (`CoeiroinkVoice`): `speakerUuid` and `styleId` (required, both
from the engine's `GET /v1/speakers`), `baseUrl` (optional; defaults to
`COEIROINK_DEFAULT_URL`, `http://127.0.0.1:50032`), `settings`, `revision`.
`settings`: `speedScale` (1), `pitchScale` (0), `intonationScale` (1),
`volumeScale` (1), `prePhonemeLength` (0; seconds of silence added before the
voice), `postPhonemeLength` (0; after it), `outputSamplingRate` (44100),
`processingAlgorithm` (`'td-psola' | 'world' | 'resampling'`, left to the
engine when unset). `pauseLength` and the trim buffers
(`startTrimBuffer`, `endTrimBuffer`, `pauseStartTrimBuffer`,
`pauseEndTrimBuffer`) fail at the `config` stage: the plugin never lets the
engine trim silence, which would move the voice off its predicted times.
Lengthen pauses with a line's `gap` or `speedScale`. There is no
`interrogativeUpspeak`: COEIROINK has none.

Options: `speakers` (required), `cacheDir` (default `./.celesta/voices`),
`concurrency` (lines synthesized at once, default 2), `timeout` (ms per
engine request, default 60000), `signal` (an `AbortSignal`), `revision`
(part of every line's key), `refresh` (`true` or line ids: synthesize again
even when cached).

`line.narration`: `audio` and `metadata` (absolute paths of the WAV and its
JSON), `duration` (seconds measured from the WAV), `synthesis` (the
prosody, mora durations, predicted sample rate, and added silence; pass it
to `timingFromCoeiroink(synthesis)` for mora times or
`lipSyncFromCoeiroink(synthesis)` for the mouth), `spokenText`, `key`,
`cached`. There is no `query`.

**Cache.** A line's key is the engine (`coeiroink`), its spoken text,
`speakerUuid`, `styleId`, `settings`, the speaker's and script's
`revision`, and a cache format version. Display `text` (when `spokenText` is
set), expression, order, gaps, scenes, and `baseUrl` are not in it, so
changing them synthesizes nothing; changing one spoken line synthesizes only
that line, and identical lines share one synthesis. A hit reads files only:
**the engine need not be running** to reopen or export an unchanged script.
The engine's prediction can change with an engine update or new voice models,
and the cache cannot see that; bump `revision` (on the speaker for one voice,
in the options for all) or pass `refresh` after changing them. Keep
`cacheDir` out of version control.

Entries are `<key>.wav` and `<key>.json`; the WAV is written first, the
JSON (which records the WAV's size and hash) last, each through a temporary
file and a rename. A missing, mismatched, or undecodable entry is
synthesized again, and a failed or cancelled line leaves no entry.

**Errors.** A failure rejects with a `NarrationError` that names the line,
its speaker, and the `stage`: `config`, `prosody` (`/v1/estimate_prosody`),
`predict` (`/v1/predict_with_duration`), `process` (`/v1/process`, including
the check that the new WAV's length matches the prediction), or `write`
(the cache), e.g. `prepareNarration(): line "reply" (speaker "tsukuyomi")
failed at predict: ...`. An unknown speaker, a line without a `speaker` or
without spoken text, or a repeated `id` fails before any request. Lines that
succeeded stay cached, so fixing the cause and reloading redoes only the
failed ones. Nothing is written to stdout.

Limits: frames never call the engine, so all synthesis happens in
`prepare()`.
