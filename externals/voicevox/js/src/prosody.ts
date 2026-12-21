// A narration line's `prosody`: relative pitch and length adjustments to
// parts of its reading, applied to the accent phrases the engine made (or
// made from the line's `kana`) before `/synthesis`.
//
// The reading is every mora's `text` of every accent phrase, joined (pause
// moras left out). A part matches only on mora boundaries, may span accent
// phrases, and must occur once unless `nth` picks one (or 'all'). Pitches
// add and lengths multiply, so entries on the same mora commute; moras the
// engine made unvoiced (pitch 0) stay unvoiced.

import type { VoicevoxAccentPhrase, VoicevoxMora } from './query.js';

/** One adjustment of a part of a line's reading. */
export interface NarrationProsody {
  /**
   * A part of the line's reading in katakana: the moras' `text` joined, as
   * `query.kana` shows it without its marks. Hiragana, the notation's marks
   * and whitespace are ignored, so `"だ'め"` matches `ダメ`.
   */
  match: string;
  /** Which occurrence, counted from 1, or 'all'. Required when `match` occurs more than once. */
  nth?: number | 'all';
  /**
   * Added to the engine's pitch of each mora of the part; `[start, end]`
   * changes linearly from the first mora to the last.
   */
  pitch?: number | readonly [number, number];
  /** Multiplies the consonant and vowel length of each mora of the part. */
  length?: number;
}

