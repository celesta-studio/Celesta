import type { Layer, Scene } from '@celesta.studio/react';

type Rect = [id: string, x: number, y: number, width: number, height: number, radius: number, color: string];
type Run = [groupPath: number[], start: number, rects: Rect[]];

function simpleRect(layer: Layer): Rect | undefined {
  const { id, content, transform, opacity, effects, blendMode } = layer;
  if (typeof id !== 'string' || content.type !== 'rect' || content.stroke !== undefined
    || opacity !== undefined || effects !== undefined || blendMode !== undefined
    || content.fill?.type !== 'solid' || typeof content.fill.color !== 'string'
    || 'toJSON' in content.fill || 'toJSON' in content || 'toJSON' in layer || 'toJSON' in transform
    || Object.keys(content.fill).length !== 2
    || Object.keys(content).length !== (content.cornerRadius === undefined ? 4 : 5)
    || Object.keys(layer).length !== 3) return;
  const { position } = transform;
  if (Object.keys(transform).length !== (position === undefined ? 0 : 1)
    || (position !== undefined && (position === null || Object.keys(position).length !== 2
      || !Object.prototype.hasOwnProperty.call(position, 'x')
      || !Object.prototype.hasOwnProperty.call(position, 'y') || 'toJSON' in position))) return;
  const x = position === undefined ? 0 : position.x;
  const y = position === undefined ? 0 : position.y;
  const { width, height, cornerRadius = 0 } = content;
  if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(width)
    || !Number.isFinite(height) || !Number.isFinite(cornerRadius)) return;
  return [id, x, y, width, height, cornerRadius, content.fill.color];
}

export function packRects(scene: Scene): { scene: Scene; rectRuns?: Run[] } {
  const rectRuns: Run[] = [];
  function pack(layers: Layer[], path: number[]): Layer[] {
    const remaining: Layer[] = [];
    let start = 0;
    let rects: Rect[] = [];
    function flush(end: number): void {
      if (rects.length >= 32) rectRuns.push([path, start, rects]);
      else for (let i = start; i < end; i++) remaining.push(layers[i]);
      rects = [];
    }
    for (let i = 0; i < layers.length; i++) {
      const layer = layers[i];
      const rect = simpleRect(layer);
      if (rect) {
        rects.push(rect);
      } else {
        flush(i);
        // Paths index the retained layers. Decode descendants before inserting runs.
        const { content } = layer;
        if (content.type === 'group') {
          const children = pack(content.layers, [...path, remaining.length]);
          remaining.push(children === content.layers ? layer : { ...layer, content: { ...content, layers: children } });
        } else {
          remaining.push(layer);
        }
        start = i + 1;
      }
    }
    flush(layers.length);
    return remaining.length === layers.length && remaining.every((layer, i) => layer === layers[i])
      ? layers : remaining;
  }
  const layers = pack(scene.layers, []);
  return rectRuns.length ? { scene: { ...scene, layers }, rectRuns } : { scene };
}
