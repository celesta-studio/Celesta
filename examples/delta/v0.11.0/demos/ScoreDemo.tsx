import { Group, Rect, Text } from '@celesta.studio/react';
import { STAGE } from '../layout';
import { score } from '../score';
import { useP } from '../theme';
import { CHAPTER_LENGTH, chapterAt } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, mono } from './common';

// SCORE: the two bars playing now, as the events the score plugin
// resolved them to (score.events): one lane per drum and per track, a note
// placed by its frame, its length and its pitch. Nothing is drawn by hand.
const FROM = chapterAt(6);
const LANES = ['kick', 'clap', 'hat', 'shaker', 'bass', 'keys', 'mallet', 'bell', 'fx'] as const;
const LEFT = 130;
const WIDTH = STAGE.width - LEFT - 30;
const TOP = 70;
const LANE = 58;

const EVENTS = score.events
  .filter((event) => event.frame >= FROM && event.frame < FROM + CHAPTER_LENGTH)
  .map((event) => ({
    lane: LANES.indexOf((event.kind === 'note' ? event.track : event.kind === 'fx' ? 'fx' : event.name) as (typeof LANES)[number]),
    at: event.frame - FROM,
    length: event.kind === 'note' ? (event.length ?? 0.1) * score.fps : 3,
    midi: event.midi,
    accent: event.vel > 0.7,
  }))
  .filter((event) => event.lane >= 0);

/** Each lane's pitch range, to place its notes by height. */
const RANGE = LANES.map((_, lane) => {
  const pitches = EVENTS.filter((e) => e.lane === lane && e.midi !== undefined).map((e) => e.midi as number);
  return pitches.length ? { low: Math.min(...pitches), high: Math.max(...pitches) } : null;
});

export function ScoreDemo({ frame }: DemoProps) {
  const P = useP();
  const x = (f: number) => LEFT + (f / CHAPTER_LENGTH) * WIDTH;
  const played = EVENTS.filter((e) => e.at <= frame).length;
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />
      <TitleBand title="score.events" right={`${played} / ${EVENTS.length} · 120 BPM · 48 kHz`} />
      {Array.from({ length: 9 }, (_, i) => (
        <Rect key={i} x={x(i * 15)} y={TOP - 6} width={i % 4 === 0 ? 2 : 1} height={LANES.length * LANE + 6} fill={P.line} />
      ))}
      {LANES.map((lane, i) => (
        <Group key={lane} y={TOP + i * LANE}>
          <Rect x={20} y={LANE - 1} width={STAGE.width - 50} height={1} fill={P.line} />
          <Text x={20} y={LANE / 2} anchorY={0.5} style={mono(17, P.grey)}>{lane}</Text>
        </Group>
      ))}
      {EVENTS.map((event, i) => {
        const range = RANGE[event.lane];
        const up = range && event.midi !== undefined && range.high > range.low ? (event.midi - range.low) / (range.high - range.low) : 0.5;
        const lit = frame >= event.at;
        const ringing = lit && frame < event.at + Math.max(event.length, 4);
        return (
          <Rect key={i} x={x(event.at)} y={TOP + event.lane * LANE + 8 + (1 - up) * (LANE - 28)}
            width={Math.max(5, (event.length / CHAPTER_LENGTH) * WIDTH - 2)} height={12}
            fill={ringing ? P.second : lit ? P.main : P.dim} opacity={lit ? 1 : event.accent ? 0.9 : 0.6} />
        );
      })}
      <Rect x={x(Math.min(frame, CHAPTER_LENGTH - 1)) - 1} y={TOP - 10} width={2} height={LANES.length * LANE + 14} fill={P.second} />
    </Group>
  );
}
