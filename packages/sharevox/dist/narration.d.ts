import type { NarratedLine, NarrationLine, PrepareNarrationOptions, VoicevoxQuerySettings, VoicevoxVoiceSettings } from '@celesta.studio/voicevox';
/** Where SHAREVOX Engine listens unless started with another `--port`. */
export declare const SHAREVOX_DEFAULT_URL = "http://127.0.0.1:50025";
/**
 * The top-level AudioQuery fields a voice may set over the engine's values:
 * VOICEVOX's without `pauseLength` and `pauseLengthScale`, which SHAREVOX
 * does not have.
 */
export type SharevoxQuerySettings = Omit<VoicevoxQuerySettings, 'pauseLength' | 'pauseLengthScale'>;
/**
 * What a line is synthesized with. Every field is part of the cache key.
 * VOICEVOX's without `katakanaEnglish`, which SHAREVOX's `/audio_query` does
 * not take.
 */
export interface SharevoxVoiceSettings extends Omit<VoicevoxVoiceSettings, 'query' | 'katakanaEnglish'> {
    /** The engine's style id (`/speakers` → `styles[].id`), e.g. 21 for らごぱすブラック. */
    styleId: number;
    /** Set over the query `audio_query` returns before `/synthesis`. */
    query?: SharevoxQuerySettings;
}
/** A speaker of `prepareNarration()`: where its engine is and how it sounds. */
export interface SharevoxVoice extends SharevoxVoiceSettings {
    /** The engine to synthesize with. Defaults to `http://127.0.0.1:50025`. Not part of the cache key. */
    baseUrl?: string;
}
/** One script line for `prepareNarration()`; every other field is passed through. */
export interface SharevoxNarrationLine extends NarrationLine {
    /** Overrides the speaker's settings for this line; `query` is merged field by field. */
    voice?: Partial<SharevoxVoiceSettings>;
}
export interface PrepareSharevoxNarrationOptions extends Omit<PrepareNarrationOptions, 'speakers'> {
    /** Voices by the lines' `speaker`. */
    speakers: Readonly<Record<string, SharevoxVoice>>;
}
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
export declare function prepareNarration<L extends SharevoxNarrationLine>(lines: readonly L[], options: PrepareSharevoxNarrationOptions): Promise<NarratedLine<L>[]>;
