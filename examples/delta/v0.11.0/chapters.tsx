import type { ComponentType, ReactNode } from 'react';
import type { CodeLanguage } from '@celesta-plugin/code';
import type { DemoProps } from './demos/common';
import { EasingsDemo } from './demos/EasingsDemo';
import { ExportDemo } from './demos/ExportDemo';
import { InitDemo } from './demos/InitDemo';
import { KeyframesDemo } from './demos/KeyframesDemo';
import { LintDemo } from './demos/LintDemo';
import { PaletteDemo } from './demos/PaletteDemo';
import { ReviewDemo } from './demos/ReviewDemo';
import { RoughDemo } from './demos/RoughDemo';
import { ScoreDemo } from './demos/ScoreDemo';
import { TextDemo } from './demos/TextDemo';
import { FEATURES } from './timeline';

// The ten features from v0.10.0 to v0.11.0, in the order a film is made:
// start a project, agree on the cut, animate, color, score, review, check,
// export. Each one's id, name and sentence are the scene list's
// (timeline.ts); here is what its page says and shows.

export interface Chapter {
  /** What the feature is, in a few words, beside its number. */
  key: string;
  /** One or two lines; may hold <Span>s. */
  headline: ReactNode;
  /** The sentence under the stage, lit word by word. */
  caption: string;
  file: string;
  language?: CodeLanguage;
  /** At most four lines of at most 45 characters. */
  code: string;
  merged: readonly (readonly [number, string])[];
  Demo: ComponentType<DemoProps>;
}

// The words a headline leans on. The type on a field is one ink, so they read as the rest.
const hi = (text: string) => text;

export const CHAPTERS: readonly Chapter[] = [
  {
    key: 'start from a terminal',
    headline: <>A project from {hi('one command')}.</>,
    caption: 'celesta init starts a project from a template with no window open, and celesta export renders it.',
    file: 'terminal',
    language: 'bash',
    code: 'celesta templates\ncelesta init my-film --template blank\ncelesta export film.tsx film.mp4',
    merged: [[903, 'init, templates'], [904, 'export, info'], [912, 'init projects']],
    Demo: InitDemo,
  },
  {
    key: 'agree on the cut first',
    headline: <>A scene can be a {hi('card')} until it is built.</>,
    caption: 'A scene marked rough plays as a card with its name, its sentence and its length. Drop the status to show the scene.',
    file: 'timeline.ts',
    code: "{ id: 'card', durationInFrames: 120,\n  desc: 'A card slides in from the right.',\n  status: 'rough', Scene: Card }",
    merged: [[879, 'rough cut'], [877, 'scene error boundary']],
    Demo: RoughDemo,
  },
  {
    key: 'values keyed to frames',
    headline: <>Keys that {hi('drift')} and {hi('whip')}.</>,
    caption: 'keyframes() gives the value at a frame, with an easing for each key. A hold can drift, and whip snaps to the next.',
    file: 'demos/KeyframesDemo.tsx',
    code: 'keyframes(frame, [\n  { frame: 10, value: a, drift },\n  { frame: 40, value: a },\n  { frame: 52, value: b, easing: whip }])',
    merged: [[854, 'keyframes()'], [875, 'drift, whip']],
    Demo: KeyframesDemo,
  },
  {
    key: 'curves made to measure',
    headline: <>Easings you can {hi('shape')}.</>,
    caption: 'Easings gains four factories: a CSS cubic-bezier, steps, and back and elastic with your own overshoot and period.',
    file: 'demos/EasingsDemo.tsx',
    code: 'Easings.cubicBezier(0.2, 0, 0, 1)\nEasings.steps(5)\nEasings.back(3).easeOut\nEasings.elastic({ period: 0.25 })',
    merged: [[853, 'easing factories']],
    Demo: EasingsDemo,
  },
  {
    key: 'words, phrases, letters',
    headline: <>Reveal text {hi('a word')} at a time.</>,
    caption: 'TextReveal slides in words, Japanese phrases or single letters, and a typewriter can wait after the characters you choose.',
    file: 'demos/TextDemo.tsx',
    code: '<TextReveal unit="phrase" stagger={6}>\n  {title}\n</TextReveal>',
    merged: [[856, 'reveal units'], [855, 'typing frames, pauses']],
    Demo: TextDemo,
  },
  {
    key: 'a palette for the film',
    headline: <>{hi('Four roles')} color every scene.</>,
    caption: 'definePalettes names four roles and blends of them, so another palette recolors the whole film. This film is drawn from one.',
    file: 'theme.tsx',
    code: "definePalettes({ ink, paper, night }, {\n  derived: { tint: alpha('main', 0.16) } });\n<Theme palette={palettes.get(name)}>",
    merged: [[874, 'role palettes']],
    Demo: PaletteDemo,
  },
  {
    key: 'music without a file',
    headline: <>Sound, written as {hi('data')}.</>,
    caption: "The score plugin makes effects, drums and simple music from calls on the film's own beats. This soundtrack is one.",
    file: 'score.ts',
    code: "s.tempo({ bpm: 120 });\ns.drums({ kick: 'x...x...x...x...' }, at);\ns.fx('whoosh', { frame, reverse: true });",
    merged: [[876, 'score plugin']],
    Demo: ScoreDemo,
  },
  {
    key: 'notes that follow the scene',
    headline: <>Comments stay on {hi('their scene')}.</>,
    caption: 'A review comment is anchored to a scene id, so it moves when the cut changes. Agents list, answer and resolve them over MCP.',
    file: 'celesta-comments/c-3f9a12bc07.json',
    language: 'json',
    code: '{ "anchor": { "chapter": "palettes",\n              "from": 12 },\n  "body": "The accent is loud here." }',
    merged: [[881, 'review comments']],
    Demo: ReviewDemo,
  },
  {
    key: 'what an agent cannot see',
    headline: <>Checks, {hi('measured')} from the frames.</>,
    caption: "Celesta reports flashing, low contrast, short scenes and a blank first frame, and a frame's clock and random follow its time.",
    file: 'terminal',
    language: 'bash',
    code: 'celesta export film.tsx --check-quality',
    merged: [[880, 'quality lint'], [878, 'determinism guard']],
    Demo: LintDemo,
  },
  {
    key: 'out to where it plays',
    headline: <>GIFs, {hi('presets')}, and the time left.</>,
    caption: 'Export an animated GIF with a built-in encoder, pick an official preset for YouTube or Shorts, and see the speed and the time left.',
    file: 'terminal',
    language: 'bash',
    code: "celesta export film.tsx loop.gif\ncelesta export film.tsx film.mp4 \\\n  --preset 'YouTube 1080p'",
    merged: [[882, 'GIF export'], [929, 'MP4 presets'], [867, 'progress']],
    Demo: ExportDemo,
  },
];

if (CHAPTERS.length !== FEATURES.length) throw new Error('v0.11.0/chapters.tsx does not match timeline.ts');
