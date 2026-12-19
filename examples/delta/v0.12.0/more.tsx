import { Easings, Group, Rect, Text, interpolate, useCurrentFrame } from '@celesta.studio/react';
import { FONT, solid } from '../components/theme';
import { useLayout } from './layout';
import { useP } from './theme';
import { BEAT, MORE_LINES, frames } from './timeline';

// MORE: eight more changes, one landing on each eighth note of the first
// bar, held for the second. The VRM plugin's are one line here: it was
// 0.10.0's subject, and it is to leave this repository after 1.0.
export const MORE: readonly (readonly [string, string, number])[] = [
  ['VRM MOTION', 'One motion prop, look-at from VRMA, and eased fades.', 927],
  ['UPDATE NOTICE', 'The editor says when a newer Celesta is out.', 962],
  ['APP ICON', 'A new icon, and a DMG to drag it from.', 948],
  ['FROM REMOTION', 'A migration guide, and a skill that follows it.', 959],
  ['FIRST VIDEO', 'A guide from an empty folder to an MP4.', 958],
  ['AUDIO RELOAD', 'Replace a sound file; the preview plays the new one.', 1022],
  ['QUARANTINE', 'A plugin from the internet says so before it runs.', 979],
  ['ARM64 CI', 'Linux and Windows on ARM are built and tested.', 1095],
];
if (MORE.length !== MORE_LINES) throw new Error('v0.12.0/more.tsx does not match timeline.ts');

const mono = (size: number, color: string, weight = 400) =>
  ({ fontFamily: FONT.mono, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;

export function MoreFront() {
  const frame = useCurrentFrame();
  const { portrait } = useLayout();
  const P = useP();
  const x = portrait ? 72 : 740;
  const width = portrait ? 808 : 1110;
  const top = portrait ? 600 : 352;
  const row = portrait ? 116 : 86;
  return (
    <Group>
      {MORE.map(([name, text, pull], i) => {
        const at = Math.round(i * BEAT / 2);
        if (frame < at) return null;
        const p = interpolate(frame - at, [0, frames(10)], [0, 1], { easing: Easings.back(2).easeOut, extrapolateRight: 'clamp' });
        // A line lands behind a tab of the hue, which draws back to its left edge.
        const bar = interpolate(frame - at, [frames(3), BEAT], [200, 8], { easing: Easings.easeInOutCubic, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
        const middle = (row - 12) / 2;
        return (
          <Group key={name} x={x + 60 * (1 - p)} y={top + i * row}>
            <Rect width={width} height={row - 12} fill={P.ground} opacity={0.86} />
            <Rect y={row - 12} width={width} height={2} fill={P.line} />
            <Text x={28} y={portrait ? 6 : middle + 2} anchorY={portrait ? 0 : 0.5} style={{ fontFamily: FONT.display, fontSize: portrait ? 52 : 54, fill: solid(P.second) }}>{name}</Text>
            <Text x={portrait ? 28 : 330} y={portrait ? 64 : middle} anchorY={portrait ? 0 : 0.5} maxWidth={portrait ? width - 50 : 660}
              style={{ fontFamily: FONT.sans, fontSize: portrait ? 25 : 23, fontWeight: 500, fill: solid(P.grey) }}>{text}</Text>
            <Text x={width - 16} y={portrait ? 24 : middle} anchorX={1} anchorY={portrait ? 0 : 0.5} style={mono(19, P.main, 700)}>{`#${pull}`}</Text>
            <Rect width={bar} height={row - 12} fill={P.main} />
          </Group>
        );
      })}
    </Group>
  );
}
