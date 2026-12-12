---
name: celesta-from-remotion
description: >-
  Migrates Remotion projects and compositions to Celesta. Covers auditing
  Remotion entries and registerRoot(), preserving frame-based timing and
  calculateMetadata durations, replacing HTML/CSS/DOM and @remotion/* packages
  with Celesta layers and plugins, surfacing browser-only gaps, and verifying
  rendered PNGs and audio against Remotion reference stills before export. Use
  whenever code imports remotion or @remotion/*, uses remotion.config or
  registerRoot(), or the user asks to port or convert a Remotion video to
  Celesta.
license: MIT OR Apache-2.0
compatibility: >-
  Requires Celesta and either the companion celesta skill or the Celesta MCP
  server (read_docs) for API references, frame inspection, and video export.
---

# Migrate from Remotion to Celesta

Preserve pure React component hierarchy, data, and frame-driven math; rewrite rendering primitives because Celesta draws GPU video layers rather than a browser DOM. Pair this skill with the `celesta` skill (or call Celesta MCP `read_docs` on topics `setup`, `react-core`, `media`, `shapes`, `animation`, `scenes`, `project-data`, `verify`, and `export`).

## Contents

- [Migration workflow (one composition at a time)](#migration-workflow-one-composition-at-a-time)
- [Remotion to Celesta API mapping](#remotion-to-celesta-api-mapping)
- [HTML, CSS, and SVG replacements](#html-css-and-svg-replacements)
- [Flagging unsupported browser features and licensing](#flagging-unsupported-browser-features-and-licensing)

## Migration workflow (one composition at a time)

1. **Inventory the Remotion source.**
   - Inspect `registerRoot()`, `package.json`, `remotion.config.*`, fonts, styles, and `public/` assets.
   - Record composition IDs, `width`, `height`, `fps`, `durationInFrames`, `defaultProps` / schemas, `<Sequence>` offsets, hidden wrapper offsets (such as `Interactive.withSchema({ wrapInSequence: true })` or `Interactive.Div` `from`), and audio/video trim points.
   - Classify every Remotion or browser API as **reusable**, **replaceable**, or **unresolved** (DOM/Canvas/WebGL/CSS-layout-dependent).
   - If the source project runs, render reference stills at frame `0`, sequence/transition boundaries, and the final frame:
     ```sh
     npx remotion still src/index.ts MyComp /tmp/ref-45.png --frame=45
     ```
2. **Scaffold a separate Celesta entry.**
   - Keep the Remotion source intact for side-by-side comparison. Initialize a Celesta project (`celesta init`, topic `setup`) matching `width`, `height`, `fps`, and `durationInFrames`.
   - Map `defaultProps` / input schemas to `defineProjectProperties` (`@celesta.studio/react`) and `useProjectProperty` / `getProjectProperty` (`@celesta.studio/project` / `react`, topic `project-data`).
   - Move `calculateMetadata` async work into `export async function prepare()` (topic `react-core`), storing resolved dimensions/durations in module variables. Preserve exact frame rounding (`mediaDurationInFrames` uses `Math.ceil`; keep `Math.floor(seconds * fps)` if the Remotion source truncated).
3. **Port timeline, media, and visuals.**
   - Apply the API and DOM replacement tables below one component at a time.
   - Copy or reference `public/` assets using **entry-relative paths** (`./assets/logo.png`).
   - Convert frame-based media trims (`startFrom` in Remotion frames) to **seconds** (`trimFrames / sourceFps`), and avoid adding duplicate `<Audio>` tags for `<Video>` clips that already carry sound.
4. **Verify headlessly against the reference (topic `verify`).**
   - Run MCP `inspect` or `node <celesta-skill>/scripts/inspect.mjs film.tsx --frames 0,45,-1` (pass `--native <Celesta-export>` when components measure text) to confirm layer order, asset paths, and audio spans around sequence boundaries.
   - Render PNG stills (`render_frames` or `Celesta-export --json --react film.tsx --frames 0,45 /tmp/port.png`) and visually compare them against the Remotion reference stills. If `inspect` warns about `blank_first_frame` or `low_contrast_text` during an intentional fade, verify against the source still before altering timing.
5. **Export and verify streams (topic `export`).**
   - Preflight encoder availability with `Celesta-export --list-components --check` (Linux H.264 MP4 requires both `ffmpeg` and the optional `ffmpeg-x264` plugin; system `ffmpeg` on `PATH` is not used by Celesta).
   - Export to a new path (`export_video` or `Celesta-export --json --react film.tsx out.mp4`) and verify resolution, fps, duration, and audio streams with `ffprobe`. Report all checks run and any visual/audio differences.

## Remotion to Celesta API mapping

Imports come from `@celesta.studio/react` unless another package or plugin is named:

| Remotion | Celesta | Migration check |
| --- | --- | --- |
| `registerRoot()` + `<Composition id component={…}>` | `export default function Root()` returning `<Composition>` (or a fragment of `<Composition id="…">` roots) | Select among multiple roots with `--composition <id>`. Static positive integer `width`, `height`, `fps`, `durationInFrames` (even dimensions for video export). |
| `useCurrentFrame()`, `useVideoConfig()` | `useCurrentFrame()`, `useVideoConfig()` | Inside `<Sequence>`, both frame `0` and `durationInFrames` are local to that sequence. |
| `interpolate()`, `interpolateColors()` | `interpolate()`, `interpolateColor()` | Strip CSS units (`"150px"` → `150`, `"45deg"` → `45`). Check `extrapolateLeft`/`extrapolateRight` (`interpolate` defaults to `'extend'`; `interpolateColor` defaults to `'clamp'` and requires `#RRGGBB`/`#RRGGBBAA`). |
| `spring()`, `Easing.spring()` | `spring({ frame, fps, config })`, `Easings.*` | `Easing.spring()` is an easing curve factory, not Celesta's `spring()`; compare mid-motion frames and overshoot visually. |
| `random('seed')` | `random('seed')` from **`@celesta.studio/math`** | Imported from `@celesta.studio/math`, not `@celesta.studio/react`. |
| `<Sequence>`, `<Series>`, `<Freeze>`, `<Loop>` | `<Sequence>`, `<Series>`, `<FreezeFrame>`, `<Loop>` | `<Sequence>` creates no DOM layout wrapper; `<FreezeFrame frame>` takes an absolute composition frame and mutes child audio. |
| `@remotion/transitions` (`TransitionSeries`) | `TransitionSeries`, `computeTransitionSeries` (`@celesta.studio/transitions`) | Use `computeTransitionSeries` for root `durationInFrames` and `useTransitionVolume()` for audio crossfades (topic `scenes`). |
| `staticFile('file.png')` | Entry-relative path `'./assets/file.png'` | Paths resolve from the `.tsx` entry's directory, not `public/`. |
| `<Img>`, `<Video>` / `<OffthreadVideo>`, `<Audio>` | `<Image>`, `<Video>`, `<Audio>` | **`startFrom` is in seconds** (`remotionStartFrom / fps`). `<Video>` plays its own audio unless `muted` (topic `media`). |
| `@remotion/media-utils` (`useAudioData`, `visualizeAudio`) | `preloadMedia`, `loadAudioSpectrum` + `useAudioSpectrum` (`@celesta.studio/media-utils`) | Decode and analyze once in `prepare()`, then read per frame with `useAudioSpectrum` (topic `media`). |
| `@remotion/lottie` | `<Lottie>` (`@celesta-plugin/lottie`, `celesta plugin add lottie`) | Check unsupported Lottie features with `inspectLottie(data)` (topic `shapes`). |
| `@remotion/captions` | `<CaptionTrack>` (`@celesta-plugin/components`), `parseSubtitles` | Word-by-word highlights and paging differ slightly from browser DOM wrapping; compare rendered frames (topic `subtitles`). |

## HTML, CSS, and SVG replacements

| Browser / CSS construct | Celesta equivalent |
| --- | --- |
| `<div>`, `<span>`, Tailwind, CSS stylesheets | `<Group>` for grouping, `<Rect>` / `<Panel>` (`@celesta-plugin/components`) for boxes/cards, `<Text>` + `<Span>` for typography (`TextStyle`, not CSS). |
| `AbsoluteFill`, `position: absolute`, `z-index` | Full-canvas `<Rect width={w} height={h} />` for backgrounds; `x`, `y`, `anchorX`, `anchorY` for placement. Draw order follows JSX sibling order (later siblings on top). |
| Flexbox / CSS Grid | `<Stack>`, `<Grid>`, `<Center>`, `<Fit>`, `<SafeArea>` (`@celesta.studio/layout`), `<Badge>`/`<Panel>` (`@celesta-plugin/components`), or `useTextMetrics()` math. |
| CSS `transform`, `transform-origin`, `@keyframes` | Compute `x`, `y`, `scale`, `rotation`, `skewX`/`Y`, `rotationX`/`Y`, `perspective`, `opacity` from `useCurrentFrame()`. **Set pivots explicitly:** CSS defaults `transform-origin` to `50% 50%`, whereas Celesta defaults `anchorX`/`anchorY` to `0` (top-left; use `anchorX={0.5} anchorY={0.5}`, or `originX`/`originY` on `<Group>`). |
| `border-radius`, `linear-gradient`, `box-shadow` | `<Rect>` / `<Panel>` with `cornerRadius`, `Paint` gradient objects (`{ type: 'linear' \| 'radial', … }`), and `shadow={{ color, blur, offsetX, offsetY }}`. |
| `overflow: hidden`, CSS `mask`, `filter` | `<Group clip={{ x, y, width, height, cornerRadius }}>`, `<Group mask={…}>` / `<Mask>`, built-in filter props (`blur`, `brightness`, `contrast`, `saturation`, `hue`, `grayscale`, `vignette`, `chromaKey`, …), or `defineShader` (`@celesta.studio/shader`). |
| Inline `<svg>` / `<path d="…">` | `<Path commands={parseSvgPath(d)} progress={…} />`, `<Circle>`, `<Ellipse>`, `<Arrow>`, `<Polygon>`, `<Star>` (`@celesta.studio/shapes`), or static `.svg` files via `<Image src="./icon.svg" />`. |

## Flagging unsupported browser features and licensing

- Never leave HTML elements, CSS animations, `<iframe>`, Canvas/Three.js DOM widgets, or `getBoundingClientRect()` calls in a Celesta entry, and never guess that an unlisted `@remotion/*` package has a 1:1 Celesta equivalent.
- For every unresolved browser-dependent feature, report where it appears, what changes visually or functionally, and ask the user before substituting an approximation (rewrite with Celesta layers/plugins, pre-render media if permitted, or keep that scene in Remotion). Note any text-wrapping, caption-highlight, or waveform differences openly rather than claiming pixel identity.
- Direct the user to [Remotion's official licensing documentation](https://www.remotion.dev/docs/license) to review terms applicable to their project and carried-over assets/dependencies; do not interpret license terms on their behalf.
