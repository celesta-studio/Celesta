// Tests for the `prosody` entries of a narration line: their checks, their
// normalized form, and how they land on accent phrases.
// pnpm --dir externals/voicevox/js test

import assert from 'node:assert/strict';
import { test } from 'vitest';

import type { VoicevoxAccentPhrase, VoicevoxMora } from '../src/index.js';
import { applyProsody, checkProsody } from '../src/prosody.js';

const fail = (message: string) => new Error(message);

function mora(text: string, pitch: number): VoicevoxMora {
  return text === 'ン'
    ? { text, consonant: null, consonant_length: null, vowel: 'N', vowel_length: 0.1, pitch }
    : { text, consonant: 'k', consonant_length: 0.05, vowel: 'a', vowel_length: 0.1, pitch };
}

/** An accent phrase of the given moras, each [text, pitch], with a pause mora. */
function phrase(...moras: [text: string, pitch: number][]): VoicevoxAccentPhrase {
  return { moras: moras.map(([text, pitch]) => mora(text, pitch)), pause_mora: mora('、', 0) };
}

// コンニチワ|ズンダモンナ|ノダ
const konnichiwa = (): VoicevoxAccentPhrase[] => [
  phrase(['コ', 5.6], ['ン', 5.8], ['ニ', 5.9], ['チ', 5.9], ['ワ', 5.9]),
  phrase(['ズ', 5.8], ['ン', 6.2], ['ダ', 6.2], ['モ', 6], ['ン', 5.8], ['ナ', 5.6]),
  phrase(['ノ', 5.5], ['ダ', 5.6]),
];

// ダメ|ダメ|ゼッタイ|ダメナノダ, with ッ unvoiced
const dame = (): VoicevoxAccentPhrase[] => [
  phrase(['ダ', 6], ['メ', 5.8]),
  phrase(['ダ', 6], ['メ', 5.8]),
  phrase(['ゼ', 5.5], ['ッ', 0], ['タ', 5.9], ['イ', 6]),
  phrase(['ダ', 6], ['メ', 5.8], ['ナ', 5.7], ['ノ', 5.6], ['ダ', 5.5]),
];

const flat = (phrases: readonly VoicevoxAccentPhrase[]) => phrases.flatMap((p) => p.moras);
const pitches = (phrases: readonly VoicevoxAccentPhrase[]) => flat(phrases).map((m) => m.pitch!);
const close = (actual: number, expected: number) => assert.ok(Math.abs(actual - expected) < 1e-9, `${actual} ≠ ${expected}`);

test('checkProsody returns no entries for undefined and for []', () => {
  assert.deepEqual(checkProsody(undefined, fail), []);
  assert.deepEqual(checkProsody([], fail), []);
});

test('checkProsody folds hiragana, drops notation marks and orders the fields', () => {
  assert.deepEqual(checkProsody([{ length: 1.5, pitch: [0, 0.4], nth: 2, match: "だ'め " }], fail), [
    { match: 'ダメ', nth: 2, pitch: [0, 0.4], length: 1.5 },
  ]);
  assert.deepEqual(
    Object.keys(checkProsody([{ length: 1.5, match: 'ダ', pitch: 1 }], fail)[0]),
    ['match', 'pitch', 'length'],
  );
});

test('checkProsody refuses malformed entries', () => {
  const refuses = (prosody: unknown, pattern: RegExp) => assert.throws(() => checkProsody(prosody, fail), pattern);
  refuses({ match: 'ダ', pitch: 1 }, /prosody must be an array/);
  refuses([{ match: "'/", pitch: 1 }], /prosody\[0\]\.match must be a non-empty string of kana/);
  refuses([{ match: 3, pitch: 1 }], /prosody\[0\]\.match must be a non-empty string of kana/);
  for (const nth of [0, 1.5, 'first']) {
    refuses([{ match: 'ダ', nth, pitch: 1 }], /prosody\[0\]\.nth must be a positive integer or 'all'/);
  }
  for (const pitch of [Number.NaN, [0], [0, Number.POSITIVE_INFINITY], '1']) {
    refuses([{ match: 'ダ', pitch }], /prosody\[0\]\.pitch must be a finite number or a pair of them/);
  }
  for (const length of [0, -1, Number.NaN]) {
    refuses([{ match: 'ダ', length }], /prosody\[0\]\.length must be a finite number above 0/);
  }
  refuses([{ match: 'ダ', pitch: 1 }, { match: 'ダ' }], /prosody\[1\] sets neither pitch nor length/);
  refuses([null], /prosody\[0\] must be an object/);
});

test('a single match shifts the pitch and scales the lengths of exactly its moras', () => {
  const input = konnichiwa();
  const before = structuredClone(input);
  const output = applyProsody(input, [{ match: 'ズンダ', pitch: 0.3, length: 2 }], fail);
  assert.deepEqual(input, before, 'the input is not mutated');
  const [a, b] = [flat(before), flat(output)];
  for (let i = 0; i < a.length; i += 1) {
    if (i >= 5 && i <= 7) {
      close(b[i].pitch!, a[i].pitch! + 0.3);
      close(b[i].vowel_length, a[i].vowel_length * 2);
      if (a[i].consonant_length === null) assert.equal(b[i].consonant_length, null);
      else close(b[i].consonant_length!, a[i].consonant_length! * 2);
    } else {
      assert.deepEqual(b[i], a[i]);
    }
  }
  output.forEach((p, i) => assert.deepEqual(p.pause_mora, before[i].pause_mora));
});

