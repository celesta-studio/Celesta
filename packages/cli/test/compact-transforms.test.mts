// Exercises the built CLI (bin/ loads dist/cli.js): run `pnpm run
// build:runtime` (repository root) first.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'vitest';

import type { Layer } from '@celesta.studio/react';
import type { FrameMessage, FrameRequest } from '../src/cli.js';
import { packRects } from '@celesta.studio/react/internal';
import { contentOf } from './layer-content.mjs';

const cli = fileURLToPath(new URL('../bin/celesta-react-render.js', import.meta.url));

test('packs only long runs of simple compact rects, retaining intervening layers', () => {
  const layers = render({ time: { value: 0, timescale: 1 }, compactTransforms: true });
  const rects = Array.from({ length: 32 }, (_, i) => ({
    id: `円${i}`, transform: { position: { x: i, y: -i } },
    content: { type: 'rect' as const, width: 8, height: 9, cornerRadius: 1, fill: { type: 'solid' as const, color: '#abcdef' } },
  })) as Layer[];
  const scene = {
    width: 64, height: 64, time: { value: 0, timescale: 1 },
    frameRate: { numerator: 30, denominator: 1 },
    layers: [layers[0], ...rects, layers[1], ...rects.slice(1)],
  };
  const packed = packRects(scene);
  assert.equal(scene.layers.length, 65);
  assert.deepEqual(packed.scene.layers, [layers[0], layers[1], ...rects.slice(1)]);
  assert.deepEqual(packed.rectRuns, [[[], 1, rects.map(({ id }, i) => [id, i, -i, 8, 9, 1, '#abcdef'])]]);
});

function render(request: FrameRequest): Layer[] {
  return renderFrame(request, `
    import { Composition, Group, Rect } from '@celesta.studio/react';
    export default function Film() {
      return <Composition width={64} height={64} fps={30} durationInFrames={1}>
        <Rect id="plain" width={4} height={4} fill="#ffffff" />
        <Rect id="faded" width={4} height={4} opacity={0.5} cornerRadius={2} />
        <Group id="group" x={3} rotation={10} anchorX={0.5} anchorY={0.5}>
          <Rect id="centred" x={1} y={2} scale={2} anchorX={0.5} anchorY={0.5} width={4} height={4} />
        </Group>
        <Group id="masked" mask={<Rect id="matte" x={5} y={6} width={1} height={1} fill="#ffffff" />}>
          <Rect id="child" width={1} height={1} fill="#ff0000" />
        </Group>
      </Composition>;
    }
  `).scene.layers;
}

