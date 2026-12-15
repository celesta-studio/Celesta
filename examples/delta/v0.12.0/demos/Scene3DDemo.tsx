import { Group, Rect, Scene3D, Text } from '@celesta.studio/react';
import { Vrm } from '@celesta-plugin/vrm';
import { AVATAR } from '../cast';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { FPS } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, mono, rise } from './common';

// SCENE3D: a second space, inside the slab. Three members stand at three
// positions; one camera goes around them, so the nearer one covers the
// farther, whichever that is on this frame.

const ARMS = { leftUpperArm: { roll: [{ frame: 0, value: -66 }] }, rightUpperArm: { roll: [{ frame: 0, value: 66 }] } };
const MEMBERS: readonly (readonly [number, number, number])[] = [[-0.55, 0, 0.25], [0, 0, -0.35], [0.55, 0, 0.25]];
const VIEW = { x: 470, width: STAGE.width - 470, height: STAGE.height - 45 };

export function Scene3DDemo({ frame }: DemoProps) {
  const P = useP();
  const angle = -0.9 + (frame / FPS) * 0.48;
  const position: [number, number, number] = [3.3 * Math.sin(angle), 1.15, 3.3 * Math.cos(angle)];
  const lines: readonly (readonly [string, string])[] = [
    ['<Scene3D', P.second],
    [`  camera={{ position: [${position.map((v) => v.toFixed(1)).join(', ')}],`, P.main],
    ['            target: [0, 0.7, 0] }}', P.grey],
    ['  lights={{ directional: [key, rim] }}>', P.grey],
    ...MEMBERS.map(([x, , z]) => [`  <Vrm position={[${x}, 0, ${z}]} />`, P.second] as const),
    ['</Scene3D>', P.second],
  ];
  return (
    <Group>
      <TitleBand title="space.tsx" right="3 members · 1 camera" />
      <Group x={28} y={78}>
        {lines.map(([line, color], i) => (
          <Text key={i} y={i * 36} opacity={rise(frame, 6 + i * 3)} style={mono(18, color)}>{line}</Text>
        ))}
        <Text y={8 * 36 + 34} opacity={rise(frame, 34)} style={mono(16, P.dim)}>Up to 16 members. Metres, +Y up.</Text>
        <Text y={8 * 36 + 60} opacity={rise(frame, 38)} style={mono(16, P.dim)}>The nearer covers the farther.</Text>
      </Group>
      <Group x={VIEW.x} y={45} clip={{ width: VIEW.width, height: VIEW.height }}>
        <Rect width={VIEW.width} height={VIEW.height} fill={P.ground} />
        <Scene3D width={VIEW.width} height={VIEW.height} camera={{ position, target: [0, 0.7, 0], fov: 30 }}
          lights={{ directional: [{ direction: [-0.4, -0.6, -0.7] }, { direction: [0.6, -0.1, 0.8], color: P.main, intensity: 1.4 }], ambient: '#3c3f4a' }}>
          {MEMBERS.map((member, i) => (
            <Vrm key={i} src={AVATAR} position={[...member]} tracks={ARMS} expressions={{ happy: i === 1 ? 0.8 : 0.3 }} />
          ))}
        </Scene3D>
      </Group>
      <Rect x={VIEW.x} y={45} width={1} height={VIEW.height} fill={P.line} />
    </Group>
  );
}
