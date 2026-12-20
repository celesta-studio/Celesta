import { Easings, Group, Rect, Text, interpolate, useCurrentFrame, useTextMetrics } from '@celesta.studio/react';
import { TextReveal, useFitText } from '@celesta.studio/text';
import { FONT, ease, solid } from '../components/theme';
import { useLayout } from './layout';
import { useP } from './theme';
import { BEAT, COMMITS, FEATURES, OPEN, PULLS, frames } from './timeline';

// The open, around the space: the camera comes in from thirty metres in the
// dark; on the second bar the film's name lands behind the avatar; on the
// third the ten features land in front of her, an eighth note apart; on the
// fourth the camera moves to the first feature's angle and the type leaves.

const mono = (size: number, color: string, weight = 400) =>
  ({ fontFamily: FONT.mono, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;
const clamp = { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' } as const;

/** A word as large as the frame takes, centred on `y` (the middle of its capitals). */
export function Giant({ word, y, from, stagger = frames(2), opacity = 1 }: { word: string; y: number; from: number; stagger?: number; opacity?: number }) {
  const layout = useLayout();
  const P = useP();
  const width = layout.width - 2 * (layout.portrait ? 72 : 70);
  const size = Math.floor(useFitText(word, { width, height: 1400, minFontSize: 120, maxFontSize: layout.portrait ? 560 : 640, maxLines: 1, style: { fontFamily: FONT.display } }).fontSize);
  const wide = useTextMetrics(word, { fontFamily: FONT.display, fontSize: size }).width;
  return (
    <TextReveal x={(layout.width - wide) / 2} y={y - size * 0.45} opacity={opacity} unit="grapheme" from={from} stagger={stagger} durationInFrames={frames(14)}
      style={{ fontFamily: FONT.display, fontSize: size, fill: solid(P.main) }}>
      {word}
    </TextReveal>
  );
}

export function OpenBack() {
  const frame = useCurrentFrame();
  const layout = useLayout();
  const P = useP();
  const leave = 1 - interpolate(frame, [OPEN.push + frames(24), OPEN.push + frames(52)], [0, 1], { easing: Easings.easeInCubic, ...clamp });
  return (
    <Group>
      <Rect width={layout.width} height={layout.height} fill={P.ground} />
      {frame >= OPEN.title ? <Giant word="DEPTH" y={layout.portrait ? 800 : 440} from={OPEN.title} opacity={leave} /> : null}
    </Group>
  );
}

export function OpenFront() {
  const frame = useCurrentFrame();
  const layout = useLayout();
  const P = useP();
  const portrait = layout.portrait;
  const left = portrait ? 72 : 70;
  const top = portrait ? layout.safe.top + 16 : 56;
  const leave = 1 - interpolate(frame, [OPEN.push, OPEN.push + frames(14)], [0, 1], { easing: Easings.easeInCubic, ...clamp });
  const columns = portrait ? 2 : 5;
  const gap = 12;
  const chip = { width: ((portrait ? 808 : 1780) - gap * (columns - 1)) / columns, height: portrait ? 64 : 62 };
  const chipsTop = portrait ? 1150 : 884;
  return (
    <Group opacity={leave}>
      <Text x={left} y={top} opacity={ease(frame, frames(8), frames(14))} style={mono(portrait ? 26 : 24, P.grey, 700)}>CELESTA v0.11.0 → v0.12.0</Text>
      <Text x={layout.width - (portrait ? layout.safe.right : left)} y={top} anchorX={1} opacity={ease(frame, OPEN.title, frames(12))} style={mono(portrait ? 26 : 24, P.main, 700)}>DELTA 0.12.0</Text>
      <Text x={left} y={top + 40} opacity={ease(frame, frames(20), frames(14)) * (frame < OPEN.title ? 1 : 0)} style={mono(20, P.dim)}>{`camera  ${(30 - 26 * interpolate(frame, [0, OPEN.title - frames(4)], [0, 1], { easing: Easings.easeOutExpo, ...clamp })).toFixed(1)} m`}</Text>
      {frame >= OPEN.release ? (
        <Group>
          {FEATURES.map((feature, i) => {
            const at = OPEN.release + Math.round(i * BEAT / 2);
            if (frame < at) return null;
            const p = interpolate(frame - at, [0, frames(9)], [0, 1], { easing: Easings.back(2).easeOut, extrapolateRight: 'clamp' });
            return (
              <Group key={feature.id} x={left + (i % columns) * (chip.width + gap)} y={chipsTop + Math.floor(i / columns) * (chip.height + gap) + 26 * (1 - p)} opacity={Math.min(1, p * 1.4)}>
                <Rect width={chip.width} height={chip.height} fill={P.ground} />
                <Rect width={chip.width} height={chip.height} stroke={P.line} strokeWidth={2} />
                <Rect width={6} height={chip.height} fill={P.main} />
                <Text x={24} y={chip.height / 2} anchorY={0.5} style={mono(18, P.main, 700)}>{String(i + 1).padStart(2, '0')}</Text>
                <Text x={64} y={chip.height / 2 + 2} anchorY={0.5} style={{ fontFamily: FONT.display, fontSize: 38, fill: solid(P.second) }}>{feature.name}</Text>
              </Group>
            );
          })}
          <Group x={left} y={chipsTop - 60} opacity={ease(frame, OPEN.release + frames(4), frames(12))}>
            <Rect width={portrait ? 520 : 470} height={48} fill={P.ground} />
            <Text x={16} y={24} anchorY={0.5} style={mono(portrait ? 24 : 22, P.second, 700)}>{`${PULLS} pull requests · ${COMMITS} commits`}</Text>
          </Group>
        </Group>
      ) : null}
    </Group>
  );
}
