import type { Layer, Scene } from './scene';

export type PackedRect = [id: string, x: number, y: number, width: number, height: number, radius: number, color: string];
export type PackedRectRun = [groupPath: number[], start: number, rects: PackedRect[]];
export type RectChunks = Map<Layer[], [before: number, rects: PackedRect[]][]>;

export function appendRect(chunks: RectChunks, layers: Layer[], rect: PackedRect): void {
  let group = chunks.get(layers);
  if (!group) chunks.set(layers, (group = []));
  const last = group[group.length - 1];
  if (last && last[0] === layers.length) last[1].push(rect);
  else group.push([layers.length, [rect]]);
}

function simpleRect(layer: Layer): PackedRect | undefined {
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

function expandRect([id, x, y, width, height, radius, color]: PackedRect): Layer {
  return {
    id, transform: x !== 0 || y !== 0 ? { position: { x, y } } : {},
    content: { type: 'rect', width, height, fill: { type: 'solid', color }, ...(radius !== 0 ? { cornerRadius: radius } : {}) },
  } as Layer;
}

export function packRects(scene: Scene, chunks?: RectChunks): { scene: Scene; rectRuns?: PackedRectRun[] } {
  const rectRuns: PackedRectRun[] = [];
  function pack(layers: Layer[], path: number[]): Layer[] {
    const remaining: Layer[] = [];
    const direct = chunks?.get(layers);
    let chunk = 0;
    let offset = 0;
    let start = 0;
    let rects: PackedRect[] = [];
    let original: Layer[] = [];
    function flush(): void {
      if (rects.length >= 32) rectRuns.push([path, start, rects]);
      else for (let i = 0; i < rects.length; i++) remaining.push(original[i] ?? expandRect(rects[i]));
      rects = [];
      original = [];
    }
    for (let i = 0; i <= layers.length; i++) {
      if (direct?.[chunk]?.[0] === i) {
        const rows = direct[chunk++][1];
        offset += rows.length;
        if (rects.length === 0) rects = rows;
        else for (const row of rows) rects.push(row);
      }
      if (i === layers.length) break;
      const layer = layers[i];
      const rect = simpleRect(layer);
      if (rect) {
        if (rects.length < 32) original[rects.length] = layer;
        rects.push(rect);
      } else {
        flush();
        // Paths index the retained layers. Decode descendants before inserting runs.
        const { content } = layer;
        if (content.type === 'group') {
          const children = pack(content.layers, [...path, remaining.length]);
          remaining.push(children === content.layers ? layer : { ...layer, content: { ...content, layers: children } });
        } else {
          remaining.push(layer);
        }
        start = offset + 1;
      }
      offset += 1;
    }
    flush();
    return remaining.length === layers.length && remaining.every((layer, i) => layer === layers[i])
      ? layers : remaining;
  }
  const layers = pack(scene.layers, []);
  return {
    scene: layers === scene.layers ? scene : { ...scene, layers },
    ...(rectRuns.length ? { rectRuns } : {}),
  };
}
