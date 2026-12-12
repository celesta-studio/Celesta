export type {
  CoeiroinkMoraDuration,
  CoeiroinkPhonemeDuration,
  CoeiroinkProsodyDetail,
  CoeiroinkProsodyMora,
  CoeiroinkSynthesis,
  CoeiroinkWavRange,
} from './engine.js';
export { lipSyncFromCoeiroink } from './lipsync.js';
export { timingFromCoeiroink } from './timing.js';
export type { CoeiroinkTimedAccentPhrase, CoeiroinkTimedMora, CoeiroinkTiming } from './timing.js';
export { COEIROINK_DEFAULT_URL, NarrationError, prepareNarration } from './narration.js';
export type {
  CoeiroinkNarrationLine,
  CoeiroinkSettings,
  CoeiroinkVoice,
  CoeiroinkVoiceSettings,
  NarratedLine,
  NarrationAsset,
  NarrationStage,
  PrepareCoeiroinkNarrationOptions,
} from './narration.js';
