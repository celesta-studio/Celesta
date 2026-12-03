import { defineScore } from '@celesta-plugin/score';
import { BAR, CHAPTER_LENGTH, DURATION, FEATURE_COUNT, FINAL_AT, FPS, GRID, MORE_AT, MORE_LINES, OPEN, OUTRO_AT, SCENE_COUNT, chapterAt, step } from './timeline';
import { INIT_TICKS } from './typing';

// The whole soundtrack, as data (the score plugin, new in 0.11.0): no audio
// file and no script. It is written on the grid the picture is cut to, so
// a card lands on a tick, a cut on a whoosh, and SCORE draws these very
// events. prepare() renders it to .celesta/score/<hash>.wav.

/** One bar each, looped: A minor, F, C, G. */
const CHORDS = [
  { bass: 'A1', keys: ['A3', 'C4', 'E4', 'G4'], arp: ['A4', 'C5', 'E5', 'G5', 'E5', 'C5'] },
  { bass: 'F1', keys: ['F3', 'A3', 'C4', 'E4'], arp: ['F4', 'A4', 'C5', 'E5', 'C5', 'A4'] },
  { bass: 'C2', keys: ['G3', 'C4', 'E4', 'G4'], arp: ['G4', 'C5', 'E5', 'G5', 'E5', 'C5'] },
  { bass: 'G1', keys: ['G3', 'B3', 'D4', 'F4'], arp: ['G4', 'B4', 'D5', 'G5', 'D5', 'B4'] },
] as const;

/** The lead over the four bars: a pitch, the beat in the loop, the beats it lasts. */
const LEAD: readonly (readonly [string, number, number])[] = [
  ['E5', 0, 1], ['G5', 1, 0.5], ['A5', 1.5, 1.5], ['E5', 3, 1],
  ['C6', 4, 1.5], ['A5', 5.5, 1], ['G5', 6.5, 1.5],
  ['E5', 8, 1], ['G5', 9, 0.5], ['C6', 9.5, 1.5], ['B5', 11, 1],
  ['D6', 12, 1.5], ['B5', 13.5, 1], ['G5', 14.5, 1.5],
];

const FIRST_BAR = OPEN.final / BAR; // the groove starts as the cards turn final
const CHAPTER_BAR = chapterAt(0) / BAR;
const MORE_BAR = MORE_AT / BAR;
const OUTRO_BAR = OUTRO_AT / BAR;
const LAST_BAR = DURATION / BAR;
/** REVIEW's first bar: the break. */
const BREAK_BAR = CHAPTER_BAR + 14;

