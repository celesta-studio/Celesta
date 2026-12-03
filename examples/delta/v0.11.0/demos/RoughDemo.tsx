import { Easings, Group, Rect, ScenePlaceholder, Sequence, Text, interpolate, keyframes, useVideoConfig } from '@celesta.studio/react';
import { Circle } from '@celesta.studio/shapes';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { FPS } from '../timeline';
import type { DemoProps } from './common';
import { display, mono, rise } from './common';

// ROUGH CUT: one scene of a list, first as the card <Scenes> draws for
// `status: 'rough'` (the real <ScenePlaceholder>, fitted to the stage), then
// as the scene itself once the status is dropped.
const BUILT = 62;
const LENGTH = 120;

/** The scene the card stands for: a card that slides in. */
function Card({ frame }: { frame: number }) {
  const P = useP();
  const at = keyframes(frame, [
    { frame: 0, value: { x: 1100, turn: 8 } },
    { frame: 16, value: { x: 300, turn: 0 }, easing: Easings.back(2.4).easeOut },
    { frame: 60, value: { x: 300, turn: 0 }, drift: { x: -14 } },
  ], { fps: FPS });
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.ground} />
      <Group x={at.x} y={150} rotation={at.turn}>
        <Rect width={400} height={300} fill={P.main} />
        <Circle x={40} y={40} radius={46} fill={P.ground} />
        <Rect x={40} y={170} width={260} height={18} fill={P.ground} />
        <Rect x={40} y={206} width={180} height={18} fill={P.ground} />
      </Group>
      <Text x={60} y={500} opacity={rise(frame, 10, 12)} style={display(92, P.second)}>THE CARD</Text>
    </Group>
  );
}

export function RoughDemo({ frame }: DemoProps) {
  const P = useP();
  const { width, height } = useVideoConfig();
  // The placeholder is sized from the composition: fit the whole card in the stage.
  const k = Math.min(STAGE.width / width, STAGE.height / height);
  const left = (STAGE.width - width * k) / 2;
  const top = (STAGE.height - height * k) / 2;
  const built = frame >= BUILT;
  const flash = interpolate(frame, [BUILT, BUILT + 14], [1, 0], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill="#17191d" />
      {built ? <Card frame={frame - BUILT} /> : (
        <Group x={left} y={top} scale={k}>
          <Sequence durationInFrames={LENGTH}>
            <ScenePlaceholder name="The card" desc="A card slides in from the right." index={1} count={4} durationInFrames={LENGTH} />
          </Sequence>
        </Group>
      )}
      {flash > 0 ? <Rect width={STAGE.width} height={STAGE.height} stroke={P.main} strokeWidth={8} opacity={flash} /> : null}
      <Group x={24} y={STAGE.height - 58}>
        <Rect width={built ? 250 : 268} height={38} fill={P.ground} stroke={built ? P.main : P.line} strokeWidth={2} />
        <Text x={14} y={19} anchorY={0.5} style={mono(18, built ? P.main : P.grey, 700)}>{built ? "status: 'final'" : "status: 'rough'"}</Text>
      </Group>
    </Group>
  );
}
