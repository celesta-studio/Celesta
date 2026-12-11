// 99,000 opaque circles that overlap heavily: the fill-rate side of the
// Instances benchmark (docs/performance/instances-overdraw.md). The circles
// are laid out in a 1000x1000 square and stretched over a 4K frame, so each
// covers about 169x95 pixels: a frame shades about 1.3 billion pixels, the
// whole frame about 155 times over. Export two seconds with
// `celesta-exporter --react crates/react-bridge/examples/instances-overdraw.tsx
// out.mp4 --to 2`.
import { Composition, Instances, useCurrentFrame } from '@celesta.studio/react';

const N = 99_000;
const DIAMETER = 44;
const COLORS = [
  [0xff, 0x3d, 0x7f],
  [0x3d, 0xa5, 0xff],
  [0x7b, 0x5c, 0xff],
  [0x00, 0xe0, 0xb8],
  [0xff, 0xc8, 0x3d],
];
const xs = new Float32Array(N);
const ys = new Float32Array(N);
const colors = new Uint8Array(N * 4);
for (let i = 0; i < N; i++) {
  const [r, g, b] = COLORS[i % COLORS.length];
  colors.set([r, g, b, 255], i * 4);
}

function Field() {
  const t = useCurrentFrame() / 30;
  for (let i = 0; i < N; i++) {
    // A golden-angle disc that fills the square, each circle drifting on a
    // small orbit of its own.
    const a = i * 2.399963 + t * 0.2;
    const r = Math.sqrt((i + 0.5) / N) * 700;
    const wobble = i * 0.37 + t * 2;
    xs[i] = Math.min(1000, Math.max(0, 500 + Math.cos(a) * r + Math.cos(wobble) * 6));
    ys[i] = Math.min(1000, Math.max(0, 500 + Math.sin(a) * r + Math.sin(wobble) * 6));
  }
  return (
    <Instances
      count={N}
      shape="circle"
      x={xs}
      y={ys}
      width={DIAMETER}
      height={DIAMETER}
      color={colors}
      scaleX={3.84}
      scaleY={2.16}
    />
  );
}

export default function Film() {
  return (
    <Composition width={3840} height={2160} fps={30} durationInFrames={300}>
      <Field />
    </Composition>
  );
}