/** The characters of the AquesTalk-like notation that are not moras. */
const NOTATION_MARKS = /['/、_？\s]/g;

/** Hiragana folded to katakana, and the notation's marks and whitespace removed. */
export function readingOf(text: string): string {
  return text
    .replace(NOTATION_MARKS, '')
    .replace(/[\u3041-\u3096]/g, (char) => String.fromCharCode(char.charCodeAt(0) + 0x60));
}

/**
 * Checks a line's `prosody` and returns its entries normalized: `match` as
 * `readingOf()` gives it, the fields in the order `match, nth, pitch,
 * length`, absent ones left out. `undefined` gives no entries.
 */
export function checkProsody(prosody: unknown, fail: (message: string) => Error): NarrationProsody[] {
  if (prosody === undefined) return [];
  if (!Array.isArray(prosody)) throw fail('prosody must be an array');
  return prosody.map((entry: unknown, index): NarrationProsody => {
    const at = `prosody[${index}]`;
    if (typeof entry !== 'object' || entry === null || Array.isArray(entry)) {
      throw fail(`${at} must be an object`);
    }
    const { match, nth, pitch, length } = entry as Record<string, unknown>;
    const reading = typeof match === 'string' ? readingOf(match) : '';
    if (reading === '') throw fail(`${at}.match must be a non-empty string of kana`);
    if (nth !== undefined && nth !== 'all' && !(Number.isInteger(nth) && (nth as number) > 0)) {
      throw fail(`${at}.nth must be a positive integer or 'all'`);
    }
    const isPitch =
      pitch === undefined ||
      (typeof pitch === 'number' && Number.isFinite(pitch)) ||
      (Array.isArray(pitch) && pitch.length === 2 && pitch.every((value) => typeof value === 'number' && Number.isFinite(value)));
    if (!isPitch) throw fail(`${at}.pitch must be a finite number or a pair of them`);
    if (length !== undefined && !(typeof length === 'number' && Number.isFinite(length) && length > 0)) {
      throw fail(`${at}.length must be a finite number above 0`);
    }
    if (pitch === undefined && length === undefined) throw fail(`${at} sets neither pitch nor length`);
    return {
      match: reading,
      ...(nth === undefined ? {} : { nth: nth as number | 'all' }),
      ...(pitch === undefined ? {} : { pitch: Array.isArray(pitch) ? [pitch[0], pitch[1]] as const : (pitch as number) }),
      ...(length === undefined ? {} : { length: length as number }),
    };
  });
}

/** Characters of the reading shown on each side of an occurrence in errors. */
const CONTEXT = 4;

/**
 * A copy of `phrases` with every entry of `prosody` (as `checkProsody()`
 * returns them) applied. Throws `fail(message)` when an entry's part is not
 * in the reading, is ambiguous without `nth`, has no `nth`-th occurrence,
 * or would push a pitch to 0 or below.
 */
export function applyProsody(
  phrases: readonly VoicevoxAccentPhrase[],
  prosody: readonly NarrationProsody[],
  fail: (message: string) => Error,
): VoicevoxAccentPhrase[] {
  const moras = phrases.flatMap((phrase) => phrase.moras);
  // Offsets in the reading where each mora starts and ends, to its index.
  const starts = new Map<number, number>();
  const ends = new Map<number, number>();
  // An empty `text` would share its offset with the next mora; the engine never sends one.
  let reading = '';
  moras.forEach((mora, index) => {
    starts.set(reading.length, index);
    reading += mora.text ?? '';
    ends.set(reading.length, index);
  });

  const pitchDelta = moras.map(() => 0);
  const lengthFactor = moras.map(() => 1);
  /** The entries that moved each mora's pitch, to name in errors. */
  const pitchedBy = moras.map(() => new Set<number>());
  prosody.forEach((entry, index) => {
    const { match } = entry;
    const at = `prosody[${index}]`;
    const occurrences: number[] = [];
    for (let offset = reading.indexOf(match); offset !== -1; offset = reading.indexOf(match, offset + 1)) {
      if (starts.has(offset) && ends.has(offset + match.length)) occurrences.push(offset);
    }
    if (occurrences.length === 0) {
      if (reading.includes(match)) {
        const split = moras.map((mora) => mora.text ?? '').join('|');
        throw fail(`${at}: '${match}' does not start and end on whole moras of the reading '${split}'`);
      }
      throw fail(`${at}: '${match}' is not in the reading '${reading}'`);
    }
    let chosen: number[];
    if (entry.nth === 'all') {
      chosen = occurrences;
    } else if (entry.nth !== undefined) {
      if (entry.nth > occurrences.length) {
        throw fail(`${at}: '${match}' matches ${occurrences.length} times, so \`nth\` ${entry.nth} has none`);
      }
      chosen = [occurrences[entry.nth - 1]];
    } else if (occurrences.length > 1) {
      const listed = occurrences.map((offset, i) => {
        const before = reading.slice(Math.max(0, offset - CONTEXT), offset);
        const after = reading.slice(offset + match.length, offset + match.length + CONTEXT);
        const lead = offset > CONTEXT ? '…' : '';
        const tail = offset + match.length + CONTEXT < reading.length ? '…' : '';
        return `(${i + 1}) ${lead}${before}[${match}]${after}${tail}`;
      });
      throw fail(`${at}: '${match}' matches ${occurrences.length} times: ${listed.join(' ')}; add \`nth\``);
    } else {
      chosen = occurrences;
    }

    // Each mora once per entry: the first occurrence covering it decides its place on a ramp.
    const covered = new Set<number>();
    for (const offset of chosen) {
      const first = starts.get(offset)!;
      const count = ends.get(offset + match.length)! - first + 1;
      for (let k = 0; k < count; k += 1) {
        const mora = first + k;
        if (covered.has(mora)) continue;
        covered.add(mora);
        if (entry.pitch !== undefined) {
          const [start, end] = typeof entry.pitch === 'number' ? [entry.pitch, entry.pitch] : entry.pitch;
          const delta = count === 1 ? start : start + ((end - start) * k) / (count - 1);
          pitchDelta[mora] += delta;
          if (delta !== 0) pitchedBy[mora].add(index);
        }
        if (entry.length !== undefined) lengthFactor[mora] *= entry.length;
      }
    }
  });

  let index = 0;
  return phrases.map((phrase) => ({
    ...phrase,
    moras: phrase.moras.map((mora): VoicevoxMora => {
      const i = index++;
      const adjusted: VoicevoxMora = { ...mora };
      if (pitchDelta[i] !== 0 && mora.pitch !== undefined && mora.pitch !== 0) {
        const pitch = mora.pitch + pitchDelta[i];
        if (!(pitch > 0)) {
          const entries = [...pitchedBy[i]].sort((a, b) => a - b).map((entry) => `prosody[${entry}]`);
          throw fail(`${entries.join(', ')}: the pitch of '${mora.text ?? ''}' would be ${pitch.toFixed(2)}; keep it above 0`);
        }
        adjusted.pitch = pitch;
      }
      if (lengthFactor[i] !== 1) {
        adjusted.vowel_length = mora.vowel_length * lengthFactor[i];
        if (mora.consonant_length !== undefined && mora.consonant_length !== null) {
          adjusted.consonant_length = mora.consonant_length * lengthFactor[i];
        }
      }
      return adjusted;
    }),
  }));
}
