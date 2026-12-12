import { Group, Rect, ScenePlaceholder, Text, useCurrentFrame, useVideoConfig } from '@celesta.studio/react';
import { CaptionTrack } from '@celesta-plugin/components';
import { LayoutBounds } from '@celesta.studio/layout';
import { TextReveal, useFitText } from '@celesta.studio/text';
import { DiffPanel } from '../components/DiffPanel';
import { FONT, ease, solid } from '../components/theme';
import type { Chapter } from './chapters';
import { STAGE, useLayout } from './layout';
import { useP } from './theme';
import { CHAPTER_LENGTH, FEATURES, FEATURE_COUNT, FINAL_AT, SCENE_COUNT } from './timeline';

// One feature's page: a field of its color, its name as large as the
// frame takes, and its demo on an ink slab. For its first frames the slab
// is the scene's rough-cut card (the real <ScenePlaceholder>); on FINAL_AT
// it is cut in. The sentence is lit word by word, and the bar under the
// slab is the ten features, filled as far as the film has come.

const mono = (size: number, color: string, weight = 400) =>
  ({ fontFamily: FONT.mono, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;
export const number = (i: number) => String(i + 1).padStart(2, '0');

/** Where a page's parts sit, for each canvas. `name` is the box the name is fitted to. */
const GEOMETRY = {
  landscape: {
    left: 70, top: 56, name: { width: 1780, max: 400 }, lines: 1,
    label: 384, head: 428, headSize: 50, width: 700,
    stage: { x: 850, y: 372 }, bar: { x: 850, y: 1030, width: 1000 },
    diff: { y: 588 }, caption: { y: 0, size: 27, lines: 3 },
  },
  portrait: {
    left: 72, top: 204, name: { width: 808, max: 300 }, lines: 2,
    label: 0, head: 0, headSize: 44, width: 808,
    stage: { x: 40, y: 0 }, bar: { x: 72, y: 0, width: 808 },
    diff: { y: 0 }, caption: { y: 0, size: 29, lines: 3 },
  },
} as const;

// Bebas Neue: capitals stand 0.7 em tall, and <TextReveal> puts the
// baseline 0.8 of the line box down, so they start 0.1 em below its top.
const CAP = 0.7;
const LEAD = 0.1;

/** The ten features as one bar: cut in, being cut, still to come. */
export function Progress({ x, y, width, current, progress }: { x: number; y: number; width: number; current: number; progress: number }) {
  const P = useP();
  const gap = 6;
  const cell = (width - gap * (FEATURE_COUNT - 1)) / FEATURE_COUNT;
  return (
    <Group x={x} y={y}>
      {FEATURES.map((feature, i) => (
        <Group key={feature.id} x={i * (cell + gap)}>
          <Rect width={cell} height={12} fill={P.soft} opacity={0.4} />
          {i <= current ? <Rect width={i < current ? cell : cell * progress} height={12} fill={P.ground} /> : null}
        </Group>
      ))}
    </Group>
  );
}

/** The slab: the scene's rough card, then its demo. */
function Stage({ chapter, index, frame }: { chapter: Chapter; index: number; frame: number }) {
  const P = useP();
  const { width, height } = useVideoConfig();
  const { Demo } = chapter;
  const feature = FEATURES[index];
  // The placeholder is sized from the composition: fit the whole card in the slab.
  const k = Math.min(STAGE.width / width, STAGE.height / height);
  return (
    <Group clip={{ width: STAGE.width, height: STAGE.height }}>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.ground} />
      {frame >= FINAL_AT ? <Demo frame={frame} /> : (
        <Group x={(STAGE.width - width * k) / 2} y={(STAGE.height - height * k) / 2} scale={k}>
          <ScenePlaceholder name={feature.name} desc={feature.desc} index={index + 1} count={SCENE_COUNT} durationInFrames={CHAPTER_LENGTH} />
        </Group>
      )}
    </Group>
  );
}

export function Page({ chapter, index }: { chapter: Chapter; index: number }) {
  const frame = useCurrentFrame();
  const layout = useLayout();
  const P = useP();
  const g = layout.portrait ? GEOMETRY.portrait : GEOMETRY.landscape;
  const feature = FEATURES[index];

  // The name, as large as its box takes: one line, or a word a line on the short.
  const words = g.lines > 1 && feature.name.includes(' ') ? feature.name.split(' ') : [feature.name];
  const max = words.length > 1 ? 236 : g.name.max;
  const fit = { width: g.name.width, height: max * 2, minFontSize: 80, maxFontSize: max, maxLines: 1, style: { fontFamily: FONT.display } } as const;
  const first = useFitText(words[0], fit).fontSize;
  const second = useFitText(words[1] ?? words[0], fit).fontSize;
  const size = Math.floor(Math.min(first, second));
  const nameHeight = size * CAP + (words.length - 1) * size * 0.86;

  // The short stacks its parts under the name; the film has fixed rows.
  const label = layout.portrait ? g.top + nameHeight + 30 : g.label;
  const head = layout.portrait ? label + 40 : g.head;
  const headHeight = Math.round(g.headSize * 1.22);
  const stage = { x: g.stage.x, y: layout.portrait ? head + headHeight * 2 + 22 : g.stage.y };
  const bar = { ...g.bar, y: layout.portrait ? stage.y + STAGE.height + 18 : g.bar.y };
  const lines = chapter.code.split('\n').length;
  const caption = { y: layout.portrait ? bar.y + 34 : g.diff.y + 56 + lines * 46 + 26, size: g.caption.size };
  const captionHeight = Math.ceil(caption.size * 1.42 * g.caption.lines) + 12;

  const slab = ease(frame, 0, 14);
  const code = ease(frame, 12, 16);
  const typed = Math.max(0, Math.floor((frame - 16) * 2.6));
  return (
    <Group>
      <Rect width={layout.width} height={layout.height} fill={P.main} />
      {words.map((word, i) => (
        <TextReveal key={word} x={g.left - size * 0.02} y={g.top - size * LEAD + i * size * 0.86} unit="grapheme" from={2 + i * 4} stagger={1} durationInFrames={12}
          style={{ fontFamily: FONT.display, fontSize: size, fill: solid(P.ground) }}>
          {word}
        </TextReveal>
      ))}
      <Text x={g.left} y={label} opacity={ease(frame, 6, 10)} style={mono(24, P.ground, 700)}>{`Δ${number(index)} / ${FEATURE_COUNT}`}</Text>
      <Text x={g.left + 150} y={label} opacity={ease(frame, 6, 10)} style={mono(24, P.soft, 700)}>{chapter.key}</Text>
      <TextReveal x={g.left} y={head} maxWidth={g.width} unit="word" from={8} stagger={2} durationInFrames={14} lineHeight={headHeight}
        style={{ fontFamily: FONT.sans, fontSize: g.headSize, fontWeight: 700, fill: solid(P.ground) }}>
        {chapter.headline}
      </TextReveal>
      {layout.portrait ? null : (
        <Group opacity={code} y={16 * (1 - code)}>
          <DiffPanel x={g.left} y={g.diff.y} width={g.width} file={chapter.file} code={chapter.code} language={chapter.language} typed={typed} />
        </Group>
      )}
      <Group x={stage.x} y={stage.y + 90 * (1 - slab)}>
        <Stage chapter={chapter} index={index} frame={frame} />
      </Group>
      <Progress {...bar} current={index} progress={frame / (CHAPTER_LENGTH - 1)} />
      <Group x={g.left} y={caption.y}>
        <LayoutBounds width={g.width} height={captionHeight}>
          <CaptionTrack cues={[{ from: FINAL_AT + 2, durationInFrames: CHAPTER_LENGTH - FINAL_AT - 16, text: chapter.caption }]} subtitles={false}
            position="top" align="left" margin={0} maxWidth={g.width} maxLines={g.caption.lines}
            fontFamily="sans" fontSize={caption.size} lineHeight={1.42} color={P.ground} style={{ fontWeight: 500 }}
            background={null} padding={0}
            highlight={{ color: P.main, background: P.ground, spokenColor: P.ground, upcomingColor: P.soft, cornerRadius: 0 }} />
        </LayoutBounds>
      </Group>
    </Group>
  );
}
