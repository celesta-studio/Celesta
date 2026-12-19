import { Group, Rect, Text, useCurrentFrame } from '@celesta.studio/react';
import { TextReveal, useFitText } from '@celesta.studio/text';
import { FONT, ease, solid } from '../components/theme';
import { useLayout } from './layout';
import { Giant } from './open';
import { useP } from './theme';
import { BAR, COMMITS, PULLS, frames } from './timeline';

// The outro: the version behind the three, and the series' line in front
// of them. Its last frame is the poster.

const mono = (size: number, color: string, weight = 400) =>
  ({ fontFamily: FONT.mono, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;
export const LINE = 'EVERY UPDATE IS A DIFF.';
export const CREDIT = 'Avatar: RadDoll V3 by まおー (@三丁目の魔界)';

export function OutroBack() {
  const layout = useLayout();
  const P = useP();
  return (
    <Group>
      <Rect width={layout.width} height={layout.height} fill={P.ground} />
      {/* All six at once: a digit a step after the cut's band would flash. */}
      <Giant word="0.12.0" y={layout.portrait ? 470 : 330} from={frames(4)} stagger={0} />
    </Group>
  );
}

export function OutroFront() {
  const frame = useCurrentFrame();
  const layout = useLayout();
  const P = useP();
  const portrait = layout.portrait;
  const left = portrait ? 72 : 70;
  const top = portrait ? layout.safe.top + 16 : 56;
  const width = layout.width - 2 * left;
  const words = portrait ? ['EVERY UPDATE', 'IS A DIFF.'] : [LINE];
  const fit = { width, height: 900, minFontSize: 60, maxFontSize: 260, maxLines: 1, style: { fontFamily: FONT.display } } as const;
  const size = Math.floor(Math.min(useFitText(words[0], fit).fontSize, useFitText(words[words.length - 1], fit).fontSize, portrait ? 220 : 172));
  const band = { height: words.length * size * 0.86 + (portrait ? 150 : 96), y: 0 };
  band.y = portrait ? layout.height - layout.safe.bottom - band.height - 10 : layout.height - band.height;
  const p = ease(frame, BAR - frames(8), frames(14));
  return (
    <Group>
      <Text x={left} y={top} opacity={ease(frame, frames(6), frames(12))} style={mono(portrait ? 26 : 24, P.grey, 700)}>CELESTA v0.11.0 → v0.12.0</Text>
      <Text x={layout.width - (portrait ? layout.safe.right : left)} y={top} anchorX={1} opacity={ease(frame, frames(10), frames(12))} style={mono(portrait ? 26 : 24, P.main, 700)}>{`${PULLS} PRs · ${COMMITS} commits`}</Text>
      <Group y={band.y + 60 * (1 - p)} opacity={p}>
        <Rect width={layout.width} height={portrait ? band.height : band.height + 4} fill={P.ground} opacity={0.9} />
        <Rect width={layout.width} height={4} fill={P.main} />
        {words.map((word, i) => (
          <TextReveal key={word} x={left - size * 0.02} y={22 + i * size * 0.86} unit="word" from={BAR + frames(-4 + i * 6)} stagger={frames(3)} durationInFrames={frames(12)}
            style={{ fontFamily: FONT.display, fontSize: size, fill: solid(P.second) }}>
            {word}
          </TextReveal>
        ))}
        <Text x={left} y={band.height - (portrait ? 84 : 40)} anchorY={0.5} opacity={ease(frame, 2 * BAR, frames(14))} style={{ fontFamily: FONT.sans, fontSize: portrait ? 24 : 22, fontWeight: 500, fill: solid(P.grey) }}>{CREDIT}</Text>
        <Text x={portrait ? left : layout.width - left} y={band.height - (portrait ? 44 : 40)} anchorX={portrait ? 0 : 1} anchorY={0.5} opacity={ease(frame, 2 * BAR + frames(6), frames(14))} style={mono(portrait ? 24 : 22, P.main, 700)}>celesta.studio</Text>
      </Group>
    </Group>
  );
}
