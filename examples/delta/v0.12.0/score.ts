import { defineScore } from '@celesta-plugin/score';
import { BAR, BEAT, DURATION, FEATURE_COUNT, FPS, GRID, MORE_AT, MORE_LINES, OPEN, OUTRO_AT, chapterAt, frames } from './timeline';

// The soundtrack, as data (the score plugin): no audio file. It is written
// on the grid the picture is cut to. 0.12.0 can export it alone:
//   celesta export --react ./film-0.12.0.tsx delta-0.12.0.m4a

/** One bar each, looped: D minor 9, B flat major 7, F, C. */
const CHORDS = [
  { bass: 'D2', keys: ['F3', 'A3', 'C4', 'E4'], arp: ['D4', 'F4', 'A4', 'E5', 'A4', 'F4'] },
  { bass: 'A#1', keys: ['F3', 'A3', 'A#3', 'D4'], arp: ['D4', 'F4', 'A#4', 'D5', 'A#4', 'F4'] },
  { bass: 'F1', keys: ['F3', 'A3', 'C4', 'G4'], arp: ['C4', 'F4', 'A4', 'C5', 'A4', 'F4'] },
  { bass: 'C2', keys: ['E3', 'G3', 'C4', 'D4'], arp: ['C4', 'E4', 'G4', 'D5', 'G4', 'E4'] },
] as const;

/** The lead over the four bars: a pitch, the beat in the loop, the beats it lasts. */
const LEAD: readonly (readonly [string, number, number])[] = [
  ['A5', 0, 1.5], ['F5', 1.5, 0.5], ['E5', 2, 1], ['D5', 3, 1],
  ['D5', 4, 1], ['F5', 5, 0.5], ['A#5', 5.5, 1.5], ['A5', 7, 1],
  ['C6', 8, 1.5], ['A5', 9.5, 0.5], ['G5', 10, 1], ['F5', 11, 1],
  ['E5', 12, 1], ['G5', 13, 0.5], ['D6', 13.5, 1.5], ['C6', 15, 1],
];

const CHAPTER_BAR = chapterAt(0) / BAR;
const MORE_BAR = MORE_AT / BAR;
const OUTRO_BAR = OUTRO_AT / BAR;
const LAST_BAR = DURATION / BAR;
/** SOUND ONLY's first bar: the drums stop, so the mix is heard alone. */
export const BREAK_BAR = CHAPTER_BAR + 10;

