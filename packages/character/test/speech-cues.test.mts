import { describe, expect, it } from 'vitest';

import { setMediaProbe } from '@celesta.studio/react/internal';
import { planDialogue, resolveSpeechCues } from '../src/index.js';
import type { SpeechTiming } from '../src/index.js';

const phrase = { start: 0.47, end: 0.66, text: '', moras: [], pause: null };
const timing: SpeechTiming = {
  exact: true,
  durationInSeconds: 1,
  speech: { start: 0, end: 0.66 },
  accentPhrases: [{ ...phrase, start: 0, end: 0.4 }, phrase],
  moras: [],
  pauses: [{ start: 0.4, end: 0.47, text: '、', accentPhrase: 0 }],
  phonemes: [],
};

describe('resolveSpeechCues', () => {
  it('separates subtitle presentation from physical cues and the dialogue clock', async () => {
    const plan = await planDialogue([
      { id: 'line', text: '声、届いた', durationInFrames: 30, speaker: 'a', leadIn: 0.2, gap: 0.1 },
      { id: 'next', text: 'はい', durationInFrames: 15 },
    ], { fps: 30 });
    const lines = [{
      lineId: 'line',
      timing,
      pages: [{ text: '声、', at: { frame: 0 } }, { text: '届いた', at: { accentPhrase: 1 } }],
      cues: { reveal: { accentPhrase: 1 }, pauseEnd: { pause: 0, edge: 'end' as const }, voiceEnd: { fraction: 1 } },
    }, { lineId: 'next', pages: [{ text: 'はい', at: { frame: 0 } }] }];
    const result = resolveSpeechCues(plan, lines, { subtitleLeadInFrames: 2, subtitleHoldInFrames: 5 });
    expect(result.cue('reveal')).toEqual({ frame: 20, timing: 'aligned', lineId: 'line' });
    expect(result.cue('pauseEnd').frame).toBe(20);
    expect(result.cue('voiceEnd')).toEqual({ frame: 36, timing: 'approximate', lineId: 'line' });
    expect(result.pages).toEqual([
      { lineId: 'line', from: 6, durationInFrames: 12, text: '声、', timing: 'manual', speaker: 'a' },
      { lineId: 'line', from: 18, durationInFrames: 21, text: '届いた', timing: 'aligned', speaker: 'a' },
      { lineId: 'next', from: 39, durationInFrames: 20, text: 'はい', timing: 'manual' },
    ]);
    const changed = resolveSpeechCues(plan, [{
      ...lines[0],
      pages: [{ text: '声、届いた', at: { frame: 0 } }],
    }]);
    expect(changed.cue('reveal')).toEqual(result.cue('reveal'));
    expect(plan.line('line').durationInFrames).toBe(30);
    expect(plan.line('line').subtitlePages).toBeUndefined();
  });

  it('uses the recording duration before rounding fraction anchors', async () => {
    setMediaProbe(async () => ({ durationSeconds: 1.02, audio: [] }));
    const plan = await planDialogue([{ id: 'line', text: 'ab', audio: 'https://example.test/short.wav' }], { fps: 30 });
    const line = {
      lineId: 'line',
      cues: { middle: { fraction: 0.5 }, fallback: { mora: 0, fallbackFraction: 0.5 } },
    };
    const cues = resolveSpeechCues(plan, [line]);
    expect(cues.cue('middle').frame).toBe(15);
    expect(cues.cue('fallback').frame).toBe(15);
    const { pages } = resolveSpeechCues(plan, [{
      ...line,
      pages: [{ text: 'a', at: { frame: 0 } }, { text: 'b', at: { fraction: 0.99 } }],
    }]);
    expect(pages[1]).toMatchObject({ from: 30, durationInFrames: 1 });
  });

  it('uses the measured WAV length rather than the phoneme total', async () => {
    setMediaProbe(async () => ({ durationSeconds: 1.02, audio: [] }));
    const plan = await planDialogue([{ id: 'line', text: 'ab', audio: 'https://example.test/voice.wav' }], { fps: 30 });
    const result = resolveSpeechCues(plan, [{
      lineId: 'line',
      timing: { ...timing, durationInSeconds: 1.08 },
      cues: { end: { fraction: 1 }, fallback: { mora: 0, fallbackFraction: 1 } },
    }]);
    expect(result.cue('end').frame).toBe(31);
    expect(result.cue('fallback').frame).toBe(31);
  });

  it('checks a page at the rounded voice boundary after applying subtitle lead', async () => {
    const plan = await planDialogue([{ id: 'line', text: 'ab', durationInFrames: 31 }], { fps: 30 });
    const vowel = { start: 0.99, end: 1.025, phoneme: 'a' };
    const at = { mora: 0, edge: 'end' as const };
    const line = {
      lineId: 'line',
      timing: {
        ...timing,
        durationInSeconds: 1.03,
        moras: [{ ...vowel, text: 'ア', accentPhrase: 0, consonant: null, vowel }],
      },
      pages: [{ text: 'a', at: { frame: 0 } }, { text: 'b', at }],
      cues: { moraEnd: at },
    };
    const result = resolveSpeechCues(plan, [line], { subtitleLeadInFrames: 2 });
    expect(result.pages[1]).toMatchObject({ from: 29, durationInFrames: 2, timing: 'aligned' });
    expect(result.cue('moraEnd')).toMatchObject({ frame: 31, timing: 'aligned' });
    expect(() => resolveSpeechCues(plan, [line], { subtitleHoldInFrames: 2 })).toThrow(/outside the 31-frame voice/);
  });

  it('marks estimated timings and explicit fallbacks as approximate', async () => {
    const plan = await planDialogue([{ id: 'line', text: 'ab', durationInFrames: 30, gap: 1 }], { fps: 30 });
    const result = resolveSpeechCues(plan, [{
      lineId: 'line',
      timing: { ...timing, exact: false },
      pages: [{ text: 'a', at: { frame: 0 } }, { text: 'b', at: { mora: 3, fallbackFraction: 0.5 } }],
      cues: { estimated: { accentPhrase: 1 }, missing: { mora: 3, fallbackFraction: 0.5 } },
    }]);
    expect(result.cue('estimated')).toMatchObject({ frame: 14, timing: 'approximate' });
    expect(result.cue('missing')).toMatchObject({ frame: 15, timing: 'approximate' });
    expect(result.pages[1]).toMatchObject({ from: 15, durationInFrames: 15, timing: 'approximate' });
  });

  it('reports missing anchors, bad names and duplicate or out-of-voice page starts', async () => {
    const plan = await planDialogue([
      { id: 'line', text: 'ab', durationInFrames: 30, gap: 1 },
      { id: 'next', text: 'cd', durationInFrames: 30 },
    ], { fps: 30 });
    expect(() => resolveSpeechCues(plan, [{ lineId: 'line', cues: { missed: { mora: 0 } } }])).toThrow(/cue "missed".*no speech timing/);
    const cues = { repeat: { frame: 0 } };
    expect(() => resolveSpeechCues(plan, [{ lineId: 'line', cues }, { lineId: 'next', cues }])).toThrow(/"repeat".*unique/);
    expect(() => resolveSpeechCues(plan, []).cue('absent')).toThrow(/unknown cue "absent"/);
    const pages = [{ text: 'a', at: { frame: 0 } }, { text: 'b', at: { frame: 1 } }];
    expect(() => resolveSpeechCues(plan, [{ lineId: 'line', pages }], { subtitleLeadInFrames: 2 })).toThrow(/same frame/);
    pages[1].at.frame = 31;
    expect(() => resolveSpeechCues(plan, [{ lineId: 'line', pages }], { subtitleHoldInFrames: 30 })).toThrow(/outside the 30-frame voice/);
  });
});