test('a match may span accent phrases', () => {
  const output = applyProsody(konnichiwa(), [{ match: 'ワズ', pitch: 0.1 }], fail);
  const diff = pitches(output).map((p, i) => Math.round((p - pitches(konnichiwa())[i]) * 10) / 10);
  assert.deepEqual(diff, [0, 0, 0, 0, 0.1, 0.1, 0, 0, 0, 0, 0, 0, 0]);
});

test('a match must start and end on mora boundaries', () => {
  const akecha: VoicevoxAccentPhrase[] = [phrase(['ア', 5.8], ['ケ', 5.9], ['チャ', 6])];
  // The text is there, but not as whole moras: say so, with the moras shown.
  for (const match of ['ャ', 'チ']) {
    assert.throws(
      () => applyProsody(akecha, [{ match, pitch: 0.1 }], fail),
      (error: Error) => error.message === `prosody[0]: '${match}' does not start and end on whole moras of the reading 'ア|ケ|チャ'`,
    );
  }
});

test('an ambiguous match lists its occurrences', () => {
  assert.throws(
    () => applyProsody(dame(), [{ match: 'ダメ', pitch: 0.1 }], fail),
    (error: Error) =>
      error.message ===
      "prosody[0]: 'ダメ' matches 3 times: (1) [ダメ]ダメゼッ… (2) ダメ[ダメ]ゼッタイ… (3) …ゼッタイ[ダメ]ナノダ; add `nth`",
  );
});

test('nth picks one occurrence, and all picks every one', () => {
  const base = pitches(dame());
  const third = pitches(applyProsody(dame(), [{ match: 'ダメ', nth: 3, pitch: 0.1 }], fail));
  assert.deepEqual(third.map((p, i) => p !== base[i]), [false, false, false, false, false, false, false, false, true, true, false, false, false]);
  assert.throws(
    () => applyProsody(dame(), [{ match: 'ダメ', nth: 4, pitch: 0.1 }], fail),
    /prosody\[0\]: 'ダメ' matches 3 times, so `nth` 4 has none/,
  );
  const all = pitches(applyProsody(dame(), [{ match: 'ダメ', nth: 'all', pitch: 0.1 }], fail));
  assert.deepEqual(all.map((p, i) => p !== base[i]), [true, true, true, true, false, false, false, false, true, true, false, false, false]);
});

test('overlapping occurrences of one entry adjust each mora once', () => {
  const dadada = [phrase(['ダ', 6], ['ダ', 6], ['ダ', 6])];
  const output = applyProsody(dadada, [{ match: 'ダダ', nth: 'all', pitch: 0.1, length: 2 }], fail);
  for (const m of flat(output)) {
    close(m.pitch!, 6.1);
    close(m.vowel_length, 0.2);
  }
});

test('entries on the same mora add their pitches and multiply their lengths, in any order', () => {
  const entries = [
    { match: 'ゼッタイ', pitch: 0.2, length: 2 },
    { match: 'タイ', pitch: 0.1, length: 1.5 },
  ];
  const forward = applyProsody(dame(), entries, fail);
  const backward = applyProsody(dame(), [...entries].reverse(), fail);
  const ta = flat(forward)[6];
  close(ta.pitch!, 5.9 + 0.3);
  close(ta.vowel_length, 0.1 * 3);
  pitches(forward).forEach((p, i) => close(p, pitches(backward)[i]));
  flat(forward).forEach((m, i) => close(m.vowel_length, flat(backward)[i].vowel_length));
});

test('a ramp counts unvoiced moras but leaves them at 0', () => {
  const output = flat(applyProsody(dame(), [{ match: 'ゼッタイ', pitch: [0, 0.3] }], fail));
  close(output[4].pitch!, 5.5);
  assert.equal(output[5].pitch, 0);
  close(output[6].pitch!, 5.9 + 0.2);
  close(output[7].pitch!, 6 + 0.3);
  const single = flat(applyProsody(dame(), [{ match: 'ゼ', pitch: [0.2, 0.5] }], fail));
  close(single[4].pitch!, 5.7);
});

test('a pitch pushed to 0 or below is refused', () => {
  assert.throws(
    () => applyProsody(dame(), [{ match: 'ゼ', pitch: -10 }], fail),
    /prosody\[0\]: the pitch of 'ゼ' would be -4\.50; keep it above 0/,
  );
  // Every entry that moved the mora is named, not only the first.
  assert.throws(
    () => applyProsody(dame(), [{ match: 'ダメ', nth: 1, pitch: [0, 0.1] }, { match: 'メ', nth: 1, pitch: -6 }], fail),
    (error: Error) => error.message === "prosody[0], prosody[1]: the pitch of 'メ' would be -0.10; keep it above 0",
  );
  assert.throws(
    () => applyProsody(dame(), [{ match: 'ゼ', pitch: 0.1 }, { match: 'メ', nth: 1, pitch: -6 }], fail),
    (error: Error) => error.message === "prosody[1]: the pitch of 'メ' would be -0.20; keep it above 0",
  );
});

test('a match not in the reading is refused', () => {
  assert.throws(
    () => applyProsody(konnichiwa(), [{ match: 'ダメ', pitch: 0.1 }], fail),
    /prosody\[0\]: 'ダメ' is not in the reading 'コンニチワズンダモンナノダ'/,
  );
});