function renderFrame(request: FrameRequest, source: string): FrameMessage {
  const dir = mkdtempSync(join(tmpdir(), 'celesta-compact-'));
  const entry = join(dir, 'entry.tsx');
  writeFileSync(entry, source);
  try {
    const result = spawnSync(process.execPath, [cli, entry], {
      input: `${JSON.stringify(request)}\n`,
      encoding: 'utf8',
    });
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout.trim().split('\n')[1]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test('packed video walk matches packing the full compact scene, including masks, statics, Sequence, and FreezeFrame', () => {
  const source = `
    import { Composition, FreezeFrame, Group, Rect, Sequence, Static } from '@celesta.studio/react';
    import { createElement } from 'react';
    const rects = (count, prefix) => Array.from({ length: count }, (_, i) =>
      <Rect key={i} id={prefix + i} x={i} y={-i} anchorX={0.5} anchorY={0.5}
        width={5} height={6} fill="#abcdef" cornerRadius={i % 2} />);
    const raw = createElement('rawLayers', { layers: [{ id: 'raw', transform: {},
      content: { type: 'rect', width: 9, height: 10, fill: { type: 'solid', color: '#ffccaa' } } }] });
    export default function Film() {
      return <Composition width={64} height={64} fps={30} durationInFrames={10}>
        {rects(32, 'root')}
        <Group mask={rects(32, 'mask')}>
          {rects(16, 'first')}
          {raw}
          {rects(15, 'last')}
          <Rect id="scaled" width={8} height={9} fill="#000000" anchorX={0.5} anchorY={0.5} scale={2} />
          {rects(2, 'short')}
          <Group>{rects(32, 'nested')}</Group>
        </Group>
        <Sequence from={0} durationInFrames={10}>
          {rects(32, 'seq')}
        </Sequence>
        <FreezeFrame id="ff" frame={0}>
          {rects(32, 'ff')}
        </FreezeFrame>
        <Static>{rects(32, 'static')}</Static>
      </Composition>;
    }
  `;
  const request = { time: { value: 0, timescale: 1 }, compactTransforms: true, statics: { decoded: 0 } };
  const frame = renderFrame(request, source);
  const packed = renderFrame({ ...request, packedRects: true }, source);
  assert.deepEqual(packed, { ...frame, ...packRects(frame.scene) });
  assert.deepEqual(packed.rectRuns?.map(([path, start, rows]) => [path, start, rows.length]), [
    [[], 0, 32], [[0], 0, 32], [[0, 3], 0, 32], [[1], 0, 32], [[2], 0, 32],
  ]);
});

test('packed video walk leaves an empty scene unchanged and requires compact transforms', () => {
  const request = { time: { value: 0, timescale: 1 }, packedRects: true };
  const [plain] = render(request);
  assert.equal(plain.opacity, 1);
  const empty = renderFrame({ ...request, compactTransforms: true }, `
    import { Composition } from '@celesta.studio/react';
    export default () => <Composition width={64} height={64} fps={30} durationInFrames={1} />;
  `);
  assert.deepEqual(empty.scene.layers, []);
  assert.equal(empty.rectRuns, undefined);
});

test('compactTransforms leaves out transform fields equal to the Rust defaults', () => {
  const [plain, , group] = render({ time: { value: 0, timescale: 1 }, compactTransforms: true });
  // React's default anchor is the top-left corner, Rust's is the centre.
  assert.deepEqual(plain.transform, { anchor: { x: 0, y: 0 } });
  assert.deepEqual(group.transform, { position: { x: 3, y: 0 }, rotation: 10 });
  assert.deepEqual(contentOf(group, 'group').layers[0].transform, {
    position: { x: 1, y: 2 },
    scale: { x: 2, y: 2 },
  });
});

test('frames requested without compactTransforms keep every transform field', () => {
  const [plain] = render({ time: { value: 0, timescale: 1 } });
  assert.deepEqual(plain.transform, {
    position: { x: 0, y: 0 },
    scale: { x: 1, y: 1 },
    rotation: 0,
    anchor: { x: 0, y: 0 },
    origin: { x: 0, y: 0 },
    skew: { x: 0, y: 0 },
    rotationX: 0,
    rotationY: 0,
    backfaceVisibility: 'visible',
  });
});

test('compactTransforms also leaves out full opacity and square corners', () => {
  const [plain, faded] = render({ time: { value: 0, timescale: 1 }, compactTransforms: true });
  assert.equal('opacity' in plain, false);
  assert.equal('cornerRadius' in plain.content, false);
  assert.equal(faded.opacity, 0.5);
  assert.equal(contentOf(faded, 'rect').cornerRadius, 2);
});

test('compactTransforms reaches the layers of a mask', () => {
  const [, , , masked] = render({ time: { value: 0, timescale: 1 }, compactTransforms: true });
  // React's default anchor is the top-left corner, Rust's is the centre.
  const { layers, mask } = contentOf(masked, 'group');
  assert.deepEqual(layers[0].transform, { anchor: { x: 0, y: 0 } });
  assert.deepEqual(mask?.layers[0].transform, {
    position: { x: 5, y: 6 },
    anchor: { x: 0, y: 0 },
  });
});

test('frames requested without compactTransforms keep opacity and corner radius', () => {
  const [plain] = render({ time: { value: 0, timescale: 1 } });
  assert.equal(plain.opacity, 1);
  assert.equal(contentOf(plain, 'rect').cornerRadius, 0);
});
