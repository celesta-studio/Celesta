`@celesta-plugin/sharevox` synthesizes a script with a local SHAREVOX Engine and caches the voices, and reads a SHAREVOX AudioQuery together with the WAV synthesized from it: where each mora, phoneme, and pause falls in the WAV, and a LipSyncTrack built from that timing. It is built on [@celesta-plugin/voicevox](/en/docs/voicevox/) and works the same way; this page covers what differs. Dialogue components and LipSyncTrack are in `@celesta.studio/character`.

> [!NOTE]
> **Add the plugin**
> `@celesta-plugin/sharevox` is a first-party plugin from Celesta's [plugin registry](/en/docs/plugin-registry/). Add it to the project with the `celesta` command, which declares it in `celesta.config.json`, locks it in `celesta.lock`, and downloads it:
>
> ```sh
> celesta plugin add sharevox
> ```
>
> The plugin's versions follow Celesta's; on a pre-release of Celesta, name that version, as in `celesta plugin add sharevox@0.12.0-alpha.1`. It is in the registry from Celesta 0.12.0. To try changes that are not released yet, build it from a checkout with `node scripts/plugins/build.mts externals/sharevox` and pass `--plugin-dir externals/dist` to `Celesta-export`, or put that folder in `CELESTA_PLUGIN_PATH`. It includes what it uses of `@celesta-plugin/voicevox`, so a project does not need to add both.

The browser playground does not support it.

## SHAREVOX and VOICEVOX

SHAREVOX Engine serves VOICEVOX's API and synthesizes a query the same way: every phoneme length of the query is rounded to the same 93.75 Hz frame grid. With SHAREVOX 0.2.1, the WAV was exactly as long as the query's timing for every voice, at speeds from 0.7 to 1.5, with and without interrogative upspeak, with longer leading and trailing silence, and at 24000 Hz output. Subtitles planned from those WAVs line up. These things differ:

| | SHAREVOX | What `@celesta-plugin/sharevox` does |
| --- | --- | --- |
| Port | The engine listens on `http://127.0.0.1:50025` while the SHAREVOX app is open (VOICEVOX: 50021). | A speaker without `baseUrl` uses `http://127.0.0.1:50025`. |
| `pauseLength`, `pauseLengthScale` | Not in SHAREVOX's AudioQuery; synthesis ignores them. | Refused before any request. Lengthen pauses with a line's `gap`, or slow the line with `speedScale`. |
| `katakanaEnglish` | `/audio_query` does not take it. | Refused before any request. Write the English reading in kana in `spokenText`. |
| Silence after a pause | Some voices (らごぱすブラック and らごぱすホワイト in 0.2.1) start the first mora after a pause or after the leading silence with 0.15 to 0.35 s of silence. A mouth built from the query alone opens that long before the voice. | The lip sync finds where the voice starts in the WAV and keeps the mouth closed until then. |

`@celesta-plugin/voicevox` with `baseUrl: 'http://127.0.0.1:50025'` also synthesizes SHAREVOX voices, and their subtitles line up, but with those voices the mouth opens early after pauses, and its pause settings change the mouth but not the voice. Use `@celesta-plugin/sharevox` for SHAREVOX.

## Synthesize a script

Call prepareNarration(lines, options) in prepare() to have the SHAREVOX Engine read each line. It takes the options of [VOICEVOX's prepareNarration](/en/docs/voicevox/#synthesize-a-script) and caches the same way: a cached line is read from disk without the engine. Start the SHAREVOX app before the first preview; Celesta does not install or start it. Styles are listed by the engine's `GET /speakers` (for example, 21 is らごぱすブラック, 14 is 小春音アミ ノーマルv3 in 0.2.1). A line's `kana` and `prosody` [fix the accent and shape the intonation](/en/docs/voicevox/#fix-the-accent-and-shape-the-intonation) as with VOICEVOX: SHAREVOX 0.2.1 reads the same AquesTalk-like notation.

```tsx
import { planDialogue } from '@celesta.studio/character';
import { prepareNarration } from '@celesta-plugin/sharevox';

export async function prepare() {
  const lines = await prepareNarration([
    { id: 'intro', speaker: 'black', text: 'はい、そうです。' },
    { id: 'reply', speaker: 'ami', text: 'でも、本当にそれでいいんですか？', expression: 'surprised' },
  ], {
    speakers: {
      black: { styleId: 21 },
      ami: { styleId: 14, query: { speedScale: 1.1 } },
    },
    cacheDir: './.celesta/voices',
  });
  plan = await planDialogue(lines, { fps: 30 });
}
```

Cache keys name the engine, so a SHAREVOX voice never reuses a VOICEVOX voice with the same style id and text in the same cacheDir. Failures throw the same NarrationError; an engine that is not running fails with “could not reach the SHAREVOX Engine at http://127.0.0.1:50025”. Follow the terms of each SHAREVOX voice, including how to credit it.

## Lip sync from a query and its WAV

For a WAV synthesized elsewhere, pass its AudioQuery and the WAV's bytes. Read the WAV in prepare().

```tsx
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { LipSyncTrack } from '@celesta.studio/character';
import { lipSyncFromSharevox, timingFromSharevox } from '@celesta-plugin/sharevox';
import helloQuery from './voices/hello.json';

let hello: LipSyncTrack;
export async function prepare() {
  const wav = await readFile(join(import.meta.dirname, 'voices/hello.wav'));
  const timing = timingFromSharevox(helloQuery, wav);
  hello = lipSyncFromSharevox(timing); // or lipSyncFromSharevox(helloQuery, wav)
}
```

**@celesta-plugin/sharevox**

| API | Use it for |
| --- | --- |
| `prepareNarration(lines, options)` | Synthesize and cache a script’s voices with SHAREVOX Engine, returning lines for planDialogue(). A speaker’s `baseUrl` defaults to `SHAREVOX_DEFAULT_URL`, `http://127.0.0.1:50025`. |
| `timingFromSharevox(query, wav, options?)` | Seconds from the start of the WAV for every mora, phoneme, pause, and accent phrase, shaped like the query, as timingFromVoicevox gives them. The first mora after a silence starts where the WAV's voice does. Throws when the WAV is not as long as the query. |
| `lipSyncFromSharevox(query, wav, options?)` | Convert an AudioQuery and its WAV (bytes or the result of decodeWav) into a LipSyncTrack, with time zero at the start of the WAV. |
| `lipSyncFromSharevox(timing)` | The same track from a timing already computed. Pass the WAV and options to timingFromSharevox instead. |

The timing options are VOICEVOX's: `frameRate` (93.75 Hz, which SHAREVOX uses too) and `interrogativeUpspeak`. The timing is a `SpeechTiming` from `@celesta.studio/character`: exact: true when every boundary is the engine's, and exact: false when a mora's start was moved to where the voice begins. A query's pauseLength and pauseLengthScale are ignored, as SHAREVOX ignores them.

Exports also include NarrationError, NarratedLine, NarrationAsset, NarrationProsody, NarrationStage, SharevoxNarrationLine, PrepareSharevoxNarrationOptions, SharevoxVoice, SharevoxVoiceSettings, SharevoxQuerySettings, SharevoxAudioQuery, SharevoxTiming, SharevoxTimingOptions, and SharevoxLipSyncOptions. LipSyncTrack is imported from @celesta.studio/character.
