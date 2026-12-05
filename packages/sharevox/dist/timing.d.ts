import type { WavAudio } from '@celesta.studio/character';
import type { VoicevoxAudioQuery, VoicevoxTiming, VoicevoxTimingOptions } from '@celesta.studio/voicevox';
/**
 * A SHAREVOX AudioQuery: VOICEVOX's shape without `pauseLength` and
 * `pauseLengthScale`, which SHAREVOX does not have. When a query carries them
 * anyway, the timing ignores them, as SHAREVOX's synthesis does.
 */
export type SharevoxAudioQuery = VoicevoxAudioQuery;
/** The options of `timingFromSharevox`; the same as `timingFromVoicevox`'s. */
export type SharevoxTimingOptions = VoicevoxTimingOptions;
/**
 * A `SpeechTiming` shaped like `VoicevoxTiming`. `exact` is true when every
 * boundary is the engine's, and false when the start of a mora after a
 * silence was moved to where the WAV's voice begins (measured in 5 ms steps).
 */
export interface SharevoxTiming extends Omit<VoicevoxTiming, 'exact'> {
    readonly exact: boolean;
}
/**
 * Where each mora, phoneme, and pause of a SHAREVOX AudioQuery falls in the
 * WAV synthesized from it, in seconds from its first sample. Pass the query
 * and the WAV (its bytes, or `decodeWav`'s result) of the same synthesis,
 * with the same `interrogativeUpspeak`. Throws when the WAV's length is not
 * the query's.
 */
export declare function timingFromSharevox(query: SharevoxAudioQuery, wav: Uint8Array | WavAudio, options?: SharevoxTimingOptions): SharevoxTiming;
