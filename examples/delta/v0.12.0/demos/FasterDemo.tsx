import { Easings, Group, Rect, Text, interpolate } from '@celesta.studio/react';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { BEAT, frames } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, clamp, mono, rise } from './common';

// FASTER: three measurements from the pull requests' notes
// (docs/handoff/2026-12-11-*.md), before and after. Each is its own scene
// on its own machine, so the rows do not compare with each other.

const ROWS = [
  { name: '99,000 opaque circles at 4K', where: 'a frame · #1009', before: 165, after: 84, unit: 'ms', digits: 0 },
  { name: 'Benchmark scene, export', where: 'whole export · #1016', before: 7.84, after: 6.19, unit: 's', digits: 2 },
  { name: 'Runs of rectangles, pipeline', where: 'wall, median · #1013', before: 13.198, after: 11.255, unit: 's', digits: 2 },
] as const;
const BAR_WIDTH = STAGE.width - 56 - 150;

export function FasterDemo({ frame }: DemoProps) {
  const P = useP();
  return (
    <Group>
      <TitleBand title="measured" right="before → after" />
      {ROWS.map((row, i) => {
        const from = frames(6) + i * 2 * BEAT;
        const grow = interpolate(frame, [from, from + frames(16)], [0, 1], { easing: Easings.easeOutCubic, ...clamp });
        const cut = interpolate(frame, [from + frames(14), from + frames(40)], [0, 1], { easing: Easings.easeInOutCubic, ...clamp });
        const now = row.before + (row.after - row.before) * cut;
        const saved = Math.round((1 - row.after / row.before) * 100);
        return (
          <Group key={row.name} x={28} y={76 + i * 160} opacity={rise(frame, from - frames(4))}>
            <Text style={mono(20, P.second, 700)}>{row.name}</Text>
            <Text x={STAGE.width - 56} anchorX={1} y={3} style={mono(15, P.dim)}>{row.where}</Text>
            <Rect y={40} width={BAR_WIDTH * grow} height={26} fill={P.line} />
            <Text x={BAR_WIDTH + 14} y={53} anchorY={0.5} style={mono(18, P.dim)}>{`${row.before.toFixed(row.digits)} ${row.unit}`}</Text>
            <Rect y={74} width={BAR_WIDTH * grow * (now / row.before)} height={38} fill={P.main} />
            <Text x={BAR_WIDTH + 14} y={93} anchorY={0.5} style={mono(22, P.main, 700)}>{`${now.toFixed(row.digits)} ${row.unit}`}</Text>
            <Text x={BAR_WIDTH * (row.after / row.before) - 12} y={93} anchorX={1} anchorY={0.5} opacity={rise(frame, from + frames(40))} style={mono(18, P.ground, 700)}>{`−${saved}%`}</Text>
          </Group>
        );
      })}
    </Group>
  );
}
