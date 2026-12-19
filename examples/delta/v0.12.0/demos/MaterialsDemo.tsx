import { Group, Rect, Text } from '@celesta.studio/react';
import { Circle, Line } from '@celesta.studio/shapes';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { BEAT, FPS, frames } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, mono, rise } from './common';

// MATERIALS: what a plugin's scene material can now read, drawn as a mesh.
// The lattice is moved the way a deformer moves vertices (each vertex by a
// function of its own), a dot's size is one of its attribute streams, and
// the rows on the right name the four additions. This is a drawing of the
// idea, not a scene material: those are WGSL inside a media plugin.

const COLS = 9;
const ROWS = 6;
const CELL = 56;

export function MaterialsDemo({ frame }: DemoProps) {
  const P = useP();
  const t = frame / FPS;
  const amount = rise(frame, BEAT, frames(20));
  const vertex = (i: number, j: number): readonly [number, number, number] => {
    const twist = Math.sin(t * 2.2 + j * 0.7) * 16 * amount;
    const lift = Math.cos(t * 1.7 + i * 0.6) * 12 * amount;
    const stream = 0.5 + 0.5 * Math.sin(t * 3 + i * 0.8 + j * 0.5);
    return [i * CELL + twist, j * CELL + lift, stream];
  };
  const grid = Array.from({ length: ROWS }, (_, j) => Array.from({ length: COLS }, (_, i) => vertex(i, j)));
  const rows: readonly (readonly [string, string, number])[] = [
    ['attributes', 'six streams of vec4, a vertex', 997],
    ['morphs', 'offsets for uv and streams', 998],
    ['deformers', 'fn deform(vertex) -> Deformed', 999],
    ['varyings', 'fragment.varyings[k]', 1002],
  ];
  const streams = Math.min(6, Math.floor(frame / frames(8)));
  return (
    <Group>
      <TitleBand title="scene material" right="WGSL · media plugin" />
      <Group x={40} y={104}>
        {grid.flatMap((row, j) => row.flatMap(([x, y], i) => [
          i + 1 < COLS ? <Line key={`h${i}-${j}`} x1={x} y1={y} x2={row[i + 1][0]} y2={row[i + 1][1]} stroke={P.line} strokeWidth={2} /> : null,
          j + 1 < ROWS ? <Line key={`v${i}-${j}`} x1={x} y1={y} x2={grid[j + 1][i][0]} y2={grid[j + 1][i][1]} stroke={P.line} strokeWidth={2} /> : null,
          i + 1 < COLS && j + 1 < ROWS ? <Line key={`d${i}-${j}`} x1={x} y1={y} x2={grid[j + 1][i + 1][0]} y2={grid[j + 1][i + 1][1]} stroke={P.raised} strokeWidth={2} /> : null,
        ]))}
        {grid.flatMap((row, j) => row.map(([x, y, stream], i) => (
          <Circle key={`${i}-${j}`} x={x} y={y} anchorX={0.5} anchorY={0.5} radius={3 + 6 * stream} fill={P.main} opacity={0.45 + 0.55 * stream} />
        )))}
      </Group>
      <Group x={560} y={84}>
        {rows.map(([name, what, pull], i) => (
          <Group key={name} y={i * 92} opacity={rise(frame, frames(8 + i * 7))}>
            <Rect width={4} height={62} fill={P.main} />
            <Text x={20} style={mono(22, P.second, 700)}>{name}</Text>
            <Text x={STAGE.width - 560 - 32} anchorX={1} y={4} style={mono(16, P.dim)}>{`#${pull}`}</Text>
            <Text x={20} y={34} style={mono(17, P.grey)}>{what}</Text>
          </Group>
        ))}
        <Group y={4 * 92 + 4}>
          {Array.from({ length: 6 }, (_, i) => (
            <Rect key={i} x={i * 44} width={36} height={14} fill={i < streams ? P.main : P.line} />
          ))}
          <Text x={6 * 44 + 10} y={7} anchorY={0.5} style={mono(15, P.dim)}>{`${streams} / 6 streams`}</Text>
        </Group>
      </Group>
    </Group>
  );
}
