import { Composition, Group, Rect, useCurrentFrame } from '@celesta.studio/react';

const N = 99_000;
const DIAMETER = 44;
const COLORS = ['#ff3d7f', '#3da5ff', '#7b5cff', '#00e0b8', '#ffc83d'];

function Field() {
  const t = useCurrentFrame() / 30;
  const circles = [];
  for (let i = 0; i < N; i++) {
    const a = i * 2.399963 + t * 0.2;
    const r = Math.sqrt((i + 0.5) / N) * 700;
    const wobble = i * 0.37 + t * 2;
    const x = Math.fround(Math.min(1000, Math.max(0, 500 + Math.cos(a) * r + Math.cos(wobble) * 6)));
    const y = Math.fround(Math.min(1000, Math.max(0, 500 + Math.sin(a) * r + Math.sin(wobble) * 6)));
    circles.push(<Rect key={i} x={x} y={y} width={DIAMETER} height={DIAMETER}
      anchorX={0.5} anchorY={0.5} cornerRadius={DIAMETER / 2} fill={COLORS[i % COLORS.length]} />);
  }
  return <Group scaleX={3.84} scaleY={2.16}>{circles}</Group>;
}

export default function Film() {
  return <Composition width={3840} height={2160} fps={30} durationInFrames={300}>
    <Field />
  </Composition>;
}