export const score = defineScore({ fps: FPS, durationInFrames: DURATION }, (s) => {
  s.tempo(GRID);
  s.master({ gain: 0.72, fadeOut: 2.2, reverb: 0.8 });
  s.program('bass', 'bass', { gain: 0.64 });
  s.program('keys', 'keys', { gain: 0.32, reverb: 0.3 });
  s.program('pad', 'pad', { gain: 0.32, reverb: 0.55 });
  s.program('vibes', 'vibes', { gain: 0.36, pan: -0.25, reverb: 0.35 });
  s.program('pluck', 'pluck', { gain: 0.38, pan: 0.3, reverb: 0.3 });
  s.program('bell', 'glock', { gain: 0.28, pan: 0.15, reverb: 0.45 });

  // The open: a pad and a swell under the dolly in, the title's hit, and a roll into the first feature.
  s.chord('pad', ['D2', 'A2', 'D3', 'F3'], { frame: 0, frames: 2 * BAR, vel: 0.7 });
  s.fx('revswell', { frame: OPEN.title, dur: 1.9, vel: 0.7 });
  s.fx('thud', { frame: OPEN.title, vel: 0.85 });
  s.fx('chime', { frame: OPEN.title, vel: 0.5 });
  s.drum('crash', { frame: OPEN.title, vel: 0.5 });
  const scale = ['D4', 'F4', 'G4', 'A4', 'C5', 'D5', 'F5', 'G5', 'A5', 'C6', 'D6', 'F6'];
  // The release's ten features, a note each, as their names land.
  for (let i = 0; i < FEATURE_COUNT; i++) s.note('vibes', scale[i], { frame: OPEN.release + Math.round(i * BEAT / 2), frames: frames(10), vel: 0.5 + i * 0.03 });
  s.fx('ding', { frame: OPEN.release + 5 * BEAT, vel: 0.45 });
  s.fx('roll', { frame: OPEN.push, dur: 1.9, vel: 0.5 });
  s.fx('revswell', { frame: chapterAt(0), dur: 1.6, vel: 0.6 });

  // The groove, a bar at a time, each bar adding what the film has reached.
  for (let bar = OPEN.title / BAR; bar < LAST_BAR; bar++) {
    const beat = bar * 4;
    const at = { beat, step: 0.25 } as const;
    const n = bar - CHAPTER_BAR; // bars into the features; negative in the open
    const chord = CHORDS[((n % 4) + 4) % 4];
    const outro = bar >= OUTRO_BAR;
    const quiet = bar === BREAK_BAR || bar >= OUTRO_BAR + 2;
    const open = n < 0;

    if (quiet || open) s.drums({ kick: 'x...............' }, at);
    else s.drums({ kick: n >= 8 ? 'x...x...x..xx...' : 'x...x...x...x...' }, at);
    if (!quiet && !open) s.drums({ hat: n >= 2 ? 'x.o.x.o.x.o.x.oo' : '..x...x...x...x.' }, { ...at, vel: 0.5 });
    if (!quiet && n >= 2) s.drums({ clap: '....x.......x...' }, { ...at, vel: 0.6 });
    if (!quiet && n >= 12 && !outro) s.drums({ shaker: 'xxoxxxoxxxoxxxox' }, { ...at, vel: 0.3 });
    if (!quiet && n >= 16 && !outro) s.drums({ sidestick: '..x..x....x..x..' }, { ...at, vel: 0.4 });

    if (bar < OUTRO_BAR + 2) s.pattern('bass', quiet || open ? 'x.......' : 'x..x.xx.', { beat, pitch: chord.bass, vel: 0.75 });
    s.chord(!open && !quiet ? 'keys' : 'pad', chord.keys, { beat, beats: 4, vel: 0.6 });
    if (n >= 4 && !outro && !quiet) s.pattern('vibes', 'x.xx.x.xx.x.xx.x', { ...at, pitch: [...chord.arp], vel: 0.5 });
    if (bar === BREAK_BAR) s.pattern('pluck', 'x.x.x.x.x.x.x.x.', { ...at, pitch: [...chord.arp], vel: 0.55 });
    if (n >= 8 && bar !== BREAK_BAR && bar < OUTRO_BAR + 2) {
      const loop = ((n % 4) + 4) % 4;
      for (const [pitch, on, beats] of LEAD) {
        if (Math.floor(on / 4) === loop) s.note('bell', pitch, { beat: beat + (on % 4), beats, vel: 0.6 });
      }
    }
  }
  s.fx('roll', { beat: (BREAK_BAR + 1) * 4 - 2, dur: 1, vel: 0.45 });
  s.drum('crash', { beat: (BREAK_BAR + 1) * 4, vel: 0.5 });

  // Every feature: a whoosh that lands on its cut, and a pop as its slab arrives.
  for (let i = 0; i < FEATURE_COUNT; i++) {
    const from = chapterAt(i);
    if (i > 0) s.fx('whoosh', { frame: from, reverse: true, dur: 0.5, vel: 0.5, pan: i % 2 ? 0.3 : -0.3 });
    s.fx('pop', { frame: from + frames(10), vel: 0.5, pitch: i });
  }
  // SHADOWS: the light comes on at its second bar. KEYFRAMES: a click as the key is added.
  s.fx('ding', { frame: chapterAt(1) + BAR, vel: 0.5 });
  s.fx('click', { frame: chapterAt(3) + BAR, vel: 0.6 });
  s.fx('sparkle', { frame: chapterAt(9) + BAR + 2 * BEAT, dur: 0.8, vel: 0.4 });

  // MORE: a pop and a stab per line, climbing on the eighths.
  s.fx('whoosh', { frame: MORE_AT, reverse: true, dur: 0.5, vel: 0.5 });
  for (let i = 0; i < MORE_LINES; i++) {
    s.fx('pop', { beat: MORE_BAR * 4 + i / 2, vel: 0.6, pitch: i * 2 });
    s.note('pluck', scale[i + 3], { beat: MORE_BAR * 4 + i / 2, beats: 0.5, vel: 0.6 });
  }

  // The outro: the hit, then the bells ring out under the fade.
  s.fx('revswell', { frame: OUTRO_AT, dur: 1.2, vel: 0.6 });
  s.fx('thud', { frame: OUTRO_AT, vel: 0.85 });
  s.drum('crash', { frame: OUTRO_AT, vel: 0.55 });
  s.fx('chime', { frame: OUTRO_AT + 2 * BAR, vel: 0.5 });
  s.chord('bell', ['D5', 'A5', 'D6'], { frame: OUTRO_AT + 2 * BAR, frames: 2 * BAR, vel: 0.5 });
});
