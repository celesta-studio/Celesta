# Vector shapes, path geometry, and Lottie

Vector drawing components and geometry utilities from `@celesta.studio/shapes`, plus Bodymovin/Lottie playback from `@celesta-plugin/lottie`.

## Contents

- [Path, Line, and Polyline](#path-line-and-polyline)
- [Path measurement, trimming, morphing, and SVG](#path-measurement-trimming-morphing-and-svg)
- [Circle, Ellipse, and Arrow](#circle-ellipse-and-arrow)
- [Triangle, Polygon, Star, Pie, and Heart](#triangle-polygon-star-pie-and-heart)
- [Lottie animations (@celesta-plugin/lottie)](#lottie-animations-celesta-pluginlottie)

## Path, Line, and Polyline

Imported from `@celesta.studio/shapes`. Prefer one `<Path>` over many thin `<Rect>` layers—strokes self-composite cleanly without joint seams and stay crisp at any scale.

| `<Path>` prop | Notes |
| --- | --- |
| `points` / `closed` | `[x, y][]` straight segments; `closed` joins end to start cleanly. |
| `commands` | Instead of `points`: `{ type: 'moveTo' \| 'lineTo', x, y }`, `{ type: 'quadTo', x1, y1, x, y }`, `{ type: 'cubicTo', x1, y1, x2, y2, x, y }`, `{ type: 'close' }`. |
| `fill` | Hex, `<Theme>` color, or `Paint` (non-zero winding rule, drawn beneath stroke). |
| `stroke`, `strokeWidth` | Hex, `<Theme>` color, or `Paint`; `strokeWidth` defaults to `2` (no stroke drawn unless `stroke` is set). |
| `cap`, `join`, `miterLimit` | `cap`: `'butt'` (default), `'round'`, `'square'`. `join`: `'miter'` (default, `miterLimit` `4`), `'round'`, `'bevel'`. |
| `dash`, `dashOffset` | Alternating dash/gap lengths (`dash={[0, gap]}` with `cap="round"` draws dots). |
| `progress`, `progressStart` | Trim stroke along `[progressStart, progress]` in `0`–`1` (defaults `0` and `1`). Curves split exact; `fill` stays whole. |

- `<Path>`, `<Line>`, `<Polyline>`, and `<Arrow>` have **no `anchorX`/`anchorY`**: `x`/`y` translate their coordinate origin and `rotation`/`scale` pivot around `(0, 0)` (use `originX`/`originY` to shift pivot).
- `<Line x1 y1 x2 y2>` and `<Polyline points closed? progress? progressStart?>` default to `stroke="#ffffff"`, `strokeWidth={2}`, `cap="round"`. `pointOnPolyline(points, t)` returns `[x, y]` at fraction `t` (`0`–`1`).

## Path measurement, trimming, morphing, and SVG

Define static `PathCommand[]` arrays at module level so arc-length and morph tables are cached across frames:

```tsx
import { Path, interpolatePath, parseSvgPath, pointOnPath, tangentOnPath, toSvgPath, trimPath } from '@celesta.studio/shapes';

const ROUTE = parseSvgPath('M 0 0 C 120 -80 240 80 360 0');

function MovingMarker({ t }: { t: number }) {
  const tip = pointOnPath(ROUTE, t);             // { x, y }
  const dir = tangentOnPath(ROUTE, t);           // { x, y, angle } (degrees clockwise)
  return (
    <>
      <Path commands={ROUTE} stroke="#4DD6FF" strokeWidth={4} progress={t} />
      <Path x={tip.x} y={tip.y} rotation={dir.angle} fill="#ffffff" points={[[12, 0], [-8, -7], [-8, 7]]} closed />
    </>
  );
}
```

- **Sampling:** `pointOnPath(commands, t)` and `tangentOnPath(commands, t)` (`t` in `0`–`1`); pixel-distance equivalents `getLength(commands)`, `getPointAtLength(commands, s)`, `getTangentAtLength(commands, s)`, or `measurePath(commands)` (`{ length, getPointAtLength, getTangentAtLength }`).
- **Trimming & morphing:** `trimPath(commands, start, end)` returns trimmed `PathCommand[]` (`0`–`1`). `interpolatePath(commandsA, commandsB, t)` morphs between any two `PathCommand[]` shapes.
- **SVG conversion:** `parseSvgPath(d)` parses full SVG path syntax (`M L H V C S Q T A Z`, relative or absolute, converting arcs to cubics); `toSvgPath(commands)` serializes to SVG `d`.

## Circle, Ellipse, and Arrow

- **`<Circle radius>`** (`2 * radius` box, rendered as a fast rounded `Rect`) and **`<Ellipse width height>`**: positioned like `<Rect>` with `anchorX`/`anchorY` (default `0`, top-left). Strokes sit **inside** the bounding box; `dash`/`dashOffset`/`cap` run clockwise from 3 o'clock.
- **`<Arrow x1 y1 x2 y2>`**: tip lands on `(x2, y2)` as a single seamless filled outline (`stroke` color/paint, default white; `strokeWidth` default `2`; `headLength`/`headWidth` default `4 * strokeWidth`; `heads`: `'end' | 'start' | 'both'`; `dash`/`dashOffset` dash the shaft while heads stay solid). Short arrows scale heads proportionally so animating `(x2, y2)` from `(x1, y1)` grows cleanly.

In the desktop editor, select a `Line` or `Arrow` in interactive mode. The
**Properties** tab can write its endpoint coordinates, stroke color, and
stroke width to TSX. For `Arrow` it also edits head length, width, and placement.

## Triangle, Polygon, Star, Pie, and Heart

Box-anchored (`anchorX`/`anchorY` default `0`) closed `<Path>` shapes whose strokes are **centered on the outline**:

| Component | Generator | Key props |
| --- | --- | --- |
| `<Triangle width height apex?>` | `trianglePath(opts)` | `apex` in `0`–`1` along top edge (default `0.5`); `cornerRadius?`. |
| `<Polygon radius sides>` | `polygonPath(opts)` | `sides` integer `>= 3`, first vertex at 12 o'clock; `cornerRadius?`. |
| `<Star radius points innerRatio?>` | `starPath(opts)` | `points` integer `>= 3`, `innerRatio` `0`–`1` (default `0.5`); `cornerRadius?`. |
| `<Pie radius endAngle startAngle?>` | `piePath(opts)` | Angles in degrees clockwise from 12 o'clock (`startAngle` default `0`); `cornerRadius?`. |
| `<Heart width height>` | `heartPath(opts)` | Fills `width × height` with bottom tip centered. |

## Lottie animations (`@celesta-plugin/lottie`)

Declare with `celesta plugin add lottie` when using in a project:

```tsx
import { Lottie, inspectLottie, lottieFrameAt } from '@celesta-plugin/lottie';
import confetti from './confetti.json';

<Lottie data={confetti} x={960} y={540} anchorX={0.5} anchorY={0.5} width={800}
  startFrame={0} endFrame={60} playbackRate={1} loop={false} />
```

- Clips to the file's `w × h` (`width` or `height` alone preserves aspect ratio). Interpolates sub-frames smoothly across frame rates; `lottieFrameAt(...)` computes the sampled Lottie frame.
- Supports shapes, precomps (with time remap/stretch), solids, external image layers (`assetsPath`, entry-relative—do not use base64 embedded images), nulls, parenting, masks, alpha/luma track mattes, linear/radial gradients, dashes, trim paths, and blend modes.
- Unsupported features (Lottie text layers, expressions, 3D layers, merge paths, repeaters, effects, even-odd fills) emit a one-time warning; call `inspectLottie(data)` to check compatibility ahead of time.
