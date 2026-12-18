import assert from 'node:assert/strict';
import * as React from 'react';
import { beforeEach, test, vi } from 'vitest';

import type * as PackedRectsModule from '../src/packed-rects.js';
import type { Layer, Scene } from '../src/scene.js';

const h = React.createElement;

const recordedDirectIds: string[] = [];
const prePackLayerCounts = new Map<string, number>();

vi.mock('../src/packed-rects.js', async (importOriginal) => {
  const actual = await importOriginal<typeof PackedRectsModule>();
  return {
    ...actual,
    appendRect(chunks: PackedRectsModule.RectChunks, layers: Layer[], rect: PackedRectsModule.PackedRect) {
      recordedDirectIds.push(rect[0]);
      actual.appendRect(chunks, layers, rect);
    },
    packRects(scene: Scene, chunks?: PackedRectsModule.RectChunks) {
      const recordCounts = (layers: readonly Layer[]) => {
        for (const layer of layers) {
          if (layer.content.type === 'group') {
            prePackLayerCounts.set(layer.id, layer.content.layers.length);
            recordCounts(layer.content.layers);
          }
        }
      };
      if (chunks) recordCounts(scene.layers);
      return actual.packRects(scene, chunks);
    },
  };
});

import { Composition, FreezeFrame, Group, Rect, Sequence, Static } from '../src/index.js';
import { packRects } from '../src/packed-rects.js';
import { mount } from '../src/render.js';

beforeEach(() => {
  recordedDirectIds.length = 0;
  prePackLayerCounts.clear();
});

const simpleRects = (count: number, prefix?: string) => Array.from({ length: count }, (_, i) =>
  h(Rect, {
    key: i,
    ...(prefix !== undefined ? { id: `${prefix}${i}` } : {}),
    x: i,
    y: -i,
    anchorX: 0.5,
    anchorY: 0.5,
    width: 5,
    height: 6,
    fill: '#abcdef',
    cornerRadius: i % 2,
  }));

test('directly packs simple rects inside Sequence and FreezeFrame with parity', () => {
  const Root = () => h(Composition, { width: 64, height: 64, fps: 30, durationInFrames: 30 },
    h(Sequence, { id: 'seq', from: 0, durationInFrames: 30, lang: 'ja' },
      simpleRects(32, 'seq-'),
      h(Sequence, { id: 'nested-seq', from: 0, durationInFrames: 30 },
        simpleRects(32, 'nseq-'),
      ),
      h(FreezeFrame, { id: 'seq-freeze', frame: 5 },
        simpleRects(32, 'sf-'),
      ),
      h(Sequence, { id: 'short-seq', from: 0, durationInFrames: 30 },
        simpleRects(3, 'short-'),
      ),
    ),
    h(FreezeFrame, { id: 'ff', frame: 10 },
      simpleRects(32, 'ff-'),
      simpleRects(32),
      h(FreezeFrame, { id: 'inner-ff', frame: 2 },
        simpleRects(32, 'iff-'),
      ),
      h(Sequence, { id: 'ff-seq', from: 0, durationInFrames: 30 },
        simpleRects(32, 'ffs-'),
      ),
    ),
  );

  const film = mount(Root);
  try {
    const time = { value: 10, timescale: 30 };
    const compact = film.renderAt(time, null, { compact: true });
    recordedDirectIds.length = 0;
    prePackLayerCounts.clear();

    const packed = film.renderAt(time, null, { compact: true, packedRects: true });

    // Every pure-rect Sequence/FreezeFrame group had 0 intermediate Layer objects before packRects.
    assert.equal(prePackLayerCounts.get('nested-seq'), 0);
    assert.equal(prePackLayerCounts.get('seq-freeze'), 0);
    assert.equal(prePackLayerCounts.get('short-seq'), 0);
    assert.equal(prePackLayerCounts.get('ff/inner-ff'), 0);
    assert.equal(prePackLayerCounts.get('ff/ff-seq'), 0);

    // Direct packing ran for every rect in Sequence and FreezeFrame (7 * 32 + 3 = 227).
    assert.equal(recordedDirectIds.length, 32 * 7 + 3);
    assert.ok(recordedDirectIds.includes('seq-0'));
    assert.ok(recordedDirectIds.includes('nseq-0'));
    assert.ok(recordedDirectIds.includes('seq-freeze/sf-0'));
    assert.ok(recordedDirectIds.includes('short-0'));
    assert.ok(recordedDirectIds.includes('ff/ff-0'));
    assert.ok(recordedDirectIds.includes('ff/inner-ff/iff-0'));
    assert.ok(recordedDirectIds.includes('ff/ffs-0'));

    // Exact parity with packing the full compact scene (as serialized over the wire).
    assert.deepEqual(
      JSON.parse(JSON.stringify(packed)),
      JSON.parse(JSON.stringify({ ...compact, ...packRects(compact.scene) })),
    );
    assert.equal(packed.rectRuns?.length, 6);
  } finally {
    film.dispose();
  }
});

test('keeps direct packing off inside Mask and Static even with Sequence or FreezeFrame', () => {
  const Root = () => h(Composition, { width: 64, height: 64, fps: 30, durationInFrames: 30 },
    h(Group, {
      id: 'masked',
      mask: h(Sequence, { id: 'mask-seq', from: 0, durationInFrames: 30 },
        simpleRects(32, 'mseq-'),
        h(FreezeFrame, { id: 'mask-ff', frame: 0 }, simpleRects(32, 'mff-')),
      ),
    },
      h(Sequence, { id: 'seq-with-static', from: 0, durationInFrames: 30 },
        h(Static, null, simpleRects(32, 'sstatic-')),
      ),
      h(FreezeFrame, { id: 'ff-with-static', frame: 0 },
        h(Static, null, simpleRects(32, 'fstatic-')),
      ),
    ),
  );

  const compactFilm = mount(Root);
  const packedFilm = mount(Root);
  try {
    const time = { value: 0, timescale: 30 };
    const options = { compact: true, statics: { decoded: 0 } };
    const compact = compactFilm.renderAt(time, null, options);
    recordedDirectIds.length = 0;

    const packed = packedFilm.renderAt(time, null, { ...options, packedRects: true });

    assert.deepEqual(recordedDirectIds, []);
    assert.deepEqual(packed, { ...compact, ...packRects(compact.scene) });
  } finally {
    compactFilm.dispose();
    packedFilm.dispose();
  }
});
