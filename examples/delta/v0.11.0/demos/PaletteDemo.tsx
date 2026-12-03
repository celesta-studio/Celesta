import { Easings, Group, Rect, Text, Theme, interpolate } from '@celesta.studio/react';
import { Circle } from '@celesta.studio/shapes';
import { FONT } from '../../components/theme';
import { STAGE } from '../layout';
import { PALETTES, useP } from '../theme';
import type { DemoProps } from './common';
import { mono } from './common';

// PALETTES: one card drawn only with role names and blends of them, under
// three <Theme palette>s in turn: `ink` (this film's), `paper`, `night`.
// The swatches are each palette's resolved colors (Palette.colors).
const NAMES = PALETTES.names;
const HOLD = 36;
const START = 10;
const CARD = { x: 36, y: 40, width: 560, height: 560 };
const SWATCHES = ['ground', 'main', 'second', 'accent', 'panel', 'line', 'grey', 'tint'] as const;

/** The card, in whatever palette surrounds it. */
function Card() {
  const P = useP();
  const font = { fontFamily: FONT.display };
  return (
    <Group>
      <Rect width={CARD.width} height={CARD.height} fill="ground" />
      <Rect width={CARD.width} height={64} fill="panel" />
      <Rect y={64} width={CARD.width} height={2} fill="line" />
      <Circle x={24} y={20} radius={12} fill="accent" />
      <Text x={62} y={32} anchorY={0.5} fontSize={20} color="grey" style={{ fontFamily: FONT.mono }}>launch.tsx</Text>
      <Text x={40} y={110} fontSize={128} color="second" style={font}>LAUNCH</Text>
      <Text x={40} y={226} fontSize={128} color="main" style={font}>DAY</Text>
      <Rect x={40} y={372} width={480} height={2} fill="line" />
      <Rect x={40} y={400} width={300} height={16} fill="tint" />
      <Rect x={40} y={400} width={190} height={16} fill="main" />
      <Rect x={40} y={456} width={210} height={64} fill="main" />
      <Text x={145} y={488} anchorX={0.5} anchorY={0.5} fontSize={26} color="ground" style={{ fontFamily: FONT.sans, fontWeight: 700 }}>Watch</Text>
      <Rect x={270} y={456} width={170} height={64} stroke="line" strokeWidth={2} />
      <Text x={355} y={488} anchorX={0.5} anchorY={0.5} fontSize={26} color="grey" style={{ fontFamily: FONT.sans, fontWeight: 700 }}>Later</Text>
    </Group>
  );
}

export function PaletteDemo({ frame }: DemoProps) {
  const P = useP();
  const t = Math.max(0, frame - START);
  const index = Math.min(NAMES.length - 1, Math.floor(t / HOLD));
  const wipe = index === 0 ? 1 : interpolate(t - index * HOLD, [0, 12], [0, 1], { easing: Easings.whip, extrapolateRight: 'clamp' });
  const current = PALETTES.get(NAMES[index]);
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />
      <Group x={CARD.x} y={CARD.y}>
        {index > 0 ? <Theme palette={PALETTES.get(NAMES[index - 1])}><Card /></Theme> : null}
        <Group clip={{ width: CARD.width * wipe, height: CARD.height }}>
          <Theme palette={current}><Card /></Theme>
        </Group>
        {wipe < 1 ? <Rect x={CARD.width * wipe - 3} width={6} height={CARD.height} fill={P.second} /> : null}
      </Group>
      <Group x={640} y={40}>
        {NAMES.map((name, i) => (
          <Group key={name} y={i * 44}>
            <Rect width={320} height={36} fill={i === index ? P.main : P.ground} stroke={i === index ? P.main : P.line} strokeWidth={1} />
            <Text x={14} y={18} anchorY={0.5} style={mono(18, i === index ? P.ground : P.grey, 700)}>{`palette="${name}"`}</Text>
          </Group>
        ))}
        {SWATCHES.map((name, i) => (
          <Group key={name} y={160 + i * 50}>
            <Rect width={40} height={36} fill={P.ground} />
            <Rect width={40} height={36} fill={current.colors[name]} stroke={P.line} strokeWidth={1} />
            <Text x={56} y={18} anchorY={0.5} style={mono(17, i < 4 ? P.second : P.grey, i < 4 ? 700 : 400)}>{name}</Text>
            <Text x={320} y={18} anchorX={1} anchorY={0.5} style={mono(16, P.dim)}>{current.colors[name]}</Text>
          </Group>
        ))}
      </Group>
    </Group>
  );
}
