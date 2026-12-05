import type { LipSyncTrack, WavAudio } from '@celesta.studio/character';
import type { SharevoxAudioQuery, SharevoxTiming, SharevoxTimingOptions } from './timing.js';
/** The options of `lipSyncFromSharevox`; the same as `timingFromSharevox`'s. */
export type SharevoxLipSyncOptions = SharevoxTimingOptions;
/**
 * Converts a SHAREVOX AudioQuery and the WAV synthesized from it, or the
 * `timingFromSharevox` result for them, into a `LipSyncTrack` for
 * `<Dialogue lipSync>`, `<CharacterView lipSync>` or `useLipSync`. Time 0 is
 * the start of the WAV, including `prePhonemeLength`.
 */
export declare function lipSyncFromSharevox(timing: SharevoxTiming): LipSyncTrack;
export declare function lipSyncFromSharevox(query: SharevoxAudioQuery, wav: Uint8Array | WavAudio, options?: SharevoxLipSyncOptions): LipSyncTrack;
