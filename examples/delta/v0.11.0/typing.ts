import { typewriterFrames } from '@celesta.studio/text';

// INIT's terminal: what is typed and when, in chapter frames. The demo
// draws these and the score ticks on the same frames (typewriterFrames).
export interface TermLine { at: number; text: string; command?: boolean; tone?: 'ok' | 'dim' }

export const FRAMES_PER_CHAR = 0.75;

export const INIT_LINES: readonly TermLine[] = [
  { at: 10, text: 'celesta templates', command: true },
  { at: 26, text: 'blank      dialogue      ranking      slideshow', tone: 'dim' },
  { at: 36, text: 'celesta init my-film --template blank', command: true },
  { at: 68, text: 'Initialized Celesta project in ~/work/my-film', tone: 'ok' },
  { at: 71, text: 'Edit film.tsx.', tone: 'dim' },
  { at: 82, text: 'celesta export film.tsx film.mp4', command: true },
];

/** Every frame a character of a command appears on, in chapter frames. */
export const INIT_TICKS: readonly number[] = INIT_LINES.filter((line) => line.command)
  .flatMap((line) => typewriterFrames(line.text, { from: line.at, framesPerChar: FRAMES_PER_CHAR }));
