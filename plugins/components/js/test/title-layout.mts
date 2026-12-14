import * as React from 'react';
import type { ReactElement } from 'react';

import { Composition } from '@celesta.studio/react';
import type { Layer, LayerContent, TextMetrics } from '@celesta.studio/react';
import type { MeasureTextRequest, MountedComposition } from '@celesta.studio/react/internal';

const h = React.createElement;

// Every character is `fontSize` wide; lines break at `\n` and wrap at maxWidth.
export function measure({ text, style, maxWidth }: Pick<MeasureTextRequest, 'text' | 'style' | 'maxWidth'>): TextMetrics {
  const size = style.fontSize ?? 10;
  const per = maxWidth === undefined ? Infinity : Math.max(1, Math.floor(maxWidth / size));
  const lines = text === '' ? [] : text.split('\n').flatMap((line) => {
    const chars = Array.from(line);
    const out: string[] = [];
    for (let i = 0; i < Math.max(1, chars.length); i += per) out.push(chars.slice(i, i + per).join(''));
    return out;
  });
  const lineHeight = style.lineHeight ?? size * 1.25;
  return {
    width: Math.max(0, ...lines.map((line) => Array.from(line).length * size)),
    height: lines.length * lineHeight,
    ascent: size,
    descent: size * 0.25,
    lineHeight,
    capHeight: size * 0.7,
    xHeight: size * 0.5,
    lines: lines.length,
    glyphs: [],
    lineStarts: [0],
  };
}

export const at = (composition: MountedComposition, frame: number) => composition.renderAt({ value: frame, timescale: 30 }, null);
export const root = (child: ReactElement, { width = 1920, height = 1080, durationInFrames = 90 } = {}) => () =>
  h(Composition, { width, height, fps: 30, durationInFrames }, child);

/** A leaf layer's content, with where it ends up and its opacity (over any `x` of its own). */
type Placed<C> = C extends unknown ? Omit<C, 'x' | 'y' | 'opacity'> & { x: number; y: number; opacity: number } : never;
type Leaf = Placed<Exclude<LayerContent, { type: 'group' }>>;
export type LeafOf<T extends Leaf['type']> = Extract<Leaf, { type: T }>;

export const is = <T extends Leaf['type']>(type: T) => (leaf: Leaf): leaf is LeafOf<T> => leaf.type === type;

// Every text and rect layer with its position summed through its groups.
export function leaves(layers: Layer[], x = 0, y = 0, opacity = 1, out: Leaf[] = []): Leaf[] {
  for (const layer of layers) {
    const lx = x + layer.transform.position.x;
    const ly = y + layer.transform.position.y;
    const lo = opacity * layer.opacity;
    if (layer.content.type === 'group') leaves(layer.content.layers, lx, ly, lo, out);
    else out.push({ ...layer.content, x: lx, y: ly, opacity: lo });
  }
  return out;
}
