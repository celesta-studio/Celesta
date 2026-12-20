import { defineScenes } from '@celesta.studio/react';
import { FPS as SERIES_FPS } from '../components/theme';

// Where things land, in composition frames. 0.12.0 is cut to the series'
// 120 BPM track, but at 60 fps rather than the series' 30
// (components/theme.ts): one beat = 30 frames, one bar = 120 frames.
// Thirty bars: sixty seconds.
export const FPS = 60;
export const BEAT = FPS / 2;
export const BAR = 4 * BEAT;
/**
 * `n` frames of the series' 30 fps grid, in this film's frames: the lengths
 * of fades, reveals and holds were set at 30 fps, and keep their duration.
 */
export const frames = (n: number) => n * (FPS / SERIES_FPS);
/** The beat grid the score and the picture share. */
export const GRID = { bpm: 120 } as const;
/** A sixteenth note, in frames (not a whole number: round where it lands). */
export const STEP = BEAT / 4;
export const step = (n: number) => Math.round(n * STEP);

/** Four bars in the dark, before the first feature. */
export const OPEN_LENGTH = 4 * BAR;
/** Ten features of two bars; then MORE: eight lines, one an eighth note, held for a bar. */
export const CHAPTER_LENGTH = 2 * BAR;
export const MORE_LINES = 8;
export const MORE_LENGTH = MORE_LINES * BEAT;
export const OUTRO_LENGTH = 4 * BAR;

/** The ten features: an id, a name, and one sentence on what its scene shows. */
export const FEATURES = [
  { id: 'scene3d', name: 'SCENE3D', desc: 'Three avatars share one space and one camera.' },
  { id: 'shadows', name: 'SHADOWS', desc: 'One light; the members shadow each other.' },
  { id: 'materials', name: 'MATERIALS', desc: 'Streams, morphs and deformers for a scene material.' },
  { id: 'keyframes', name: 'KEYFRAMES', desc: 'Keys edited in the inspector, written to the TSX.' },
  { id: 'properties', name: 'PROPERTIES', desc: 'Blur, blend, lines and arrows from the panel.' },
  { id: 'sound', name: 'SOUND ONLY', desc: 'The mix alone, as .m4a, .wav or .mp3.' },
  { id: 'plugins', name: 'PLUGINS', desc: 'Dependencies, bundler hooks and Agent Skills.' },
  { id: 'install', name: 'INSTALL', desc: 'The CLI from Homebrew; the packages from npm.' },
  { id: 'faster', name: 'FASTER', desc: 'Three measurements, before and after.' },
  { id: 'hardware', name: 'HARDWARE', desc: 'NVENC, VA-API and VideoToolbox encoders.' },
] as const;
export const FEATURE_COUNT = FEATURES.length;

export const SCENE_LIST = defineScenes([
  { id: 'open', name: 'DEPTH', desc: 'The camera comes in from thirty metres.', durationInFrames: OPEN_LENGTH },
  ...FEATURES.map((feature) => ({ ...feature, durationInFrames: CHAPTER_LENGTH })),
  { id: 'more', name: 'MORE', desc: 'Eight more changes, on the eighths.', durationInFrames: MORE_LENGTH },
  { id: 'outro', name: 'CELESTA 0.12.0', desc: 'Three in one space, and the line.', durationInFrames: OUTRO_LENGTH },
]);
export const SCENE_COUNT = SCENE_LIST.scenes.length;
export const DURATION = SCENE_LIST.durationInFrames;

/** The frame chapter `i` starts (its downbeat). */
export const chapterAt = (i: number) => OPEN_LENGTH + i * CHAPTER_LENGTH;
export const MORE_AT = chapterAt(FEATURE_COUNT);
export const OUTRO_AT = MORE_AT + MORE_LENGTH;

/** In the open: the dolly in, the title, the release, the push to the first feature. */
export const OPEN = { dolly: 0, title: BAR, release: 2 * BAR, push: 3 * BAR } as const;

/** What the release is made of: `git rev-list --count v0.11.0..v0.12.0` and the release notes' pull requests. */
export const COMMITS = 539;
export const PULLS = 104;