export const score = defineScore({ fps: FPS, durationInFrames: DURATION }, (s) => {
  s.tempo(GRID);
  s.master({ gain: 0.72, fadeOut: 2.2, reverb: 0.8 });
  s.program('bass', 'bass', { gain: 0.62 });
  s.program('keys', 'ep', { gain: 0.34, reverb: 0.3 });
  s.program('pad', 'pad', { gain: 0.3, reverb: 0.5 });
  s.program('mallet', 'marimba', { gain: 0.42, pan: -0.25, bright: 0.7, reverb: 0.25 });
  s.program('pluck', 'pluck', { gain: 0.36, pan: 0.3, reverb: 0.3 });
  s.program('bell', 'glock', { gain: 0.3, pan: 0.15, reverb: 0.45 });

  // The open: a tick per card, the title's hit, a rising run as the cards
  // turn final, and a roll into the first scene.
  const cards = Array.from({ length: SCENE_COUNT }, (_, i) => i);
  s.ticks(cards.map((i) => OPEN.cards + step(i)), { vel: 0.6, vary: 1.5 });
  s.chord('pad', ['A2', 'E3', 'A3', 'C4'], { frame: 0, frames: 2 * BAR });
  s.fx('thud', { frame: OPEN.title, vel: 0.8 });
  s.fx('chime', { frame: OPEN.title, vel: 0.5 });
  s.chord('keys', ['A3', 'C4', 'E4', 'G4'], { frame: OPEN.title, frames: BAR });
  const scale = ['A4', 'C5', 'D5', 'E5', 'G5', 'A5', 'C6', 'D6', 'E6', 'G6', 'A6', 'C7', 'E7'];
  cards.forEach((i) => s.note('mallet', scale[i], { frame: OPEN.final + step(i), frames: 8, vel: 0.55 + i * 0.02 }));
  s.fx('ding', { frame: OPEN.final + step(SCENE_COUNT), vel: 0.5 });
  s.fx('roll', { frame: OPEN.push, dur: 1.9, vel: 0.5 });
  s.fx('revswell', { frame: chapterAt(0), dur: 1.6, vel: 0.6 });

  // The groove, a bar at a time, each bar adding what its chapter has reached.
  for (let bar = FIRST_BAR; bar < LAST_BAR; bar++) {
    const beat = bar * 4;
    const at = { beat, step: 0.25 } as const;
    const n = bar - CHAPTER_BAR; // bars into the features; negative in the open
    const chord = CHORDS[((n % 4) + 4) % 4];
    const outro = bar >= OUTRO_BAR;
    const quiet = bar === BREAK_BAR || bar >= OUTRO_BAR + 2;

    if (quiet) s.drums({ kick: 'x...............' }, at);
    else s.drums({ kick: 'x...x...x...x...' }, at);
    if (!quiet && n >= 2) s.drums({ hat: n >= 4 ? 'x.o.x.o.x.o.x.oo' : '..x...x...x...x.' }, { ...at, vel: 0.5 });
    if (!quiet && n >= 4) s.drums({ clap: '....x.......x...' }, { ...at, vel: 0.6 });
    if (!quiet && n >= 12 && !outro) s.drums({ shaker: 'xxoxxxoxxxoxxxox' }, { ...at, vel: 0.32 });

    if (bar < OUTRO_BAR + 2) s.pattern('bass', quiet ? 'x.......' : 'x.xx.x.x', { beat, pitch: chord.bass, vel: 0.75 });
    s.chord(n >= 0 && !quiet ? 'keys' : 'pad', chord.keys, { beat, beats: 4, vel: 0.6 });
    if (quiet) s.chord('pad', chord.keys, { beat, beats: 4, vel: 0.7 });
    if (n >= 4 && !outro && bar !== BREAK_BAR) s.pattern('mallet', 'x.xx.x.xx.x.xx.x', { ...at, pitch: [...chord.arp], vel: 0.55 });
    if (bar === BREAK_BAR) s.pattern('pluck', 'x.x.x.x.x.x.x.x.', { ...at, pitch: [...chord.arp], vel: 0.5 });
    if (n >= 12 && bar !== BREAK_BAR && bar < OUTRO_BAR + 2) {
      const loop = ((n % 4) + 4) % 4;
      for (const [pitch, on, beats] of LEAD) {
        if (Math.floor(on / 4) === loop) s.note('bell', pitch, { beat: beat + (on % 4), beats, vel: 0.62 });
      }
    }
  }
  s.drum('crash', { frame: OPEN.final, vel: 0.45 });
  s.fx('roll', { beat: (BREAK_BAR + 1) * 4 + 2, dur: 1, vel: 0.45 });
  s.drum('crash', { beat: (BREAK_BAR + 2) * 4, vel: 0.5 });

  // Every scene: a whoosh that lands on its cut, and a pop as its stage turns final.
  for (let i = 0; i < FEATURE_COUNT; i++) {
    const from = chapterAt(i);
    if (i > 0) s.fx('whoosh', { frame: from, reverse: true, dur: 0.5, vel: 0.5, pan: i % 2 ? 0.3 : -0.3 });
    s.fx('pop', { frame: from + FINAL_AT, vel: 0.55, pitch: i });
  }
  // INIT: a tick per typed character.
  s.ticks(INIT_TICKS.map((frame) => chapterAt(0) + frame), { vel: 0.35, vary: 0.8, pan: 0.35 });
  // SCORE's own bars end on a sparkle.
  s.fx('sparkle', { frame: chapterAt(6) + CHAPTER_LENGTH - 30, dur: 0.8, vel: 0.4 });

  // MORE: a pop and a stab per line, climbing on the eighths.
  s.fx('whoosh', { frame: MORE_AT, reverse: true, dur: 0.5, vel: 0.5 });
  for (let i = 0; i < MORE_LINES; i++) {
    s.fx('pop', { beat: MORE_BAR * 4 + i / 2, vel: 0.6, pitch: i * 2 });
    s.note('pluck', scale[i + 2], { beat: MORE_BAR * 4 + i / 2, beats: 0.5, vel: 0.6 });
  }

  // The outro: the hit, then the bells ring out under the fade.
  s.fx('revswell', { frame: OUTRO_AT, dur: 1.2, vel: 0.6 });
  s.fx('thud', { frame: OUTRO_AT, vel: 0.8 });
  s.drum('crash', { frame: OUTRO_AT, vel: 0.55 });
  s.fx('chime', { frame: OUTRO_AT + 2 * BAR, vel: 0.5 });
  s.chord('bell', ['A5', 'E6', 'A6'], { frame: OUTRO_AT + 2 * BAR, frames: 2 * BAR, vel: 0.5 });
});
