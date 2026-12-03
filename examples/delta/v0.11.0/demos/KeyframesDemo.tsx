import { Easings, Group, Rect, Text, keyframes } from '@celesta.studio/react';
import { Path } from '@celesta.studio/shapes';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { FPS } from '../timeline';
import type { DemoProps } from './common';
import { mono } from './common';

// KEYFRAMES: a camera frame over a field, placed by one keyframes() call:
// it holds and drifts, whips to the next key, drifts again, and settles
// with an overshoot. The track under it shows the keys and the playhead.
const KEYS = [
  { frame: 10, value: { x: 190, y: 330, zoom: 1 }, drift: { x: 26, zoom: { log: 0.16 } } },
  { frame: 40, value: { x: 190, y: 330, zoom: 1 } },
  { frame: 52, value: { x: 520, y: 170, zoom: 1.5 }, easing: Easings.whip, drift: { y: 22, zoom: { log: -0.12 } } },
  { frame: 80, value: { x: 520, y: 170, zoom: 1.5 } },
  { frame: 98, value: { x: 800, y: 330, zoom: 0.9 }, easing: Easings.back(2.2).easeOut },
];
const NOTES = ['hold + drift', '', 'whip', '', 'back(2.2)'];
const TRACK = { x: 60, y: 548, width: 880 };
const at = (f: number) => keyframes(f, KEYS, { fps: FPS });

export function KeyframesDemo({ frame }: DemoProps) {
  const P = useP();
  const cam = at(frame);
  const trail = Array.from({ length: 8 }, (_, i) => at(Math.max(0, frame - (i + 1) * 2)));
  const w = 240 * cam.zoom;
  const h = 150 * cam.zoom;
  const tx = (f: number) => TRACK.x + (f / 120) * TRACK.width;
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />
      {Array.from({ length: 9 }, (_, i) => <Rect key={i} x={100 + i * 100} y={40} width={1} height={440} fill={P.line} />)}
      {Array.from({ length: 4 }, (_, i) => <Rect key={i} x={40} y={80 + i * 110} width={920} height={1} fill={P.line} />)}
      <Path points={KEYS.map((k) => [k.value.x, k.value.y] as [number, number])} stroke={P.dim} strokeWidth={2} dash={[6, 8]} />
      {trail.map((t, i) => (
        <Rect key={i} x={t.x - 120 * t.zoom} y={t.y - 75 * t.zoom} width={240 * t.zoom} height={150 * t.zoom}
          stroke={P.main} strokeWidth={2} opacity={0.32 * (1 - i / 8)} />
      ))}
      <Rect x={cam.x - w / 2} y={cam.y - h / 2} width={w} height={h} fill={P.tint} stroke={P.main} strokeWidth={4} />
      <Rect x={cam.x - 5} y={cam.y - 5} width={10} height={10} fill={P.main} />
      <Text x={40} y={500} style={mono(19, P.grey)}>
        {`x ${cam.x.toFixed(0).padStart(3)}   y ${cam.y.toFixed(0).padStart(3)}   zoom ${cam.zoom.toFixed(2)}`}
      </Text>
      <Rect x={TRACK.x} y={TRACK.y + 12} width={TRACK.width} height={2} fill={P.line} />
      {KEYS.map((k, i) => (
        <Group key={i} x={tx(k.frame)} y={TRACK.y + 13}>
          <Path points={[[0, -10], [10, 0], [0, 10], [-10, 0]]} closed fill={frame >= k.frame ? P.main : P.ground} stroke={P.main} strokeWidth={2} />
          {NOTES[i] ? <Text y={22} anchorX={0.5} style={mono(16, frame >= k.frame ? P.second : P.dim)}>{NOTES[i]}</Text> : null}
        </Group>
      ))}
      <Rect x={tx(Math.min(frame, 119)) - 1} y={TRACK.y - 6} width={2} height={38} fill={P.second} />
    </Group>
  );
}
