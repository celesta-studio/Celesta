// Builds a lip-sync track for a COEIROINK voice from its mora durations, so
// the mouth and any other use of the timing (lit moras, a face change at a
// pause) agree.

import { lipSyncFromSpeechTiming, type LipSyncTrack } from '@celesta.studio/character';

import type { CoeiroinkSynthesis } from './engine.js';
import { timingFromCoeiroink } from './timing.js';
import type { CoeiroinkTiming } from './timing.js';

/**
 * Converts a COEIROINK voice's synthesis record, or the `timingFromCoeiroink`
 * result for it, into a `LipSyncTrack` for `<Dialogue lipSync>`,
 * `<CharacterView lipSync>` or `useLipSync`. Time 0 is the start of the WAV,
 * including `prePhonemeLength`.
 */
export function lipSyncFromCoeiroink(input: CoeiroinkSynthesis | CoeiroinkTiming): LipSyncTrack {
  return lipSyncFromSpeechTiming('moraDurations' in input ? timingFromCoeiroink(input) : input);
}
