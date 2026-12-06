---
name: celesta-from-remotion
description: Migrate a Remotion project or scene to Celesta. Use when the user wants to port code that imports remotion or @remotion/*, or uses remotion.config, registerRoot(), or Remotion Composition. Covers finding the Remotion entry, keeping frame-based motion, replacing HTML and CSS with Celesta layers, and verifying the port before export.
---

# Migrate from Remotion to Celesta

Keep the React component structure, data, and frame math that do not depend on
the browser. Rewrite how they draw: Celesta renders video layers, not a DOM.
Use the [Celesta skill](../celesta/SKILL.md) for general API details, setup,
inspection, and export. If only this skill is installed, install `celesta`
from the same repository, or use the Celesta MCP server's `read_docs` topics
(`setup`, `react-core`, `animation`, `verify`, and `export`).

## Port one composition first

1. **Inventory the source.** Start at the Remotion entry and `registerRoot()`.
   Check `package.json`, `remotion.config.*`, the selected composition and its
   imports, styles, fonts, and public assets. Record composition IDs, size,
   fps, frame count, default and dynamic props, sequence offsets, and audio or
   video trim points. Check for timing hidden in wrappers such as
   `Interactive.withSchema({ wrapInSequence: true })` and `Interactive.Div`
   with `from`, not just explicit `<Sequence>` tags. Identify the Remotion or
   browser APIs used and mark each as reusable, replaceable, or unresolved.
   If the source runs, render reference stills with its entry and composition ID
   (`npx remotion still src/index.ts MyScene reference.png --frame=45`).
   Include the start, sequence boundaries or transitions, and the last frame.
2. **Set up a separate Celesta entry.** Use the Celesta
   [setup guide](../celesta/references/setup.md#create-a-react-project).
   Keep the source project intact so you can compare it. Match one
   composition's dimensions, fps, and duration for the same inputs. Reuse
   deterministic helpers, replace Remotion imports in the Celesta entry's
   dependency tree, and move configurable inputs to
   [project properties](../celesta/references/project-data.md):
   `defineProjectProperties` comes from `@celesta.studio/react`,
   `useProjectProperty` from `@celesta.studio/project`.
   For `calculateMetadata`, move asynchronous loading or probing into an
   exported `prepare()` (see [React core](../celesta/references/react-core.md))
   or precompute data for fixed inputs. Pass resolved dimensions and duration
   to the root, not a frame-dependent calculation. Preserve the source's
   rounding: `mediaDurationInFrames` rounds up, so if the source uses
   `Math.floor(seconds * fps)`, carry that calculation over.
3. **Port the drawing and timeline.** Apply the tables below one component at
   a time. Keep calculations tied to the local frame; write placement,
   transforms, and effects as layer props. Use entry-relative asset paths
   and check that media begins on the same frame and at the same source time.
4. **Verify before export.** Use the Celesta
   [verification guide](../celesta/references/verify.md) to inspect the port:
   use MCP `inspect` or `node <celesta-skill>/scripts/inspect.mjs film.tsx --frames 0,45,-1`.
   If the exporter isn't detected (for example, when running from a separate
   project directory), pass `--native <exporter-path>` to use its
   renderer-backed text and media checks. Confirm metadata, asset resolution,
   layer order, and audio timing. Sample frames just before, at, and after
   sequence boundaries. Inspect is not a pixel check: compare
   rendered PNGs or the desktop preview against the Remotion reference, and
   listen to the audio when it matters. Report which checks you ran and any
   differences you did not resolve. If the inspector flags a blank or
   low-contrast frame during an intentional source fade, compare that frame
   with the source before changing the animation.
5. **Export the verified result.** Use MCP `export_video` or
   `Celesta-export --react film.tsx output.mp4` (substitute the installed
   executable as described in [Export](../celesta/references/export.md)).
   If using a source build, preflight with `--list-components --check`.
   On Linux, H.264 MP4 needs the standard FFmpeg muxer/decoder (and AAC for
   sound) and the separate x264 encoder; having `ffmpeg` on PATH or being able
   to export a PNG does not prove those Celesta plugins are available.
   Use a new output path. Check dimensions, frame rate, duration, and expected
   audio streams with `ffprobe` before calling the port complete.

## Concept mapping

Import the Celesta equivalents from `@celesta.studio/react` unless noted.

| Remotion | Celesta | What to check |
| --- | --- | --- |
| `registerRoot()` and `<Composition component={…}>` | Default-export a React component that returns a root `<Composition>` with the scene as children | Keep `width`, `height`, `fps`, and `durationInFrames` for the same input. For multiple roots, give each a unique `id` and use `--composition <id>` to select it. |
| `useCurrentFrame()`, `useVideoConfig()` | Same hook names | Call inside the composition. Inside a `Sequence`, the clock and `durationInFrames` are local to it. |
| `interpolate()` | `interpolate()` for numbers; `interpolateColor()` for colors | Map CSS strings such as `"0deg"` or `"150px"` to numeric layer props. Remotion's perceptual-scale output is not a Celesta option. Check easing and extrapolation on both ends. |
| `spring()`, `Easing.spring()` | Frame-based `spring({ frame, fps, config })` or a ported easing function | Remotion's `Easing.spring()` is an easing factory, not Celesta's frame-based helper. Compare intermediate frames, timing, and overshoot before accepting a substitution. |
| `<Sequence from={…} durationInFrames={…}>` | Same timing props on `<Sequence>` | Children mount only inside the window and frame 0 is its start. No HTML layout wrapper is created. |
| `staticFile('logo.png')` | Pass a file path as `src`, e.g. `<Image src="./assets/logo.png" />` | Relative paths start at the composition entry, not a served `public/` directory. |
| `<Img>`, video and audio components | `<Image>`, `<Video>`, `<Audio>` | Check sizing, track volume, and cuts. Celesta's `startFrom` is in **seconds** into the source; divide frame-based trims by the source composition fps. |
| Remotion Studio / `npx remotion render` | Celesta desktop preview / `Celesta-export --react` | Open the entry TSX directly and pass the entry and output paths to the exporter. |

## HTML and CSS replacements

| Source feature | Celesta replacement |
| --- | --- |
| `<div>`, `<span>`, stylesheets, classes, Tailwind | `Group` for layers that move together, `Rect` for boxes, `Text` for text. `Text.style` uses Celesta's text style, not CSS. |
| `AbsoluteFill`, absolute positioning, `z-index` | Use a composition-sized `Rect` for the background and `x`, `y`, and anchors for placement. Later siblings draw above earlier siblings. |
| Flexbox, CSS Grid | Use `Stack`, `Grid`, or `Center` from `@celesta.studio/layout`, or calculate positions explicitly. |
| Backgrounds, borders, gradients, rounded corners | Use `Rect` with `fill`, `stroke`, `strokeWidth`, and `cornerRadius`. Gradients are paint objects, not CSS strings. |
| CSS transforms, opacity, transitions, `@keyframes` | Set `x`, `y`, `rotation`, `scale`, and `opacity` from frame calculations. Set pivots explicitly: CSS often rotates around the center; Celesta layers generally default to top-left. CSS animation rules don't run. |
| `overflow: hidden`, CSS masks and filters | Use rectangular `Group.clip`, pass `<Mask>` as a group's `mask`, or use named layer effects such as `blur` and `shadow`. Check the rendered result; CSS values aren't parsed. |
| Inline SVG DOM | Redraw with Celesta shapes or `Path` from `@celesta.studio/shapes` (`commands` or `[x, y]` point pairs, with `progress` for stroke reveals). Recreate the SVG view box, pivot, and gradient coordinates explicitly, or use a pre-rendered PNG via `Image`. |

## Flag gaps instead of guessing

Don't leave DOM-only libraries, HTML widgets, iframes, CSS animations,
browser layout measurements, or browser-only effects in the Celesta
composition. Don't assume the user's `@remotion/*` package has a matching
Celesta API. For each unresolved feature, name where it is used, what changes
for the viewer, and the options: rewrite, use pre-rendered media if acceptable
and permitted, or keep that scene in Remotion. Ask before replacing an
essential feature with a visually or functionally different substitute.
For example, Studio interactivity is distinct from the rendered layers.
Browser-measured caption wrapping and Remotion audio-analysis hooks are not
drop-in APIs either: try Celesta text measurement or timed captions, or
precompute waveform samples for a `Path` and compare their timing. Report
changes in wrapping, word highlights, or the waveform rather than claiming
pixel parity.

Have the user check [Remotion's official licensing page](https://www.remotion.dev/docs/license)
for the terms that apply to their project, and confirm licenses for assets
and dependencies they plan to carry over. Don't interpret the terms for them.
