// Builds a lip-sync track for a SHAREVOX voice from its AudioQuery and WAV.
// The times are `timingFromSharevox`'s, so the mouth and any other use of the
// timing (lit moras, a face change at a pause) agree.
import { lipSyncFromSpeechTiming } from '@celesta.studio/character';
import { timingFromSharevox } from './timing.js';
export function lipSyncFromSharevox(input, wav, options) {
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
