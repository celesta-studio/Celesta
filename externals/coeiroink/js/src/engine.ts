// The parts of COEIROINK v2's engine API that Celesta reads. COEIROINK v2
// does not serve VOICEVOX's `/audio_query`, `/synthesis` or `/version`; it
// has its own `/v1/*` API (checked with engine 2.14.0):
//
// - `POST /v1/estimate_prosody` `{ text }` → `{ plain, detail }`: the
//   accent phrases, each a list of moras, a pause being a phrase of one
//   `_` mora.
// - `POST /v1/predict_with_duration` `{ speakerUuid, styleId, text,
//   prosodyDetail, speedScale }` → `{ wavBase64, moraDurations }`: the
//   voice, and the samples of that WAV every mora and phoneme covers.
// - `POST /v1/process` `{ wavBase64, moraDurations, volumeScale, pitchScale,
//   intonationScale, prePhonemeLength, postPhonemeLength,
//   outputSamplingRate, ... }` → the final WAV.
//
// Fields not listed here are allowed and ignored.

/** One mora of `/v1/estimate_prosody`'s `detail`; `phoneme` is '_' for a pause. */
export interface CoeiroinkProsodyMora {
  /** 'k-o', 'N', 'cl', or '_' for a pause. */
  phoneme: string;
  /** The mora in hiragana ('こ'); the punctuation ('、') for a pause. */
  hira: string;
  accent?: number;
}

/** `/v1/estimate_prosody`'s `detail`: accent phrases of moras; a pause is a phrase of one '_' mora. */
export type CoeiroinkProsodyDetail = readonly (readonly CoeiroinkProsodyMora[])[];

/** Samples of the predicted WAV, `[start, end)`. */
export interface CoeiroinkWavRange {
  start: number;
  end: number;
}

export interface CoeiroinkPhonemeDuration {
  /** 'k', 'o', 'N', 'cl', 'pau'. */
  phoneme: string;
  wavRange: CoeiroinkWavRange;
}

/** One entry of `/v1/predict_with_duration`'s `moraDurations`. */
export interface CoeiroinkMoraDuration {
  /** The prosody mora's `phoneme` ('k-o'), or 'pau' for a silence. */
  mora: string;
  /** The mora in hiragana; empty for a silence. */
  hira: string;
  /** The mora's phonemes in order: a consonant, if any, then the vowel. */
  phonemePitches: readonly CoeiroinkPhonemeDuration[];
  wavRange: CoeiroinkWavRange;
}

/**
 * Everything the timing of a COEIROINK voice needs: the prosody it was
 * predicted from, the predicted mora durations, and the silence `/v1/process`
 * added around them. `prepareNarration()` saves it in each entry's JSON.
 */
export interface CoeiroinkSynthesis {
  /** The `detail` passed to `/v1/predict_with_duration` as `prosodyDetail`. */
  prosodyDetail: CoeiroinkProsodyDetail;
  /** `/v1/predict_with_duration`'s `moraDurations`. */
  moraDurations: readonly CoeiroinkMoraDuration[];
  /** The sample rate of the predicted WAV, which `wavRange` counts in (44100 for COEIROINK v2's voices). */
  sampleRate: number;
  /** Seconds of silence `/v1/process` put before the predicted WAV. Defaults to 0. */
  prePhonemeLength?: number;
  /** Seconds of silence `/v1/process` put after the predicted WAV. Defaults to 0. */
  postPhonemeLength?: number;
}
