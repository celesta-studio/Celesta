import { Easings, Group, Rect, Text, interpolate, useCurrentFrame } from '@celesta.studio/react';
import { FONT, solid } from '../components/theme';
import { useLayout } from './layout';
import { Progress } from './page';
import { useP } from './theme';
import { BEAT, FEATURE_COUNT, MORE_LINES } from './timeline';

// MORE: eight more changes, one landing on each eighth note of the first bar, held for the second.
export const MORE: readonly (readonly [string, string, number])[] = [
  ['DOCTOR', 'celesta doctor checks Node, the GPU and a test render.', 905],
  ['YUV ON THE GPU', 'Video is decoded as YUV and converted in a shader.', 885],
  ['PREFETCH', 'The next video frame is decoded ahead of its turn.', 872],
  ['ERROR BOUNDARY', 'A scene that throws shows a card; the rest keep playing.', 877],
  ['DRAG AND DROP', 'Drop media from the desktop onto the editor.', 926],
  ['MESH BLENDS', 'Plugin meshes take blend modes, groups and masks.', 935],
  ['LINUX', 'A relocatable install, with the CLI in the image.', 914],
  ['--JSON', 'plugin list, install and audit print JSON.', 900],
];
if (MORE.length !== MORE_LINES) throw new Error('v0.11.0/more.tsx does not match timeline.ts');

const mono = (size: number, color: string, weight = 400) =>
  ({ fontFamily: FONT.mono, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;

export function More() {
  const frame = useCurrentFrame();
  const layout = useLayout();
  const P = useP();
  const portrait = layout.portrait;
  const left = portrait ? layout.safe.left : 70;
  const size = portrait ? 236 : 300;
  const top = portrait ? 420 : 122;
  const row = portrait ? 138 : 108;
  const x = portrait ? left : 620;
  const width = portrait ? 808 : 1230;
  return (
    <Group>
      <Rect width={layout.width} height={layout.height} fill={P.main} />
      <Text x={left - size * 0.02} y={(portrait ? layout.safe.top + 12 : 56) + size * 0.7} anchorY="baseline" style={{ fontFamily: FONT.display, fontSize: size, fill: solid(P.ground) }}>MORE</Text>
      {portrait ? null : <Text x={left} y={310} maxWidth={480} style={{ fontFamily: FONT.sans, fontSize: 50, fontWeight: 700, lineHeight: 61, fill: solid(P.ground) }}>Eight more, on the eighths.</Text>}
      {MORE.map(([name, text, pull], i) => {
        const at = Math.round(i * BEAT / 2);
        if (frame < at) return null;
        const p = interpolate(frame - at, [0, 10], [0, 1], { easing: Easings.back(2).easeOut, extrapolateRight: 'clamp' });
        // A line lands as an ink bar, which draws back to a tab at its left.
        const bar = interpolate(frame - at, [3, BEAT], [width, 12], { easing: Easings.easeInOutCubic, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
        const middle = (row - 14) / 2;
        return (
          <Group key={name} x={x + 60 * (1 - p)} y={top + i * row}>
            <Rect y={row - 14} width={width} height={3} fill={P.ground} />
            <Text x={34} y={portrait ? 4 : middle} anchorY={portrait ? 0 : 0.5} style={{ fontFamily: FONT.display, fontSize: portrait ? 62 : 68, fill: solid(P.ground) }}>{name}</Text>
            <Text x={portrait ? 34 : 410} y={portrait ? 76 : middle} anchorY={portrait ? 0 : 0.5} maxWidth={portrait ? width - 50 : 730}
              style={{ fontFamily: FONT.sans, fontSize: 24, fontWeight: 500, fill: solid(P.ground) }}>{text}</Text>
            <Text x={width} y={portrait ? 22 : middle} anchorX={1} anchorY={portrait ? 0 : 0.5} style={mono(20, P.soft, 700)}>{`#${pull}`}</Text>
            <Rect width={bar} height={row - 14} fill={P.ground} />
          </Group>
        );
      })}
      {portrait ? null : <Progress x={70} y={1030} width={520} current={FEATURE_COUNT} progress={1} />}
    </Group>
  );
}
