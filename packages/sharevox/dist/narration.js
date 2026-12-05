// Synthesizes a script's voices with a local SHAREVOX Engine during an
// entry's `prepare()`, caching every line on disk: `@celesta.studio/voicevox`'s
// `prepareNarration()` (the same cache layout, requests, and errors) with
// SHAREVOX's default port, the settings SHAREVOX lacks refused, and the lip
// sync from `lipSyncFromSharevox`. Cache keys name the engine, so a SHAREVOX
// voice never reuses a VOICEVOX entry with the same style id and text.
import { prepareNarrationWith } from '@celesta.studio/voicevox';
import { lipSyncFromSharevox } from './lipsync.js';
/** Where SHAREVOX Engine listens unless started with another `--port`. */
export const SHAREVOX_DEFAULT_URL = 'http://127.0.0.1:50025';
const SHAREVOX_ENGINE = {
    id: 'sharevox',
    name: 'SHAREVOX Engine',
    defaultBaseUrl: SHAREVOX_DEFAULT_URL,
    check(settings, fail) {
        // SHAREVOX would ignore these, and the lip sync would not.
        for (const name of ['pauseLength', 'pauseLengthScale']) {
            if (settings.query?.[name] !== undefined) {
                throw fail(`SHAREVOX Engine has no \`${name}\`; remove it, or lengthen pauses with \`speedScale\` or a gap`);
            }
        }
        if (settings.katakanaEnglish !== undefined) {
            throw fail('SHAREVOX Engine has no `katakanaEnglish`; remove it, or write the English in kana in `spokenText`');
        }
    },
    lipSync: (query, wav, options) => lipSyncFromSharevox(query, wav, options),
};
/**
 * Synthesizes every line that has no `audio` with its speaker's SHAREVOX
 * voice and returns the lines with `audio`, `lipSync`, and `narration` set,
 * in the same order, for `planDialogue()`. Call it from `prepare()`; frame
 * rendering never touches the engine.
 *
 * ```ts
 * const lines = await prepareNarration([
 *   { id: 'intro', speaker: 'black', text: 'こんにちは。' },
 *   { id: 'reply', speaker: 'ami', text: 'よろしくね。', expression: 'happy' },
 * ], {
 *   speakers: {
 *     black: { styleId: 21 },
 *     ami: { styleId: 14, query: { speedScale: 1.1 } },
 *   },
 * });
 * plan = await planDialogue(lines, { fps: 30 });
 * ```
 *
 * Works as `@celesta.studio/voicevox`'s `prepareNarration()`: the same
 * options, cache, and `NarrationError`s. A speaker's `baseUrl` defaults to
 * `http://127.0.0.1:50025`. `pauseLength`, `pauseLengthScale`, and
 * `katakanaEnglish`, which SHAREVOX does not have, fail at the `config` stage.
 */
export function prepareNarration(lines, options) {
    return prepareNarrationWith(SHAREVOX_ENGINE, lines, options);
}
