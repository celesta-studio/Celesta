# React compositions: entry, layers, theming, and layout

Core structure and visual primitives from `@celesta.studio/react`, layout containers from `@celesta.studio/layout`, and preview guides from `@celesta.studio/debug`.

## Contents

- [Entry file and multiple compositions](#entry-file-and-multiple-compositions)
- [prepare(): async work before rendering](#prepare-async-work-before-rendering)
- [Common layer props, 3D transforms, and built-in filters](#common-layer-props-3d-transforms-and-built-in-filters)
- [Composition](#composition)
- [Rect and paints (gradients)](#rect-and-paints-gradients)
- [Group, clipping, and masks](#group-clipping-and-masks)
- [Theme and role palettes](#theme-and-role-palettes)
- [Static (unchanging subtrees)](#static-unchanging-subtrees)
- [Instances (particle batches)](#instances-particle-batches)
- [Layout helpers](#layout-helpers)
- [Vertical video (Shorts, TikTok, Reels)](#vertical-video-shorts-tiktok-reels)
- [Debug guides](#debug-guides)

## Entry file and multiple compositions

```tsx
export async function prepare(): Promise<void> { /* optional: runs once per runtime before its first frame */ }

export default function Root() {
  return <Composition width={1920} height={1080} fps={30} durationInFrames={300}>…</Composition>;
}
```

- Frames are zero-based: `0` through `durationInFrames - 1`. Duration in seconds is `durationInFrames / fps`.
- **Multiple compositions:** `Root` may return a fragment of `<Composition id="…">` elements, each with a unique non-empty `id`. Tools default to the first composition and select others with `--composition <id>` (MCP: `composition`). Inactive compositions are not mounted.
- `registerComponent()` and `defineProjectProperties()` must run at module top level.
- `console.log` writes to stderr. **Never write to `process.stdout`**—stdout carries the JSON protocol to Celesta's host.

## prepare(): async work before rendering

Component rendering is strictly synchronous. Run all async work—`fetch()`, `node:fs` reads, `preloadMedia()`, `loadAudioSpectrum()`, `measureText()`, `fitText()`, `planDialogue()`, `prepareNarration()`, `loadLipSync()`, `loadPsdPreset()`, `score.prepare()`—inside `export async function prepare()`. Store results in module-level `let` bindings with offline fallbacks:

```tsx
let stats = { visitors: 0 };
export async function prepare() {
  try {
    stats = await (await fetch('https://example.com/stats.json')).json();
  } catch { /* keep fallback */ }
}
```

React hooks (`useCurrentFrame()`, `useVideoConfig()`, `useTheme()`) cannot be called inside `prepare()`. `getProjectProperty()` works in `prepare()`.

## Common layer props, 3D transforms, and built-in filters

Accepted by visual layers (`Rect`, `Text`, `Group`, `Image`, `Video`, shapes, components, `Sequence`, layout wrappers):

| Prop | Default | Meaning |
| --- | --- | --- |
| `id` | tree-derived | Stable layer identifier (used by review anchors and quality warnings). |
| `x`, `y` | `0` | Position of the anchor in parent pixels (origin top-left, +y downward). |
| `anchorX`, `anchorY` | `0` | Normalized pivot (`0` left/top, `0.5` center, `1` right/bottom). Ignored on `Group`, `Path`, `Instances`. |
| `originX`, `originY` | `0` | Pivot offset in local pixels from the anchor (or origin on `Group`/`Path`/`Instances`) for `scale`, `rotation`, `skew*`, `rotationX`/`Y`, and `perspective` vanishing point, without moving untransformed `x`/`y`. |
| `scale`, `scaleX`, `scaleY` | `1` | Uniform scale; `scaleX`/`scaleY` override one axis. |
| `rotation` | `0` | Clockwise 2D rotation in degrees. |
| `skewX`, `skewY` | `0` | Shear angles in degrees (like CSS `skewX`/`skewY`). |
| `rotationX`, `rotationY` | `0` | 3D tilt in degrees (like CSS `rotateX`/`rotateY`). Orthographic unless `perspective` is set. |
| `perspective` | none | Viewer distance in pixels (> 0). With `rotationX`/`rotationY`, isolates and projects the layer plane. |
| `backfaceVisibility` | `'visible'` | `'visible'` or `'hidden'` (hides layer/group when 3D rotation turns its back to the viewer). |
| `opacity` | `1` | `0`–`1`. On a multi-layer `Group`, `< 1` isolates the group so children fade as one composited image. |
| `blendMode` | `'normal'` | `'normal'`, `'multiply'`, `'screen'`, `'overlay'`, `'add'`, `'difference'`, `'darken'`, `'lighten'`, `'colorDodge'`, `'colorBurn'`, `'hardLight'`, `'softLight'`, `'exclusion'`, `'hue'`, `'saturation'`, `'color'`, `'luminosity'` (camelCase). |
| `blur` | `0` | Gaussian blur radius in output pixels (`0`–`64`). |
| `shadow` | none | `{ color, blur, offsetX, offsetY }` (`blur` `0`–`64` px). |
| `glow` | none | `{ color, blur }` (`blur` `0`–`64` px). |
| `brightness`, `contrast`, `saturation` | `1` | Straight-sRGB multipliers (`>= 0`; `1` is no-op). |
| `hue` | `0` | Hue rotation in degrees. |
| `grayscale`, `invert` | `0` | `0`–`1` (`0` is no-op). |
| `tint` | none | `{ color, amount? }` (`amount` `0`–`1`, default `1`). |
| `vignette` | none | `0`–`1` or `{ amount, radius?, softness? }` (`radius` default `0.5`, `softness` default `0.5`). |
| `chromaKey` | none | `'#RRGGBB'` or `{ color, tolerance?, softness?, spill? }` (defaults `0.2`, `0.1`, `0.5`). Keep `tolerance + softness` below the key's BT.709 chroma (`~0.36` for `#00b140`) to protect neutral grays. |
| `pixelate` | none | Cell size in px, or `{ size }` (`<= 1` is no-op). |
| `wave` | none | `{ amplitude, wavelength, phase?, angle? }` (px, px, deg, deg). |
| `zoomBlur` | none | `0`–`1` or `{ amount, centerX?, centerY? }` (normalized center, default `0.5`). |
| `chromaticAberration` | none | Offset in px, or `{ offset, angle? }`. |
| `halftone` | none | Grid size in px, or `{ size, angle? }` (default `45` deg). |
| `noise` | none | `0`–`1` or `{ amount, seed?, monochrome? }` (defaults to current frame seed; pass explicit `seed` inside `<Static>`). |
| `scanlines` | none | `0`–`1` or `{ amount, spacing?, thickness?, offset? }` (defaults `4` px, `0.5`, `0` px). |
| `shader` | none | Custom WGSL or ordered built-in filter array (`@celesta.studio/shader`). |

- **Transform order:** `position · perspective · rotationX · rotationY · rotation · skew · scale` (rightmost applied first). Children of a 3D-rotated `Group` flatten into the group's plane before projection.
- **Filter pipeline order:** `shader` → `chromaKey` → `pixelate` → `wave` → `zoomBlur` → `chromaticAberration` → color filters (`brightness` through `vignette`) → `halftone` → `noise` → `scanlines` → `shadow` / `glow` → `blur`. To reorder built-in filters, pass their functions from `@celesta.studio/shader` in the `shader` array.
- React visual props take numbers/objects computed from `useCurrentFrame()`, never JSON keyframe objects.

In the desktop editor, select a layer in interactive mode. The **Properties**
tab exposes `blur` and `blendMode` under **Effects**, and the pivot offset,
skew, 3D rotation, perspective, and backface visibility under **Advanced
Transform** for core primitives with property tables and closed shapes.
These rows write to TSX when the values are editable in source.

## Composition

```tsx
<Composition id="main" width={1920} height={1080} fps={30} durationInFrames={300}
  lang="ja-JP" fontFallback="loaded" chapters={SCENES}>
  …
</Composition>
```

- `width`, `height`, `fps`, `durationInFrames`: required static positive integers (even `width`/`height` for video export). Can depend on module variables populated in `prepare()`.
- `lang`: default BCP-47 text language (`"ja-JP"`, `"zh-Hans"`, `"zh-Hant"`, `"ko-KR"`, …) inherited by descendants for CJK fallback font selection.
- `fontFallback`: `'loaded'` checks `<Font>` faces before OS fonts when a `fontFamily` lacks a glyph; `'system'` (default) falls back directly to OS fonts.
- `chapters`: chapter spans from `defineScenes`, `planDialogue().scenes`, or `listChapters()`.

## Rect and paints (gradients)

| Prop | Notes |
| --- | --- |
| `width`, `height` | Required, pixels. |
| `fill` | Hex string, `<Theme>` color name, or gradient `Paint`. Omit for transparent fill. |
| `stroke`, `strokeWidth` | Inner border (hex, `<Theme>` name, or `Paint`); both required to draw. |
| `cornerRadius` | Pixels (`size / 2` on a square makes a circle). |
| `dash`, `dashOffset`, `cap` | Dashed stroke clockwise from top-left corner (`cap`: `'butt' \| 'round' \| 'square'`). |

Gradient `Paint` coordinates are local pixels from the layer's top-left (`stops` needs at least 2 `{ offset: 0..1, color }` entries):

```tsx
<Rect width={1920} height={1080} fill={{
  type: 'linear', start: { x: 0, y: 0 }, end: { x: 0, y: 1080 },
  stops: [{ offset: 0, color: '#101018' }, { offset: 1, color: '#10101800' }],
}} />
// Radial: { type: 'radial', center: { x: 960, y: 540 }, radius: 600, stops: […] }
// Solid (required form inside TextStyle.fill): { type: 'solid', color: '#ffffff' }
```

## Group, clipping, and masks

`<Group>` transforms, clips, masks, or composites children together. Children position relative to the group's `x`/`y`.

- **`clip={{ x?, y?, width, height, cornerRadius? }}`**: anti-aliased rectangular/rounded clip in group-local coordinates (nests up to 8 levels on GPU; `width <= 0` or `height <= 0` hides children).
- **`lang` / `fontFallback`**: inherited by descendant text layers.
- **Isolation:** Non-`'normal'` `blendMode`, `opacity < 1` (with multiple children), or `mask` composites children into an isolated offscreen buffer before blending/fading onto the backdrop.

### `<Mask>` and `mask` prop

Reveals children only where the mask subtree draws (the mask itself is not drawn):

```tsx
<Group mask={<Text style={{ fontSize: 360, fontWeight: 900 }}>CELESTA</Text>}>
  <Video src="./clip.mp4" />
</Group>

<Group>
  <Mask mode="luminance" invert>
    <Rect x={400} y={200} width={600} height={400} fill="#ffffff" blur={24} />
  </Mask>
  <SceneContent />
</Group>
```

- `mode`: `'alpha'` (default) or `'luminance'` (`(0.2126 R + 0.7152 G + 0.0722 B) * A`). `invert` flips visibility.
- `mask={null}` or `mask={false}` disables masking without remounting children; an empty `<Mask />` hides the group.
- `<Mask>` must be a direct child of `<Group>` (at most one per group). Group `blur`/`shadow`/`glow` run after masking on the cut-out shape; `clip` clips the children, not the mask.

## Theme and role palettes

`<Theme>` provides named fonts (single family or font stack array) and hex colors to all descendants (`Rect`, `Text`, `Span`, `@celesta.studio/shapes`, `@celesta-plugin/components`, `useTextMetrics`, `useFitText`):

```tsx
<Theme fonts={{ display: 'Inter', body: ['Inter', 'Noto Sans JP'] }}
       colors={{ ground: '#0F2A3D', second: '#EAF4F2', accent: '#F2B544' }}>
  <Rect width={1920} height={1080} fill="ground" />
  <Text x={80} y={80} fontFamily="body" fontSize={48} color="second">
    Celesta <Span color="accent">Studio</Span>
  </Text>
</Theme>
```

- `useTheme()` returns `{ fonts, colors, palette }` for APIs that take raw hex strings (`interpolateColor`, `<Instances>`).
- In `prepare()` (outside React context), pass `{ theme: { fonts, colors } }` to `measureText()` / `fitText()`.

### `definePalettes`

Defines switchable 4-role color schemes (`ground`, `main`, `second`, `accent`, listed in `PALETTE_ROLES`) plus precomputed `derived` mixes, wired directly to project properties:

```tsx
import { Theme, alpha, contrastRatio, definePalettes, defineProjectProperties, getProjectProperty, mix } from '@celesta.studio/react';

const palettes = definePalettes({
  harbor: { ground: '#0F2A3D', main: '#5FD3B5', second: '#EAF4F2', accent: '#F2B544' },
  paper:  { ground: '#F4F1EA', main: '#1F4E79', second: '#111111', accent: '#D93A12' },
}, {
  derived: {
    card: mix('ground', 'main', 0.14),
    veil: alpha('second', 0.2),
  },
  default: 'harbor',
});
defineProjectProperties({ palette: palettes.property({ label: 'Palette' }) });
// Render: <Theme palette={palettes.get(getProjectProperty('palette'))}>…</Theme>
```

- `definePalettes` warns when `second` on `ground` falls below `MIN_TEXT_CONTRAST` (`4.5:1`); `palettes.check()` returns findings and `contrastRatio(fg, bg)` computes WCAG contrast for any two hex colors.
- Palette and derived keys must not be integer strings (`"2026"` throws; use `"y2026"`).

## Static (unchanging subtrees)

`<Static deps={[…]}>` walks and serializes its subtree once, reusing the cached scene layers until `deps` change (`Object.is`):

```tsx
<Static deps={[theme, rows]}>
  <BackgroundGrid />
  {rows.map((r) => <Row key={r.id} {...r} />)}
</Static>
```

- Cannot contain `<Video>`, `<Audio>`, `<Sequence>`, `<FreezeFrame>`, `<MotionBlur>`, `<Trail>`, `<Subtitles>`, or external host elements (`CharacterView`, `Dialogue`).
- Do not call `useCurrentFrame()` inside `<Static>`. Animate the whole cached block by wrapping `<Static>` in an outer `<Group x={…} opacity={…}>`.

## Instances (particle batches)

`<Instances>` draws up to hundreds of thousands of rects, circles, or sprites (`src`) as a single GPU instanced layer. Allocate typed arrays once at module scope and mutate in place per frame:

```tsx
const N = 10_000;
const xs = new Float32Array(N);
const ys = new Float32Array(N);
const colors = new Uint8Array(N * 4); // straight RGBA 0..255 per particle

function Particles() {
  const t = useCurrentFrame() / 30;
  for (let i = 0; i < N; i++) {
    xs[i] = (i * 97.3 + Math.sin(t + i) * 20) % 1920;
    ys[i] = (i * 13.7 + t * 60) % 1080;
    colors.set([255, 255, 255, 180], i * 4);
  }
  return <Instances count={N} x={xs} y={ys} color={colors} shape="circle" width={4} height={4} />;
}
```

- `x`, `y` (required) and optional `rotation` are per-particle **centers**; `width`/`height` take a scalar or per-particle array; `fill` sets a single hex fallback when `color` is omitted; `shape` is `'rect'` (`cornerRadius` supported) or `'circle'`, or pass `src` for image sprites.
- Move or blend the entire particle field via an enclosing `<Group>` (or layer `scale`/`opacity`/`blendMode`).

## Layout helpers

Imported from `@celesta.studio/layout`. Position child **origins** without measuring rendered ink (center children on those origins with `anchorX={0.5} anchorY={0.5}`):

| Component / Hook | Props & behavior |
| --- | --- |
| `<Center>` | Moves origin to the center of the canvas or enclosing `SafeArea`/`Fit`/`LayoutBounds`/`Panel`. |
| `<SafeArea padding>` | Insets bounds by a number, `{ top?, right?, bottom?, left? }`, or `'vertical-social'`. `safeAreaInsets(padding, w, h)` computes pixel insets. |
| `<Stack spacing direction?>` | Places child `i` at `i * spacing` (`'vertical'` default, or `'horizontal'`). |
| `<Grid columns columnWidth rowHeight columnGap? rowGap?>` | Places children row-by-row at each cell's top-left. |
| `<Fit sourceWidth sourceHeight mode?>` | Scales and centers content authored at `sourceWidth × sourceHeight` into current bounds (`'contain'` default, or `'cover'`). |
| `<LayoutBounds width height>` | Sets the bounds nested layout helpers read without drawing or offsetting. |
| `useLayoutBounds()` | Returns current `{ width, height }`. |

## Vertical video (Shorts, TikTok, Reels)

On `1080×1920` canvases, platform UI covers roughly the top 10%, right 18.5%, bottom 20%, and left 6.7% (`padding="vertical-social"` = `{ top: 192, right: 200, bottom: 384, left: 72 }` at `1080×1920`). Draw backgrounds edge-to-edge and keep all text, captions, faces, and logos inside `<SafeArea padding="vertical-social">`:

```tsx
<Composition width={1080} height={1920} fps={30} durationInFrames={300}>
  <Image src="./bg.jpg" width={1080} height={1920} fit="cover" />
  <SafeArea padding="vertical-social">
    <Center>
      <Text anchorX={0.5} anchorY={0.5} maxWidth={760} style={{ fontSize: 88, align: 'center' }}>
        Readable copy
      </Text>
    </Center>
  </SafeArea>
  <DebugOverlay safeArea="vertical-social" />
</Composition>
```

## Debug guides

Imported from `@celesta.studio/debug`:

- `<DebugOverlay safeArea? shade? color? showCenter? showFrame? />` and `<DebugBounds width height label? color? showOrigin?>` draw only in the desktop preview and in still/contact-sheet exports passed `--debug-guides`—never in video exports.
- `useDebugGuides()` returns `true` when guides are active; `useIsPreview()` returns `true` only in the desktop app preview.
