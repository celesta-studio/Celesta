// Tests for timingFromSharevox and lipSyncFromSharevox against queries and
// WAV loudness recorded from SHAREVOX Engine 0.2.1:
// pnpm --dir externals/sharevox/js test

import assert from 'node:assert/strict';
import { test } from 'vitest';

import { lipSyncFromVoicevox, timingFromVoicevox } from '@celesta.studio/voicevox';

import { lipSyncFromSharevox, timingFromSharevox } from '../src/index.js';
import type { SharevoxTiming } from '../src/index.js';
import { audioOf, recordedVoice, recording, wavOf } from './fixtures/engine.js';

function assertContiguous(timing: SharevoxTiming): void {
  assert.equal(timing.phonemes[0].start, 0);
  assert.equal(timing.phonemes[timing.phonemes.length - 1].end, timing.durationInSeconds);
  timing.phonemes.forEach((phoneme, index) => {
    assert.ok(phoneme.end >= phoneme.start, `${phoneme.phoneme} at ${index} ends before it starts`);
    if (index > 0) assert.equal(phoneme.start, timing.phonemes[index - 1].end, `gap before ${phoneme.phoneme} at ${index}`);
  });
}

test.for(recording.lengths.map((line) => [line.name, line] as const))(
  'the WAV SHAREVOX synthesized is as long as VOICEVOX timing says, to the sample: %s',
  ([, line]) => {
    const { pauseLength: _pauseLength, pauseLengthScale: _pauseLengthScale, ...used } = line.query;
    const options = { interrogativeUpspeak: line.upspeak ?? true };
    assert.equal(Math.round(timingFromVoicevox(used, options).durationInSeconds * line.sampleRate), line.frames);
    const timing = timingFromSharevox(line.query, audioOf(line), options);
    assert.equal(Math.round(timing.durationInSeconds * line.sampleRate), line.frames);
    // A silent WAV gives no voice to move a start to.
    assert.equal(timing.exact, true);
  },
);

test('pauseLength and pauseLengthScale are ignored, as SHAREVOX ignores them', () => {
  for (const name of ['pauseLength', 'pauseLengthScale'] as const) {
    const line = recording.lengths.find((candidate) => candidate.name === name)!;
    assert.ok(line.query[name] !== undefined);
    const plain = { ...line.query };
    delete plain[name];
    assert.deepEqual(timingFromSharevox(line.query, audioOf(line)), timingFromSharevox(plain, audioOf(line)));
    assert.notEqual(timingFromVoicevox(line.query).durationInSeconds, timingFromSharevox(line.query, audioOf(line)).durationInSeconds);
  }
});

test('a voice that starts on time keeps the engine times', () => {
  const ami = recordedVoice('ami');
  const timing = timingFromSharevox(ami.query, wavOf(ami));
  assert.equal(timing.exact, true);
  assert.deepEqual({ ...timing, exact: true }, timingFromVoicevox(ami.query));
});

test('the first mora after a silence starts where the voice does', () => {
  const black = recordedVoice('black');
  const engine = timingFromVoicevox(black.query);
  const timing = timingFromSharevox(black.query, wavOf(black));
  assert.equal(timing.exact, false);
  assert.equal(timing.durationInSeconds, engine.durationInSeconds);
  assertContiguous(timing);

  // The moras after the three pauses: ソ, デ, ホ.
  const moved = timing.moras
    .map((mora, index) => ({ text: mora.text, shift: mora.start - engine.moras[index].start }))
    .filter(({ shift }) => shift > 0);
  assert.deepEqual(moved.map(({ text }) => text), ['ソ', 'デ', 'ホ']);
  for (const { text, shift } of moved) assert.ok(shift >= 0.1 && shift <= 0.35, `${text} moved ${shift} s`);
  // Each pause ends where the next mora starts; the moras end as the engine's.
  timing.pauses.forEach((pause, index) => {
    const next = timing.moras.find((mora) => mora.start >= pause.end)!;
    assert.equal(pause.end, next.start);
    assert.equal(pause.start, engine.pauses[index].start);
  });
  timing.moras.forEach((mora, index) => assert.equal(mora.end, engine.moras[index].end));
  // `moras` and `accentPhrases` hold the same objects, and phrases start at their first mora.
  assert.deepEqual(timing.moras, timing.accentPhrases.flatMap((phrase) => phrase.moras));
  timing.moras.forEach((mora, index) => assert.equal(mora, timing.accentPhrases.flatMap((phrase) => phrase.moras)[index]));
  for (const phrase of timing.accentPhrases) assert.equal(phrase.start, phrase.moras[0].start);
  assert.equal(timing.speech.start, timing.moras[0].start);

  // The mouth stays closed through the silence the query gives to ソ.
  const so = engine.moras.find((mora) => mora.text === 'ソ')!;
  const silent = (so.start + timing.moras.find((mora) => mora.text === 'ソ')!.start) / 2;
  assert.equal(lipSyncFromSharevox(black.query, wavOf(black)).mouthAtSeconds(silent), 'closed');
  assert.equal(lipSyncFromVoicevox(black.query).mouthAtSeconds(silent), 'o');
});

