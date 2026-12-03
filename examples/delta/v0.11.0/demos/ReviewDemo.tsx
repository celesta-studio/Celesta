import { Easings, Group, Rect, Text, interpolate } from '@celesta.studio/react';
import { Path } from '@celesta.studio/shapes';
import { C } from '../../components/theme';
import { STAGE } from '../layout';
import { useP } from '../theme';
import type { DemoProps } from './common';
import { mono, rise, sans } from './common';

// REVIEW: a comment anchored to the scene `palettes`, 12 frames in. When
// the scene before it grows, the pin moves with its scene; an agent's reply
// and the resolution land in the same thread. The Comments tab is drawn
// after docs/handoff/2026-11-22-review-comments.md, not captured.
const SCENES = [
  { id: 'keyframes', length: 120 },
  { id: 'easings', length: 120 },
  { id: 'palettes', length: 120 },
  { id: 'score', length: 120 },
] as const;
const STRIP = { x: 40, y: 96, width: 920, height: 64 };
const RETIME = [44, 58] as const;

export function ReviewDemo({ frame }: DemoProps) {
  const P = useP();
  const grown = interpolate(frame, RETIME, [0, 90], { easing: Easings.easeInOutCubic, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
  const lengths = SCENES.map((scene, i) => scene.length + (i === 1 ? grown : 0));
  const total = lengths.reduce((sum, n) => sum + n, 0);
  let cursor = 0;
  const spans = lengths.map((length) => {
    const from = cursor;
    cursor += length;
    return { x: STRIP.x + (from / total) * STRIP.width, width: (length / total) * STRIP.width };
  });
  const pin = spans[2].x + (12 / total) * STRIP.width;
  const resolved = frame >= 96;
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />
      <Text x={40} y={36} style={mono(18, P.grey)}>Timeline</Text>
      <Text x={960} y={36} anchorX={1} style={mono(18, grown > 0 ? P.main : P.dim)}>{`easings  ${(lengths[1] / 30).toFixed(1)} s`}</Text>
      {SCENES.map((scene, i) => (
        <Group key={scene.id} x={spans[i].x} y={STRIP.y}>
          <Rect width={spans[i].width - 4} height={STRIP.height} fill={i === 2 ? P.tint : P.raised} stroke={i === 2 ? P.main : P.line} strokeWidth={i === 2 ? 2 : 1} />
          <Text x={12} y={STRIP.height / 2} anchorY={0.5} style={mono(17, i === 2 ? P.second : P.grey, i === 2 ? 700 : 400)}>{scene.id}</Text>
        </Group>
      ))}
      <Group x={pin} y={STRIP.y - 20} opacity={rise(frame, 10, 6)}>
        <Path points={[[-11, 0], [11, 0], [0, 18]]} closed fill={resolved ? C.green : P.accent} />
        <Rect x={-1} y={16} width={2} height={STRIP.height + 8} fill={resolved ? C.green : P.accent} />
      </Group>
      <Group x={40} y={206}>
        <Rect width={920} height={400} fill={P.ground} stroke={P.line} strokeWidth={1} />
        <Text x={24} y={22} style={mono(18, P.second, 700)}>Comments</Text>
        <Text x={896} y={22} anchorX={1} style={mono(17, resolved ? C.green : P.accent)}>{resolved ? '0 open' : '1 open'}</Text>
        <Rect y={58} width={920} height={1} fill={P.line} />
        <Group x={24} y={80} opacity={rise(frame, 14, 8)}>
          <Rect width={8} height={110} fill={resolved ? C.green : P.accent} />
          <Text x={28} y={0} style={mono(17, P.grey)}>reviewer · palettes + 12 frames</Text>
          <Text x={28} y={36} style={sans(34, P.second, 700)}>The accent is loud here.</Text>
        </Group>
        <Group x={64} y={210} opacity={rise(frame, 66, 8)}>
          <Rect width={8} height={100} fill={P.main} />
          <Text x={28} y={0} style={mono(17, P.grey)}>agent · reply over MCP</Text>
          <Text x={28} y={36} style={sans(30, P.second)}>Lowered it to 60 %. Have a look.</Text>
        </Group>
        <Group x={24} y={340} opacity={rise(frame, 96, 8)}>
          <Text style={mono(18, C.green, 700)}>Resolved by reviewer</Text>
        </Group>
      </Group>
    </Group>
  );
}
