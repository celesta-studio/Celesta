import { Easings, Group, Rect, Text, interpolate } from '@celesta.studio/react';
import { Arrow, Circle, Line } from '@celesta.studio/shapes';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { BAR, BEAT, frames } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, clamp, mono, rise } from './common';

// PROPERTIES: the panel's new rows, and a canvas they act on. The values
// in the rows are the props of the layers beside them: the circle's blur
// and blend mode, the square's turn, and the ends of an <Arrow> and a
// <Line>.

const MODES = ['normal', 'screen', 'difference', 'add'] as const;
const CANVAS = { width: 640, height: STAGE.height - 45 };

export function PropertiesDemo({ frame }: DemoProps) {
  const P = useP();
  const blur = interpolate(frame, [BEAT, BAR - BEAT, BAR + BEAT, 2 * BAR - BEAT], [0, 28, 28, 4], { easing: Easings.easeInOutCubic, ...clamp });
  const mode = MODES[Math.min(MODES.length - 1, Math.floor(frame / (BAR / 2)))];
  const turn = interpolate(frame, [0, 2 * BAR], [0, 90], clamp);
  const tip = { x: interpolate(frame, [BEAT, BAR], [150, 372], { easing: Easings.easeOutCubic, ...clamp }), y: 330 };
  const rows: readonly (readonly [string, string, number])[] = [
    ['blur', `${blur.toFixed(0)} px`, blur / 28],
    ['blend mode', mode, (MODES.indexOf(mode) + 1) / MODES.length],
    ['rotation', `${turn.toFixed(0)}°`, turn / 90],
    ['arrow x2', tip.x.toFixed(0), (tip.x - 150) / 222],
    ['stroke width', '6 px', 0.4],
  ];
  return (
    <Group>
      <TitleBand title="Properties" right="Circle · Rect · Arrow · Line" />
      <Group y={45} clip={{ width: CANVAS.width, height: CANVAS.height }}>
        <Rect width={CANVAS.width} height={CANVAS.height} fill={P.ground} />
        <Rect x={250} y={170} anchorX={0.5} anchorY={0.5} rotation={turn} width={220} height={220} fill={P.second} />
        <Circle x={400} y={210} anchorX={0.5} anchorY={0.5} radius={130} fill={P.main} blur={blur} blendMode={mode} />
        <Arrow x1={70} y1={tip.y + 90} x2={tip.x} y2={tip.y} stroke={P.accent} strokeWidth={6} />
        <Line x1={70} y1={470} x2={70 + 500 * rise(frame, BEAT, frames(30))} y2={470} stroke={P.grey} strokeWidth={6} dash={[18, 12]} />
      </Group>
      <Rect x={CANVAS.width} y={45} width={1} height={CANVAS.height} fill={P.line} />
      <Group x={CANVAS.width + 28} y={76}>
        {rows.map(([name, value, amount], i) => (
          <Group key={name} y={i * 88} opacity={rise(frame, frames(4 + i * 4))}>
            <Text style={mono(16, P.dim)}>{name}</Text>
            <Text x={STAGE.width - CANVAS.width - 56} anchorX={1} style={mono(18, P.second, 700)}>{value}</Text>
            <Rect y={34} width={STAGE.width - CANVAS.width - 56} height={6} fill={P.line} />
            <Rect y={34} width={(STAGE.width - CANVAS.width - 56) * Math.max(0, Math.min(1, amount))} height={6} fill={P.main} />
          </Group>
        ))}
      </Group>
    </Group>
  );
}
