import { Easings, Group, Rect, Text } from '@celesta.studio/react';
import { Circle, Path } from '@celesta.studio/shapes';
import { STAGE } from '../layout';
import { useP } from '../theme';
import type { DemoProps } from './common';
import { mono } from './common';

// EASINGS: the four factories, each curve drawn from the function itself
// and ridden by a dot and by the bar beside it, once a bar.
const CURVES: readonly { label: string; fn: (t: number) => number }[] = [
  { label: 'cubicBezier(0.2, 0, 0, 1)', fn: Easings.cubicBezier(0.2, 0, 0, 1) },
  { label: 'steps(5)', fn: Easings.steps(5) },
  { label: 'back(3).easeOut', fn: Easings.back(3).easeOut },
  { label: 'elastic({ period: 0.25 }).easeOut', fn: Easings.elastic({ period: 0.25 }).easeOut },
];
const CELL = { width: 500, height: 320 };
const PLOT = { x: 46, y: 96, width: 330, height: 150 };
const SAMPLES = 80;

export function EasingsDemo({ frame }: DemoProps) {
  const P = useP();
  const t = Math.min(1, Math.max(0, ((frame - 10) % 50) / 40));
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />
      <Rect x={CELL.width} width={1} height={STAGE.height} fill={P.line} />
      <Rect y={CELL.height} width={STAGE.width} height={1} fill={P.line} />
      {CURVES.map((curve, i) => {
        const px = (u: number) => PLOT.x + u * PLOT.width;
        const py = (v: number) => PLOT.y + (1 - v) * PLOT.height;
        const points = Array.from({ length: SAMPLES + 1 }, (_, n) => [px(n / SAMPLES), py(curve.fn(n / SAMPLES))] as [number, number]);
        const v = curve.fn(t);
        return (
          <Group key={curve.label} x={(i % 2) * CELL.width} y={Math.floor(i / 2) * CELL.height}>
            <Text x={24} y={22} style={mono(17, P.second, 700)}>{curve.label}</Text>
            <Rect x={PLOT.x} y={py(1)} width={PLOT.width} height={1} fill={P.line} />
            <Rect x={PLOT.x} y={py(0)} width={PLOT.width} height={1} fill={P.line} />
            <Path points={points} stroke={P.main} strokeWidth={3} join="round" />
            <Circle x={px(t) - 9} y={py(v) - 9} radius={9} fill={P.second} />
            <Rect x={410} y={py(1)} width={44} height={PLOT.height} stroke={P.line} strokeWidth={1} />
            <Rect x={410} y={py(v) - 6} width={44} height={12} fill={P.main} />
          </Group>
        );
      })}
    </Group>
  );
}
