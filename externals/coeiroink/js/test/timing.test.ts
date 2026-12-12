// Tests for `timingFromCoeiroink` and `lipSyncFromCoeiroink` against what
// COEIROINK v2's engine returned (test/fixtures/coeiroink-engine.json):
// pnpm --dir externals/coeiroink/js test

import assert from 'node:assert/strict';
import { test } from 'vitest';

import { lipSyncFromCoeiroink, timingFromCoeiroink } from '../src/index.js';
import type { CoeiroinkSynthesis } from '../src/index.js';
import { recordedCase, recording } from './fixtures/engine.js';
import type { RecordedCase } from './fixtures/engine.js';

function synthesisOf(recorded: RecordedCase): CoeiroinkSynthesis {
  return {
    prosodyDetail: recorded.prosodyDetail,
    moraDurations: recorded.moraDurations,
    sampleRate: recorded.predicted.sampleRate,
    prePhonemeLength: recorded.settings.prePhonemeLength ?? 0,
    postPhonemeLength: recorded.settings.postPhonemeLength ?? 0,
  };
}

test('the fixtures come from COEIROINK v2', () => {
  assert.match(recording.engine, /^2\./);
  assert.ok(recording.cases.length >= 8);
});

test('processing with nothing to change returns the predicted samples', () => {
  for (const recorded of recording.cases.filter((candidate) => Object.keys(candidate.settings).length === 0)) {
    assert.equal(recorded.unchanged, true, recorded.name);
  }
});

test.for(recording.cases.map((recorded) => [recorded.name, recorded] as const))(
  '%s: the timing is as long as the processed WAV',
  ([, recorded]) => {
    const timing = timingFromCoeiroink(synthesisOf(recorded));
    const { sampleRate, frames } = recorded.processed;
    // Resampling rounds up by a sample; 'world' pads the end to its frame.
    const tolerance = recorded.settings.processingAlgorithm === 'world' ? 0.001 : 1.5 / sampleRate;
    assert.ok(
      Math.abs(timing.durationInSeconds - frames / sampleRate) <= tolerance,
      `${timing.durationInSeconds} s vs ${frames / sampleRate} s`,
    );
    assert.equal(timing.exact, true);
  },
);

test.for(recording.cases.map((recorded) => [recorded.name, recorded] as const))(
  '%s: the phonemes cover the WAV in order',
  ([, recorded]) => {
    const timing = timingFromCoeiroink(synthesisOf(recorded));
    assert.equal(timing.phonemes[0].phoneme, 'sil');
    assert.equal(timing.phonemes[0].start, 0);
    assert.equal(timing.phonemes.at(-1)!.phoneme, 'sil');
    assert.equal(timing.phonemes.at(-1)!.end, timing.durationInSeconds);
    for (let i = 1; i < timing.phonemes.length; i += 1) {
      assert.ok(Math.abs(timing.phonemes[i].start - timing.phonemes[i - 1].end) < 1e-9, `gap before phoneme ${i}`);
    }
    const moras = recorded.prosodyDetail.flat().filter((mora) => mora.phoneme !== '_');
    assert.deepEqual(
      timing.moras.map((mora) => mora.text),
      moras.map((mora) => mora.hira),
    );
  },
);

test('a pause is the pause of the phrase before it', () => {
  const timing = timingFromCoeiroink(synthesisOf(recordedCase('pauses')));
  // わたしは、げんきです、ありがとう。, read わたしわ、げんきです、ありがとお
  assert.deepEqual(
    timing.accentPhrases.map((phrase) => [phrase.text, phrase.pause?.text ?? null]),
    [
      ['わたしわ', '、'],
      ['げんきです', '、'],
      ['ありがとお', null],
    ],
  );
  assert.equal(timing.pauses.length, 2);
  for (const [index, pause] of timing.pauses.entries()) {
    assert.equal(pause.accentPhrase, index);
    assert.equal(timing.accentPhrases[index].end, pause.start);
    assert.equal(timing.accentPhrases[index + 1].start, pause.end);
  }
});

test('the times are the engine\'s samples, after the added silence', () => {
  const recorded = recordedCase('silence');
  const timing = timingFromCoeiroink(synthesisOf(recorded));
  const rate = recorded.predicted.sampleRate;
  const first = recorded.moraDurations[1];
  assert.equal(timing.moras[0].start, 0.3 + first.wavRange.start / rate);
  assert.equal(timing.moras[0].consonant?.phoneme, first.phonemePitches[0].phoneme);
  assert.equal(timing.moras[0].vowel.end, 0.3 + first.wavRange.end / rate);
  assert.equal(timing.speech.start, timing.moras[0].start);
  assert.equal(timing.phonemes[0].end, timing.speech.start);
  assert.equal(timing.durationInSeconds, 0.3 + recorded.predicted.frames / rate + 0.2);
});

test('っ and ん are moras of one phoneme without a consonant', () => {
  const timing = timingFromCoeiroink(synthesisOf(recordedCase('sokuon')));
  const sokuon = timing.moras.find((mora) => mora.text === 'っ')!;
  assert.equal(sokuon.consonant, null);
  assert.equal(sokuon.vowel.phoneme, 'cl');
  const n = timing.moras.find((mora) => mora.text === 'ん')!;
  assert.equal(n.vowel.phoneme, 'N');
});

test('durations from another prosody are refused', () => {
  const pause = synthesisOf(recordedCase('pause'));
  const plain = synthesisOf(recordedCase('plain'));
  assert.throws(() => timingFromCoeiroink({ ...pause, prosodyDetail: plain.prosodyDetail }), /not from this prosody/);
  assert.throws(() => timingFromCoeiroink({ ...plain, prosodyDetail: pause.prosodyDetail }), /not from this prosody/);
});

test('durations that do not cover the WAV from 0 are refused', () => {
  const synthesis = synthesisOf(recordedCase('plain'));
  const moraDurations = structuredClone([...synthesis.moraDurations]);
  moraDurations[2].wavRange.start += 512;
  assert.throws(() => timingFromCoeiroink({ ...synthesis, moraDurations }), /without gaps/);
  assert.throws(() => timingFromCoeiroink({ ...synthesis, sampleRate: 0 }), /sampleRate/);
  assert.throws(() => timingFromCoeiroink({ ...synthesis, prePhonemeLength: -1 }), /prePhonemeLength/);
});

test('the lip sync is closed in silence and pauses and follows the vowels', () => {
  const recorded = recordedCase('pause');
  const synthesis = synthesisOf(recorded);
  const timing = timingFromCoeiroink(synthesis);
  const track = lipSyncFromCoeiroink(synthesis);
  assert.equal(track.durationInSeconds, timing.durationInSeconds);
  const at = (seconds: number) => track.mouthAtSeconds(seconds);
  for (const seconds of [0.1, 0.5, 1, 1.5, 2]) {
    assert.equal(lipSyncFromCoeiroink(timing).mouthAtSeconds(seconds), at(seconds));
  }
  assert.equal(at(timing.speech.start / 2), 'closed');
  const ko = timing.moras[0];
  assert.equal(at((ko.vowel.start + ko.vowel.end) / 2), 'o');
  const pause = timing.pauses[0];
  assert.equal(at((pause.start + pause.end) / 2), 'closed');
  assert.equal(at(timing.durationInSeconds - 0.01), 'closed');
});
