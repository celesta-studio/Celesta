// Builds a lip-sync track for a SHAREVOX voice from its AudioQuery and WAV.
// The times are `timingFromSharevox`'s, so the mouth and any other use of the
// timing (lit moras, a face change at a pause) agree.

import { lipSyncFromSpeechTiming } from '@celesta.studio/character';
import type { LipSyncTrack, WavAudio } from '@celesta.studio/character';

import { timingFromSharevox } from './timing.js';
import type { SharevoxAudioQuery, SharevoxTiming, SharevoxTimingOptions } from './timing.js';

/** The options of `lipSyncFromSharevox`; the same as `timingFromSharevox`'s. */
export type SharevoxLipSyncOptions = SharevoxTimingOptions;

/**
 * Converts a SHAREVOX AudioQuery and the WAV synthesized from it, or the
 * `timingFromSharevox` result for them, into a `LipSyncTrack` for
 * `<Dialogue lipSync>`, `<CharacterView lipSync>` or `useLipSync`. Time 0 is
 * the start of the WAV, including `prePhonemeLength`.
 */
export function lipSyncFromSharevox(timing: SharevoxTiming): LipSyncTrack;
export function lipSyncFromSharevox(
  query: SharevoxAudioQuery,
  wav: Uint8Array | WavAudio,
  options?: SharevoxLipSyncOptions,
): LipSyncTrack;
export function lipSyncFromSharevox(
  input: SharevoxAudioQuery | SharevoxTiming,
  wav?: Uint8Array | WavAudio,
  options?: SharevoxLipSyncOptions,
): LipSyncTrack {
  if ('accent_phrases' in input) {
    if (wav === undefined) {
      throw new Error('lipSyncFromSharevox: pass the WAV synthesized from the query too');
    }
    return lipSyncFromSpeechTiming(timingFromSharevox(input, wav, options));
  }
  if (wav !== undefined || options !== undefined) {
    throw new Error('lipSyncFromSharevox: the WAV and options apply when the timing is computed; pass them to timingFromSharevox');
  }
  return lipSyncFromSpeechTiming(input);
}
