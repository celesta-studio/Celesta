import assert from 'node:assert/strict';
import * as React from 'react';
import type { ReactElement } from 'react';

import { Composition, Theme } from '@celesta.studio/react';
import type { Layer, LayerContent, Paint, ThemeValues } from '@celesta.studio/react';
import { mount } from '@celesta.studio/react/internal';

const h = React.createElement;

export function render(element: ReactElement, { width = 1920, height = 1080, theme }: { width?: number; height?: number; theme?: ThemeValues } = {}) {
  const composition = mount(() => h(Composition, { width, height, fps: 30, durationInFrames: 300 },
    theme ? h(Theme, theme, element) : element));
  return (frame = 0): Layer[] => composition.renderAt({ value: frame, timescale: 30 }, null).scene.layers;
}

/** A layer whose content is of type `T`. */
export type LayerOf<T extends LayerContent['type']> = Layer & { content: Extract<LayerContent, { type: T }> };

/** `layer`, checked to have content of `type`. */
export function layerOf<T extends LayerContent['type']>(layer: Layer | undefined, type: T): LayerOf<T> {
  assert.ok(layer, `a ${type} layer`);
  assert.equal(layer.content.type, type);
  return layer as LayerOf<T>;
}

/** The color of a solid paint. */
export function colorOf(paint: Paint | null | undefined): string {
  assert.ok(paint && paint.type === 'solid', 'a solid paint');
  return paint.color;
}

export const isLayer = <T extends LayerContent['type']>(type: T) =>
  (layer: Layer): layer is LayerOf<T> => layer.content.type === type;

export function contentOf<T extends LayerContent['type']>(layer: Layer | undefined, type: T) {
  return layerOf(layer, type).content;
}