test('with a coarse frame rate, the voice is still found where the engine put it', () => {
  const black = recordedVoice('black');
  const query = timingFromVoicevox(black.query);
  const engine = timingFromSharevox(black.query, wavOf(black));
  // The moras after the three pauses: ソ, デ, ホ.
  const moved = engine.moras.flatMap((mora, index) => (mora.start > query.moras[index].start ? [index] : []));
  assert.deepEqual(moved.map((index) => engine.moras[index].text), ['ソ', 'デ', 'ホ']);
  for (const frameRate of [22, 30]) {
    const timing = timingFromSharevox(black.query, wavOf(black), { frameRate });
    assertContiguous(timing);
    const lipSync = lipSyncFromSharevox(timing);
    for (const index of moved) {
      const voice = engine.moras[index].start;
      const mora = timing.moras[index];
      const label = `${mora.text} at ${mora.start} s, voice at ${voice} s (${frameRate} Hz)`;
      // The start is the voice's, on the frame grid, unless the rounded mora
      // ends before that; then the mora is left empty at its end.
      assert.ok(Math.abs(mora.start - Math.min(Math.round(voice * frameRate) / frameRate, mora.end)) < 1e-9, label);
      assert.ok(Math.abs(mora.start * frameRate - Math.round(mora.start * frameRate)) < 1e-9, label);
      // Closed through the pause, up to a frame before the voice.
      const pause = timing.phonemes[timing.phonemes.indexOf(mora.consonant ?? mora.vowel) - 1];
      for (let seconds = pause.start; seconds < voice - 1 / frameRate; seconds += 0.01) {
        assert.equal(lipSync.mouthAtSeconds(seconds), 'closed', `${label}, open at ${seconds} s`);
      }
    }
  }
});

test('a voice on time is not opened early by a coarse frame rate', () => {
  const ami = recordedVoice('ami');
  const rounded = timingFromVoicevox(ami.query, { frameRate: 30 });
  const ho = rounded.moras.findIndex((mora) => mora.text === 'ホ');
  // 30 Hz rounding starts ホ about 90 ms before the engine does.
  assert.ok(timingFromVoicevox(ami.query).moras[ho].start - rounded.moras[ho].start > 0.05);
  const timing = timingFromSharevox(ami.query, wavOf(ami), { frameRate: 30 });
  assert.equal(timing.exact, false);
  assert.ok(timing.moras[ho].start > 2.4, `ホ at ${timing.moras[ho].start} s`);
  assert.equal(lipSyncFromSharevox(timing).mouthAtSeconds(2.35), 'closed');
  assert.notEqual(lipSyncFromVoicevox(ami.query, { frameRate: 30 }).mouthAtSeconds(2.35), 'closed');
});

test('lipSyncFromSharevox takes a timing, and refuses missing or misplaced arguments', () => {
  const black = recordedVoice('black');
  const timing = timingFromSharevox(black.query, audioOf(black));
  const track = lipSyncFromSharevox(timing);
  const direct = lipSyncFromSharevox(black.query, audioOf(black));
  for (let seconds = 0; seconds < timing.durationInSeconds; seconds += 0.05) {
    assert.equal(track.mouthAtSeconds(seconds), direct.mouthAtSeconds(seconds));
  }
  // @ts-expect-error the WAV is required with a query
  assert.throws(() => lipSyncFromSharevox(black.query), /pass the WAV/);
  // @ts-expect-error a timing takes no WAV
  assert.throws(() => lipSyncFromSharevox(timing, audioOf(black)), /pass them to timingFromSharevox/);
});

test('a WAV of another length is refused', () => {
  const black = recordedVoice('black');
  const ami = recordedVoice('ami');
  assert.throws(() => timingFromSharevox(black.query, wavOf(ami)), /the WAV lasts 4\.373 s, but the query gives 3\.691 s/);
  // Unrounded lip-sync times still check the WAV against the engine's grid.
  assert.throws(
    () => timingFromSharevox(black.query, wavOf(ami), { frameRate: null }),
    /the WAV lasts 4\.373 s, but the query gives 3\.691 s/,
  );
});

test('a lip-sync frame rate does not change which WAV is accepted', () => {
  const black = recordedVoice('black');
  for (const frameRate of [100, 30, null]) {
    const timing = timingFromSharevox(black.query, wavOf(black), { frameRate });
    const expected = timingFromVoicevox(black.query, { frameRate });
    // Rounded to the given rate, which can end well away from the WAV's length.
    assert.equal(timing.durationInSeconds, expected.durationInSeconds, `frameRate ${frameRate}`);
  }
  assert.ok(
    Math.abs(timingFromVoicevox(black.query, { frameRate: 100 }).durationInSeconds - black.frames / black.sampleRate) > 0.02,
  );
});
