export { lipSyncFromSharevox } from './lipsync.js';
export type { SharevoxLipSyncOptions } from './lipsync.js';
export { timingFromSharevox } from './timing.js';
export type { SharevoxAudioQuery, SharevoxTiming, SharevoxTimingOptions } from './timing.js';
export { SHAREVOX_DEFAULT_URL, prepareNarration } from './narration.js';
export type {
  PrepareSharevoxNarrationOptions,
  SharevoxNarrationLine,
  SharevoxQuerySettings,
  SharevoxVoice,
  SharevoxVoiceSettings,
} from './narration.js';
// The narration's results and errors are VOICEVOX's.
export { NarrationError } from '@celesta.studio/voicevox';
export type { NarratedLine, NarrationAsset, NarrationProsody, NarrationStage } from '@celesta.studio/voicevox';
