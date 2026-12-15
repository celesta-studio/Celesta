import { Group, Rect, Scene3D, Text } from '@celesta.studio/react';
import { Vrm } from '@celesta-plugin/vrm';
import { AVATAR } from '../cast';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { BAR, FPS } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, mono, rise } from './common';

// SHADOWS: two members and one light that goes from side to side. For the
// first bar `shadows` is off; from the second it is on, and the one nearer
// the light shadows the other.

const ARMS = { leftUpperArm: { roll: [{ frame: 0, value: -62 }] }, rightUpperArm: { roll: [{ frame: 0, value: 62 }] } };
const VIEW = { x: 0, width: 700, height: STAGE.height - 45 };

export function ShadowsDemo({ frame }: DemoProps) {
  const P = useP();
  const on = frame >= BAR;
  // The light comes from one side, low, and crosses to the other: whoever is nearer it shadows the other.
  const swing = Math.sin((frame / FPS) * 1.3 + 0.6);
  const direction: [number, number, number] = [-0.95 * swing, -0.28, -0.42];
  const rows: readonly (readonly [string, string, string])[] = [
    ['shadows', on ? 'true' : 'false', on ? P.main : P.dim],
    ['light', `[${direction.map((v) => v.toFixed(2)).join(', ')}]`, P.second],
    ['map', on ? '2048 px, from the main light' : 'not drawn', on ? P.second : P.dim],
    ['casters', '2', P.second],
  ];
  return (
    <Group>
      <TitleBand title="<Scene3D shadows>" right={on ? 'on' : 'off'} />
      <Group y={45} clip={{ width: VIEW.width, height: VIEW.height }}>
        <Rect width={VIEW.width} height={VIEW.height} fill={P.ground} />
        <Scene3D width={VIEW.width} height={VIEW.height} camera={{ position: [0.3, 1.0, 2.5], target: [0.05, 0.78, 0], fov: 30 }}
          lights={{ directional: [{ direction, intensity: 1.2 }], ambient: '#5a5d68' }} shadows={on}>
          <Vrm src={AVATAR} position={[-0.24, 0, 0.12]} rotation={[0, 20, 0]} tracks={ARMS} expressions={{ relaxed: 0.6 }} />
          <Vrm src={AVATAR} position={[0.24, 0, -0.06]} rotation={[0, -16, 0]} tracks={ARMS} expressions={{ happy: 0.6 }} />
        </Scene3D>
      </Group>
      <Rect x={VIEW.width} y={45} width={1} height={VIEW.height} fill={P.line} />
      <Group x={VIEW.width + 28} y={84}>
        {rows.map(([key, value, color], i) => (
          <Group key={key} y={i * 76} opacity={rise(frame, 6 + i * 4)}>
            <Text style={mono(16, P.dim)}>{key}</Text>
            <Text y={26} style={mono(20, color, 700)}>{value}</Text>
          </Group>
        ))}
        <Rect y={4 * 76 + 8} width={STAGE.width - VIEW.width - 56} height={1} fill={P.line} />
        <Text y={4 * 76 + 26} opacity={rise(frame, 30)} style={mono(15, P.dim)}>Materials that receive</Text>
        <Text y={4 * 76 + 48} opacity={rise(frame, 30)} style={mono(15, P.dim)}>read the map.</Text>
      </Group>
    </Group>
  );
}
