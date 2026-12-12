// Where every mora and phoneme of a COEIROINK voice falls in its WAV.
//
// COEIROINK v2 predicts the voice and its mora durations in one request
// (`/v1/predict_with_duration`): each mora and phoneme comes with the samples
// of the predicted WAV it covers, so no arithmetic is needed to place it.
// `/v1/process` then changes the pitch, intonation and volume without moving
// anything, and adds `prePhonemeLength` / `postPhonemeLength` of silence
// before and after. It would also trim silence by loudness and lengthen
// pauses, which shifts the voice by amounts the durations do not tell;
// `prepareNarration()` asks it not to (see narration.ts), so the times here
// are the engine's own to the sample.

import type {
  SpeechAccentPhrase,
  SpeechMora,
  SpeechPause,
  SpeechPhoneme,
  SpeechSpan,
  SpeechTiming,
} from '@celesta.studio/character';

import type { CoeiroinkMoraDuration, CoeiroinkSynthesis } from './engine.js';

export interface CoeiroinkTimedMora extends SpeechMora {
  /** The mora in hiragana, as the engine gives it ('こ'). */
  readonly text: string;
}

export interface CoeiroinkTimedAccentPhrase extends SpeechAccentPhrase {
  readonly moras: readonly CoeiroinkTimedMora[];
}

/**
 * A `SpeechTiming` with the engine's own times (`exact: true`). Phonemes use
 * the engine's names, which are VOICEVOX's; the silence before and after the
 * voice is 'sil'.
 */
export interface CoeiroinkTiming extends SpeechTiming {
  readonly exact: true;
  /**
   * One per accent phrase of `prosodyDetail`, same order. A pause, which the
   * prosody gives as a phrase of its own, is the `pause` of the phrase before.
   */
  readonly accentPhrases: readonly CoeiroinkTimedAccentPhrase[];
  /** Every mora in order. The same objects as in `accentPhrases`. */
  readonly moras: readonly CoeiroinkTimedMora[];
}

const PAUSE = '_';
const SILENCE = 'pau';

function fail(message: string): never {
  throw new Error(`timingFromCoeiroink: ${message}`);
}

function lengthOf(value: number | undefined, what: string): number {
  const length = value ?? 0;
  if (!Number.isFinite(length) || length < 0) fail(`${what} must be a non-negative number, got ${value}`);
  return length;
}

/**
 * Where each mora, phoneme, and pause of a COEIROINK voice falls in its WAV,
 * in seconds from the first sample. Pass the prosody and mora durations the
 * voice was predicted with, the predicted WAV's sample rate, and the silence
 * `/v1/process` added (`prepareNarration()` keeps all of it as the entry's
 * `synthesis`). The WAV must come from a `/v1/process` that trimmed nothing;
 * one that trimmed silence or lengthened pauses has moved the voice.
 */
