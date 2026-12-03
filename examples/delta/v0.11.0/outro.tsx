import { Group, Rect, Text, interpolate, useCurrentFrame } from '@celesta.studio/react';
import { TextReveal, useFitText } from '@celesta.studio/text';
import { Delta } from '../components/Delta';
import { BEAT, FONT, solid } from '../components/theme';
import { useLayout } from './layout';
import { number } from './page';
import { SCENE_FIELDS, colorsOf, useP } from './theme';
import { COMMITS, FEATURES, PULLS, step } from './timeline';

// Four bars: the series' line, as large as the frame takes, a word a
// beat; under it the ten features as chips of their colors, and the
// release. The last frame is the poster.

const mono = (size: number, color: string, weight = 400) =>
  ({ fontFamily: FONT.mono, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;
const clamp = { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' } as const;

export const SLOGAN = 'Every update is a diff.';
const LINES = {
  landscape: ['EVERY UPDATE', 'IS A DIFF.'],
  portrait: ['EVERY', 'UPDATE', 'IS A', 'DIFF.'],
} as const;

export function Outro() {
  const frame = useCurrentFrame();
  const layout = useLayout();
  const P = useP();
  const portrait = layout.portrait;
  const left = portrait ? layout.safe.left : 70;
  const width = portrait ? 808 : 1780;
  const top = portrait ? layout.safe.top + 60 : 138;
  const lines = portrait ? LINES.portrait : LINES.landscape;

  const max = portrait ? 270 : 370;
  const fit = { width, height: max * 2, minFontSize: 80, maxFontSize: max, maxLines: 1, style: { fontFamily: FONT.display } } as const;
  const size = Math.floor(Math.min(useFitText(lines[0], fit).fontSize, useFitText(lines[1], fit).fontSize));
  const pitch = size * 0.84;
  const under = top + (lines.length - 1) * pitch + size * 0.7;

  const cols = portrait ? 5 : 10;
  const gap = portrait ? 12 : 16;
  const chip = { width: (width - gap * (cols - 1)) / cols, height: portrait ? 78 : 124 };
  const chips = under + (portrait ? 30 : 52);
  // The release's name stands on this baseline.
  const foot = chips + (portrait ? 2 * chip.height + gap + 84 : chip.height + 134);
  return (
    <Group>
      <Rect width={layout.width} height={layout.height} fill={P.main} />
      <Group x={left} y={top - (portrait ? 48 : 62)}>
        <Delta x={14} y={14} size={30} fill={P.ground} />
        <Text x={46} y={0} style={mono(portrait ? 24 : 28, P.ground, 700)}>DELTA 0.11.0</Text>
      </Group>
      {lines.map((line, i) => (
        <TextReveal key={line} x={left - size * 0.02} y={top - size * 0.1 + i * pitch} unit="word" from={2 + i * (portrait ? BEAT / 2 : BEAT)} stagger={portrait ? 4 : Math.round(BEAT / 2)} durationInFrames={12}
          style={{ fontFamily: FONT.display, fontSize: size, fill: solid(P.ground) }}>
          {line}
        </TextReveal>
      ))}
      {FEATURES.map((feature, i) => {
        const shown = interpolate(frame, [36 + step(i), 36 + step(i) + 8], [0, 1], clamp);
        if (shown <= 0) return null;
        const label = Math.min(chip.height * 0.36, chip.width * 0.2);
        return (
          <Group key={feature.id} x={left + (i % cols) * (chip.width + gap)} y={chips + Math.floor(i / cols) * (chip.height + gap) + 20 * (1 - shown)} opacity={shown}>
            <Rect width={chip.width} height={chip.height} fill={colorsOf(SCENE_FIELDS[i + 1]).main} stroke={P.ground} strokeWidth={4} />
            <Text x={12} y={10} style={mono(portrait ? 14 : 16, P.ground, 700)}>{number(i)}</Text>
            <Text x={12} y={chip.height - 8} anchorY={1} style={{ fontFamily: FONT.display, fontSize: label, fill: solid(P.ground) }}>{feature.name}</Text>
          </Group>
        );
      })}
      <Group opacity={interpolate(frame, [60, 74], [0, 1], clamp)}>
        <Text x={left - 2} y={foot} anchorY="baseline" style={{ fontFamily: FONT.display, fontSize: portrait ? 84 : 124, fill: solid(P.ground) }}>CELESTA 0.11.0</Text>
        <Text x={portrait ? left : left + width} anchorX={portrait ? 0 : 1} y={foot + (portrait ? 22 : -66)} style={mono(portrait ? 19 : 24, P.ground, 700)}>
          github.com/celesta-studio/Celesta
        </Text>
        <Text x={portrait ? left : left + width} anchorX={portrait ? 0 : 1} y={foot + (portrait ? 54 : -28)} style={mono(portrait ? 17 : 22, P.ground)}>
          {`v0.10.0 → v0.11.0 · ${PULLS} pull requests · ${COMMITS} commits`}
        </Text>
      </Group>
    </Group>
  );
}
