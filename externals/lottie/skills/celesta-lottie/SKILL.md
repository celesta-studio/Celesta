---
name: celesta-lottie
description: Play a Lottie (Bodymovin) JSON animation in a Celesta video in step with the composition, with the supported layer types listed. Use when a project imports `@celesta-plugin/lottie` (Lottie, inspectLottie) or adds a Lottie file.
---

# Lottie animations for Celesta (`@celesta-plugin/lottie`)

`<Lottie>` from `@celesta-plugin/lottie` (`celesta plugin add lottie`; **never `npm install` it**) plays a Lottie (Bodymovin) JSON export in
step with the composition. Import the file and pass its contents as `data`:

```tsx
import { Lottie } from '@celesta-plugin/lottie';
import confetti from './confetti.json';

<Lottie data={confetti} x={960} y={540} anchorX={0.5} anchorY={0.5} width={800} />
<Lottie data={confetti} startFrame={0} endFrame={30} playbackRate={2} loop={false} />
```

- The box is the file's `w` x `h`, clipped like lottie-web clips it.
  `width` or `height` alone keeps the aspect ratio; `x`/`y`/`anchorX`/
  `anchorY` and the other common props place the box (the common layer
  props are in the `celesta` skill's react-core reference).
- Playback starts at the enclosing sequence's frame 0. `playbackRate`
  (default 1, negative plays backwards) and `loop` (default true) work as
  on `<Image>` (see the `celesta` skill); without `loop` it holds the frame before `endFrame`.
  `startFrame`/`endFrame` are in the file's own frames (defaults: its
  `ip`/`op`). Between the file's frames the values interpolate, so a 30 fps
  file stays smooth at 60 fps, and every frame depends only on its time:
  scrubbing draws the same picture as playing.
- Drawn: shape, precomposition (with time remap and stretch), solid, image,
  and null layers; parenting; masks (add, subtract, intersect, inverted,
  opacity); alpha and luma track mattes (inverted too); groups, paths,
  rectangles, ellipses, stars, polygons, fills, strokes (dashes, caps,
  joins), linear and radial gradients, trim paths; layer blend modes.
- Not drawn, with a warning on stderr (or `onWarning`) once per file: text
  layers, expressions, effects and layer styles, 3D layers, auto-orient,
  merge paths, repeaters, round corners, the even-odd fill rule, radial
  gradient highlights, mask expansion, and embedded (base64) images.
  `inspectLottie(data)` returns the same messages without drawing.
- Image layers load `assetsPath` + the asset's file name (default: the
  asset's own `u` folder), relative to the entry like an `<Image>` `src` (see the `celesta` skill).
  Export images as separate files, not embedded.