export function timingFromCoeiroink(synthesis: CoeiroinkSynthesis): CoeiroinkTiming {
  const { moraDurations, prosodyDetail, sampleRate } = synthesis;
  if (!Number.isFinite(sampleRate) || sampleRate <= 0) fail(`sampleRate must be a positive number, got ${sampleRate}`);
  if (!Array.isArray(moraDurations) || moraDurations.length === 0) fail('moraDurations is empty');
  if (!Array.isArray(prosodyDetail)) fail('prosodyDetail is not an array');
  const pre = lengthOf(synthesis.prePhonemeLength, 'prePhonemeLength');
  const post = lengthOf(synthesis.postPhonemeLength, 'postPhonemeLength');

  let expected = 0;
  for (const [index, mora] of moraDurations.entries()) {
    const { start, end } = mora.wavRange ?? {};
    if (start !== expected || !Number.isInteger(end) || end < start) {
      fail(`moraDurations[${index}] covers ${start}..${end}; the durations must cover the WAV from 0 without gaps`);
    }
    expected = end;
  }
  const seconds = (sample: number) => pre + sample / sampleRate;
  const span = (range: { start: number; end: number }): SpeechSpan => ({
    start: seconds(range.start),
    end: seconds(range.end),
  });
  const durationInSeconds = pre + expected / sampleRate + post;

  // The silence before the first mora and after the last: 'pau' entries at
  // either end of the durations, which the prosody does not have.
  let first = 0;
  let last = moraDurations.length;
  if (moraDurations[first].mora === SILENCE) first += 1;
  if (last > first && moraDurations[last - 1].mora === SILENCE) last -= 1;
  const leadEnd = first === 0 ? pre : seconds(moraDurations[0].wavRange.end);
  const trailStart = last === moraDurations.length ? seconds(expected) : seconds(moraDurations[last].wavRange.start);

  const phonemes: SpeechPhoneme[] = [];
  const accentPhrases: CoeiroinkTimedAccentPhrase[] = [];
  const moras: CoeiroinkTimedMora[] = [];
  const pauses: SpeechPause[] = [];
  phonemes.push({ phoneme: 'sil', start: 0, end: leadEnd });

  // Walks the prosody and the durations between the silences together: every
  // prosody mora is the next duration, a '_' pause is a 'pau'.
  let next = first;
  const take = (expect: string, where: string): CoeiroinkMoraDuration => {
    if (next >= last) fail(`${where} has no entry in moraDurations; they are not from this prosody`);
    const duration = moraDurations[next];
    if (duration.mora !== expect) {
      fail(`${where} is '${expect}' but moraDurations[${next}] is '${duration.mora}'; they are not from this prosody`);
    }
    next += 1;
    return duration;
  };
  let phrase: { moras: CoeiroinkTimedMora[]; pause: SpeechPause | null } | undefined;
  const close = () => {
    if (!phrase) return;
    const { moras: phraseMoras, pause } = phrase;
    const at = phraseMoras.length > 0 ? phraseMoras[0].start : (pause?.start ?? 0);
    accentPhrases.push({
      text: phraseMoras.map((mora) => mora.text).join(''),
      start: at,
      end: phraseMoras.length > 0 ? phraseMoras[phraseMoras.length - 1].end : at,
      moras: phraseMoras,
      pause,
    });
    phrase = undefined;
  };
  for (const [i, prosodyPhrase] of prosodyDetail.entries()) {
    if (!Array.isArray(prosodyPhrase)) fail(`prosodyDetail[${i}] is not an array`);
    if (prosodyPhrase.length === 1 && prosodyPhrase[0].phoneme === PAUSE) {
      const duration = take(SILENCE, `prosodyDetail[${i}][0]`);
      // A pause belongs to the phrase before it; one before any phrase gets
      // a phrase without moras.
      phrase ??= { moras: [], pause: null };
      const accentPhrase = accentPhrases.length;
      const pause: SpeechPause = { text: prosodyPhrase[0].hira ?? '', accentPhrase, ...span(duration.wavRange) };
      phrase.pause = pause;
      pauses.push(pause);
      phonemes.push({ phoneme: 'pau', start: pause.start, end: pause.end });
      close();
      continue;
    }
    close();
    phrase = { moras: [], pause: null };
    const accentPhrase = accentPhrases.length;
    for (const [j, prosodyMora] of prosodyPhrase.entries()) {
      if (prosodyMora.phoneme === PAUSE) fail(`prosodyDetail[${i}][${j}] is a pause inside an accent phrase`);
      const duration = take(prosodyMora.phoneme, `prosodyDetail[${i}][${j}]`);
      const parts = duration.phonemePitches;
      if (!Array.isArray(parts) || parts.length === 0) fail(`moraDurations[${next - 1}] has no phonemes`);
      const timed = parts.map((part): SpeechPhoneme => ({ phoneme: part.phoneme, ...span(part.wavRange) }));
      const vowel = timed[timed.length - 1];
      // A mora is a consonant and a vowel; anything before the vowel is its consonant.
      const consonant =
        timed.length === 1 ? null : { phoneme: timed[0].phoneme, start: timed[0].start, end: timed[timed.length - 2].end };
      const mora: CoeiroinkTimedMora = {
        text: duration.hira || prosodyMora.hira,
        consonant,
        vowel,
        accentPhrase,
        ...span(duration.wavRange),
      };
      phrase.moras.push(mora);
      moras.push(mora);
      phonemes.push(...timed);
    }
  }
  close();
  if (next !== last) {
    fail(`moraDurations[${next}] ('${moraDurations[next].mora}') is not in prosodyDetail; they are not from this prosody`);
  }
  phonemes.push({ phoneme: 'sil', start: trailStart, end: durationInSeconds });

  const speech: SpeechSpan =
    moras.length === 0
      ? { start: leadEnd, end: leadEnd }
      : { start: moras[0].start, end: moras[moras.length - 1].end };
  return { exact: true, durationInSeconds, speech, accentPhrases, moras, pauses, phonemes };
}
