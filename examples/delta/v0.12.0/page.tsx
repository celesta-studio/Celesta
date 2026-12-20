import { Group, Rect, Text, useCurrentFrame } from '@celesta.studio/react';
import { CaptionTrack } from '@celesta-plugin/components';
import { LayoutBounds } from '@celesta.studio/layout';
import { TextReveal, useFitText } from '@celesta.studio/text';
import { FONT, ease, solid } from '../components/theme';
import type { Chapter } from './chapters';
import { STAGE, useLayout } from './layout';
import { useP } from './theme';
import { CHAPTER_LENGTH, FEATURES, FEATURE_COUNT, frames } from './timeline';

// One feature's page, in two layers with the 3D space between them. The
// back is the dark and the feature's name in its hue, as large as the frame
// takes; the avatar stands in front of it. The front is what is read:
// number, headline, the demo on its slab, the pull requests, and the
// sentence, lit word by word.

const mono = (size: number, color: string, weight = 400) =>
  ({ fontFamily: FONT.mono, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;
export const number = (i: number) => String(i + 1).padStart(2, '0');

/** Where a page's parts sit, for each canvas. `name` is the box the name is fitted to. */
const GEOMETRY = {
  landscape: {
    left: 70, top: 40, name: { width: 1780, max: 400 },
    column: 740, width: 1110, label: 366, head: 398, headSize: 46, headLines: 1, headWidth: 1110,
    stage: { x: 740, y: 474, scale: 1 }, bar: 1046,
    caption: { x: 70, y: 882, width: 600, size: 25, lines: 4 },
  },
  portrait: {
    left: 72, top: 204, name: { width: 808, max: 300 },
    column: 72, width: 808, label: 452, head: 490, headSize: 42, headLines: 3, headWidth: 470,
    stage: { x: 40, y: 720, scale: 0.9 }, bar: 1240,
    caption: { x: 72, y: 1272, width: 808, size: 29, lines: 4 },
  },
} as const;

// Bebas Neue's capitals start 0.1 em below the top of <TextReveal>'s line box.
const LEAD = 0.1;

/** A name's size on this canvas: one line, as large as its box takes. */
function useName(name: string) {
  const layout = useLayout();
  const g = layout.portrait ? GEOMETRY.portrait : GEOMETRY.landscape;
  const size = Math.floor(useFitText(name, { width: g.name.width, height: g.name.max * 2, minFontSize: 80, maxFontSize: g.name.max, maxLines: 1, style: { fontFamily: FONT.display } }).fontSize);
  return { g, size };
}

/** The dark, and a name in the scene's hue: what the avatar stands in front of. */
export function NameBack({ name, from = frames(2) }: { name: string; from?: number }) {
  const layout = useLayout();
  const P = useP();
  const { g, size } = useName(name);
  return (
    <Group>
      <Rect width={layout.width} height={layout.height} fill={P.ground} />
      <TextReveal x={g.left - size * 0.02} y={g.top - size * LEAD} unit="grapheme" from={from} stagger={frames(1)} durationInFrames={frames(12)}
        style={{ fontFamily: FONT.display, fontSize: size, fill: solid(P.main) }}>
        {name}
      </TextReveal>
    </Group>
  );
}

/** The ten features as one bar: shown, showing, still to come. */
export function Progress({ x, y, width, current, progress }: { x: number; y: number; width: number; current: number; progress: number }) {
  const P = useP();
  const gap = 6;
  const cell = (width - gap * (FEATURE_COUNT - 1)) / FEATURE_COUNT;
  return (
    <Group x={x} y={y}>
      {FEATURES.map((feature, i) => (
        <Group key={feature.id} x={i * (cell + gap)}>
          <Rect width={cell} height={8} fill={P.line} />
          {i <= current ? <Rect width={i < current ? cell : cell * progress} height={8} fill={P.main} /> : null}
        </Group>
      ))}
    </Group>
  );
}

export function PageBack({ index }: { index: number }) {
  // The first name lands letter by letter; the others are there when the cut's band has crossed (letters landing under the band would flash).
  return <NameBack name={FEATURES[index].name} from={frames(index === 0 ? 2 : -30)} />;
}

export function PageFront({ chapter, index }: { chapter: Chapter; index: number }) {
  const frame = useCurrentFrame();
  const layout = useLayout();
  const P = useP();
  const g = layout.portrait ? GEOMETRY.portrait : GEOMETRY.landscape;
  const { Demo } = chapter;

  const { label, head, stage, bar, caption } = g;
  const headHeight = Math.round(g.headSize * 1.2);
  const captionHeight = Math.ceil(caption.size * 1.4 * caption.lines) + 12;

  const slab = ease(frame, frames(2), frames(14));
  const pulls = chapter.merged.map(([pull]) => `#${pull}`).join(' ');
  return (
    <Group>
      {/* A backing for the label and headline: her sleeves pass behind them. */}
      <Rect x={g.column - 22} y={label - 16} width={g.headWidth + 44} height={head - label + headHeight * g.headLines + 30} fill={P.ground} opacity={0.88 * ease(frame, frames(4), frames(10))} />
      <Text x={g.column} y={label} opacity={ease(frame, frames(6), frames(10))} style={mono(22, P.main, 700)}>{`Δ${number(index)} / ${FEATURE_COUNT}`}</Text>
      <Text x={g.column + 140} y={label} opacity={ease(frame, frames(6), frames(10))} style={mono(22, P.grey, 700)}>{chapter.key}</Text>
      {layout.portrait ? null : <Text x={g.column + g.width} y={label} anchorX={1} opacity={ease(frame, frames(10), frames(10))} style={mono(20, P.dim, 700)}>{pulls}</Text>}
      <TextReveal x={g.column} y={head} maxWidth={g.headWidth} unit="word" from={frames(8)} stagger={frames(2)} durationInFrames={frames(14)} lineHeight={headHeight}
        style={{ fontFamily: FONT.sans, fontSize: g.headSize, fontWeight: 700, fill: solid(P.second) }}>
        {chapter.headline}
      </TextReveal>
      {/* On the short the slab is her desk: nothing of her shows below its top. */}
      {layout.portrait ? <Rect y={stage.y} width={layout.width} height={layout.height - stage.y} fill={P.ground} /> : null}
      <Group x={stage.x} y={stage.y + 70 * (1 - slab)} opacity={slab} scale={stage.scale}>
        <Group clip={{ width: STAGE.width, height: STAGE.height }}>
          <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />
          <Demo frame={frame} />
        </Group>
        <Rect width={STAGE.width} height={STAGE.height} stroke={P.line} strokeWidth={2} />
        <Rect width={STAGE.width * ease(frame, frames(4), frames(20))} height={4} fill={P.main} />
      </Group>
      <Progress x={layout.portrait ? g.column : stage.x} y={bar} width={g.width} current={index} progress={frame / (CHAPTER_LENGTH - 1)} />
      {layout.portrait ? null : <Rect x={caption.x - 22} y={caption.y - 20} width={caption.width + 44} height={captionHeight + 34} fill={P.ground} opacity={0.94 * ease(frame, frames(8), frames(10))} />}
      <Group x={caption.x} y={caption.y}>
        <LayoutBounds width={caption.width} height={captionHeight}>
          <CaptionTrack cues={[{ from: frames(12), durationInFrames: CHAPTER_LENGTH - frames(26), text: chapter.caption }]} subtitles={false}
            position="top" align="left" margin={0} maxWidth={caption.width} maxLines={caption.lines}
            fontFamily="sans" fontSize={caption.size} lineHeight={1.4} color={P.second} style={{ fontWeight: 500 }}
            background={null} padding={0}
            highlight={{ color: P.ground, background: P.main, spokenColor: P.second, upcomingColor: P.dim, cornerRadius: 0 }} />
        </LayoutBounds>
      </Group>
    </Group>
  );
}
