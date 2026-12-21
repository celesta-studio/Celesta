---
name: celesta
description: >-
  Writes, edits, inspects, debugs, and exports Celesta videos—React
  compositions (.tsx/.jsx importing @celesta.studio/* or @celesta-plugin/*) and
  .celesta.json project timelines. Covers project setup (celesta init),
  frame-deterministic animation, scenes and transitions, shapes and Lottie,
  typography and CJK line breaking, media and audio ducking, character dialogue
  and speech synthesis, subtitles, plugins, headless frame/quality verification,
  and CLI/MCP video, audio-only, or GIF export. Use whenever a file imports
  @celesta.studio/* or @celesta-plugin/*, a *.celesta.json file is involved, or
  the user asks to create, edit, preview, verify, or render a video with
  Celesta, even if they only say "the video" or "the scene".
license: MIT OR Apache-2.0
compatibility: >-
  Requires Node.js >= 18 and the Celesta CLI/exporter or Celesta MCP server for
  native text measurement, frame rendering, quality checks, and video export.
---

# Celesta

Celesta is a code-first video engine. A video is authored as a React composition (`.tsx`), a `.celesta.json` timeline, or both combined (`<ProjectTimeline />`). Both evaluate into the same scene and audio graph for desktop preview and frame-exact export.

If migrating an existing Remotion codebase (`remotion`, `@remotion/*`, `registerRoot()`), load the `celesta-from-remotion` skill (or MCP `read_docs` topic `celesta-from-remotion`).

## Choose the format

| Goal | Format |
| --- | --- |
| Motion graphics, data-driven visuals, reusable components, procedural layouts | React composition (`film.tsx`) |
| Explicit, fixed-time clip edits (gameplay cuts, simple overlays) | JSON project (`project.celesta.json`) |
| Hand-placed JSON timeline with computed React overlays or custom components | Hybrid: `.tsx` rendering `<ProjectTimeline />` with `--project` |
| One template rendered across multiple titles, palettes, or data files | React with `defineProjectProperties` + `props.json` / `--props-file` ([project-data.md](references/project-data.md)) |

Keep working in whatever format the project already uses. Default to React for new projects (`celesta init <folder>`).

## Minimal React composition

```tsx
import { Composition, Easings, Rect, Text, interpolate, useCurrentFrame } from '@celesta.studio/react';

function Title() {
  const frame = useCurrentFrame();
  const opacity = interpolate(frame, [0, 30], [0, 1], {
    easing: Easings.easeOutCubic,
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  return (
    <Text x={960} y={540} anchorX={0.5} anchorY={0.5} opacity={opacity}
      fontFamily="Inter" fontSize={96} color="#ffffff" style={{ align: 'center' }}>
      Hello, Celesta.
    </Text>
  );
}

export default function Root() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={150}>
      <Rect width={1920} height={1080} fill="#20243a" />
      <Title />
    </Composition>
  );
}
```

## Non-negotiable runtime rules

Violating these throws at evaluation time or causes preview/export mismatches:

1. **Static root `<Composition>`.** The default export returns one `<Composition>` (or a fragment of `<Composition id="…">` roots with unique non-empty `id`s, selected via `--composition <id>`). `width`, `height`, `fps`, and `durationInFrames` must be positive integers fixed at load time—never derived from `useCurrentFrame()`. Video export requires **even** `width` and `height`.
2. **No DOM, HTML, or CSS.** `<div>`, `<span>`, `className`, and CSS strings throw `unsupported element`. Build scenes with `Rect`, `Text`, `Group`, `Image`, `Video`, `Audio`, `@celesta.studio/shapes`, `@celesta.studio/layout`, and `@celesta-plugin/components`.
3. **`<Text>` children are strings, numbers, or `<Span>`.** Use template literals for values and `<Span>` for inline color/weight/font runs—no arbitrary elements inside `<Text>`.
4. **Hex colors or `<Theme>` names only.** Use `#RRGGBB` or `#RRGGBBAA` (no `#RGB`, `rgb()`, or CSS color names). Shape `fill` and `<Text color>` accept hex strings or `<Theme>` color names; `TextStyle.fill` requires a `Paint` object (`{ type: 'solid', color: '#ffffff' }` or a gradient).
5. **Pure frame functions.** Frames render out of order. Never read `Math.random()`, `Date.now()`, `performance.now()`, `new Date()`, timers, `useEffect`, or mutable cross-frame state during render (Celesta freezes clocks and reseeds `Math.random()` per frame, emitting a `nondeterministic_render` warning). Use `random(seed)` and `noise(seed, t)` from `@celesta.studio/math`.
6. **Async work belongs in `prepare()`.** Network fetches, `fs` reads, `preloadMedia()`, `loadAudioSpectrum()`, `measureText()`, `fitText()`, `planDialogue()`, `prepareNarration()`, `loadLipSync()`, `loadPsdPreset()`, and `score.prepare()` go in `export async function prepare()`. It runs once per runtime, including each hardware video export worker. Store results in module-level variables with offline fallbacks. Use `useTextMetrics()` / `useFitText()` to measure text synchronously during render.
7. **Entry-relative asset paths.** Relative paths resolve from the `.tsx` entry's folder (or `.celesta.json`'s folder). `http(s)://` URLs are cached permanently per URL; append a query (`?v=2`) to invalidate. Never write to `process.stdout` in an entry (stdout carries the runtime bridge protocol; `console.log` goes to stderr).
8. **Never `npm install` bundled packages or plugins.** `react` and all `@celesta.studio/*` packages come from Celesta's bundled runtime; `@celesta-plugin/<id>` comes from installed plugins (`celesta plugin add <id>`), except `@celesta-plugin/code` and `@celesta-plugin/components`, which Celesta includes and which run without adding anything. Only third-party npm libraries belong in `package.json`.
9. **Anchors and time units differ between React and JSON.**
   - React `x`/`y` place the **top-left** (`anchorX`/`anchorY` default to `0`; `Path` has no anchor). JSON `transform.position` places the **center** (`anchor` defaults to `0.5`) and defaults to `(0, 0)`.
   - React sequences use frames (`from`, `durationInFrames`) while media trims (`startFrom`, `fadeIn`, `fadeOut`) use seconds. JSON uses rational seconds `{ "value": n, "timescale": d }`. Build React audio keyframes with `frameKeyframes()`.
10. **`<Video>` plays its own audio.** Do not pair `<Video>` with a duplicate `<Audio>` of the same file. Pass `muted` for picture-only or `volume` to adjust gain.

## Workflow

1. **Locate tools and inspect context.** Prefer Celesta MCP tools (`inspect`, `render_frames`, `contact_sheet`, `check_quality`, `export_video`, `read_docs`) when connected; otherwise locate `celesta` (`Celesta-cli`) and `Celesta-export` ([setup.md](references/setup.md)). Check existing entries, `props.json`, media files, and open review threads in `celesta-comments/` ([review.md](references/review.md)). Scaffold new projects with `celesta init <folder>` (or `--template slideshow|ranking|dialogue`; list with `celesta templates`).
2. **Rough cut multi-scene films first.** Declare scenes with `defineScenes` (`id`, `name`, `durationInFrames`, `desc`, `status: 'rough'`), pass `chapters={SCENES}` to `<Composition>`, and render `<Scenes scenes={SCENES} />` ([scenes.md](references/scenes.md)). Review timing via a contact sheet before building individual scenes, then implement each `Scene` and remove `status: 'rough'`.
3. **Author idiomatic compositions.** Check [helpers.md](references/helpers.md) before hand-rolling clamps, progress curves, seeded hashes, timecodes, or UI cards. Set `<Composition lang="ja-JP">` and `lineBreak: 'phrase'` for Japanese typography ([text.md](references/text.md)). Apply expensive effects (`blur`, `glow`, `shadow`, `blendMode`) once on a parent `<Group>`, wrap unchanging subtrees in `<Static>`, and render particle fields with `<Instances>` ([performance.md](references/performance.md)).
4. **Verify headlessly before claiming completion** ([verify.md](references/verify.md)):
   - **Scene & asset check:** Run MCP `inspect` or `node <skill>/scripts/inspect.mjs film.tsx --frames 0,45,-1` (pass `--native <Celesta-export>` if text measurement isn't auto-detected).
   - **Type-check:** Run `npx tsc --noEmit -p .` when `tsconfig.json` is present.
   - **Visual pixel check:** Render PNG stills (`render_frames` or `Celesta-export --json --react film.tsx --frames 0,90 /tmp/check.png`) and contact sheets (`contact_sheet` or `--every 150 --contact-sheet /tmp/sheet.png`), then **inspect the rendered PNGs visually**. Never claim a video looks right from `inspect.mjs` alone.
   - **Quality gate:** Run `check_quality` (`Celesta-export --json --react film.tsx --check-quality`) before final export to catch `flashing`, `red_flashing`, `low_contrast_text`, `short_scene`, `short_shot`, and `blank_first_frame`.
   - **Final export:** Export only when audio or the final deliverable is needed ([export.md](references/export.md)). Always pass `--json` on the CLI.
5. **Report clearly.** State the entry file, what you verified (frames inspected, PNGs viewed, quality check results), and anything unverified (e.g., un-auditioned audio).

## Packages and first-party plugins

### Bundled runtime packages (`@celesta.studio/*`)

| Package | Exports summary |
| --- | --- |
| `@celesta.studio/react` | `Composition`, `Sequence`, `Loop`, `Series`/`computeSeries`, `Scenes`/`defineScenes`/`useScene`/`ScenePlaceholder`, `SceneBoundary`/`SceneRenderError`, `listChapters`, `Stagger`, `FreezeFrame`, `MotionBlur`, `Trail`, `Group`, `Mask`, `Rect`, `Text`, `Span`, `Instances`, `Static`, `PluginLayer`, `Scene3D`/`useScene3D` (several 3D plugin layers in one space), `Theme`/`useTheme`, `definePalettes`/`mix`/`alpha`/`contrastRatio`, `Image`, `Video`, `Audio`, `Font`/`googleFont`, `Assets`, `useCurrentFrame`/`useCurrentTime`/`useVideoConfig`/`useIsPreview`/`useDebugGuides`, `interpolate`, `interpolateColor`, `Easings`, `spring`, `progress`, `keyframes`, `frameKeyframes`, `useBeat`/`beatAt`, `useCue`/`cueAt`, `frameToTimecode`/`timecodeToFrame`, `parseSubtitles`/`formatSubtitles`/`Subtitles`, `measureText`/`useTextMetrics`/`textCaret`, `registerComponent`/`getComponentSchema`, `defineProjectProperties`/`getProjectProperty`/`listProjectProperties` |
| `@celesta.studio/shapes` | `Path`, `Line`, `Polyline`, `Circle`, `Ellipse`, `Arrow`, `Triangle`, `Polygon`, `Star`, `Pie`, `Heart`, `{triangle,polygon,star,pie,heart}Path`, `pointOnPolyline`, `pointOnPath`/`tangentOnPath`, `measurePath`/`getLength`/`getPointAtLength`/`getTangentAtLength`, `trimPath`, `interpolatePath`, `parseSvgPath`/`toSvgPath` |
| `@celesta.studio/layout` | `Center`, `Stack`, `Grid`, `Fit`, `SafeArea`, `safeAreaInsets`, `LayoutBounds`, `useLayoutBounds`, `Camera` |
| `@celesta.studio/transitions` | `TransitionSeries`, `computeTransitionSeries`, `useTransitionSeriesScene`, `useTransitionVolume`, `defineTransition`, `Transition`, `applyTransition`, `crossfade`, `dissolve`, `slide`, `wipe`, `iris`, `clockWipe`, `zoom`, `blur`, `flip`, `cube` |
| `@celesta.studio/text` | `TextReveal`, `useTypewriter`, `typewriterFrames`, `useCountUp`, `TextBox`, `fitText`, `useFitText`, `useTextMeasurer`, `phrases`, `phraseBoundaries`, `emphasisContent`/`resolveEmphasis`/`sliceEmphasis`/`graphemes`, `resolveTimedRanges`/`timedRangeAt` |
| `@celesta.studio/shader` | `defineShader`, built-in filter helpers (`brightness`, `contrast`, `saturation`, `hue`, `grayscale`, `invert`, `tint`, `vignette`, `pixelate`, `halftone`, `chromaticAberration`, `wave`, `noise`, `scanlines`, `zoomBlur`, `chromaKey`) |
| `@celesta.studio/character` | `Character`, `CharacterView`, `Dialogue`, `DialogueSeries`, `planDialogue`, `spokenTextOf`, `expressionAt`, `paginateSubtitles`, `resolveSpeechCues`, `importVoiceFolder`, `matchVoiceLevels`/`analyzeVoiceLevel`/`measureVoiceLevel`/`scaleVolume`, `speechIntervals`/`duckingVolume`, `loadLipSync`/`loadDialogueLipSync`/`useLipSync`/`lipSyncFromSpeechTiming`/`lipSyncFromKeyframes`, `loadPsdPreset`, `blinkPhase` |
| `@celesta.studio/media-utils` | `preloadMedia`, `mediaDurationInFrames`, `loadAudioSpectrum`, `useAudioSpectrum`, `spectrumAt`, `analyzeAudioSpectrum`, `duckEnvelope`, `checkDuckGroup`, `duckGroups`, `resolveDuck` |
| `@celesta.studio/project` | `ProjectProvider`, `ProjectTimeline`, `ProjectTrack`, `useProject`, `useProjectProperty`, `useProjectTrack`, `loadProject`, `loadProjectFromString` |
| `@celesta.studio/debug` | `DebugOverlay`, `DebugBounds` |
| `@celesta.studio/math` | `random*`, `shuffle`, `noise*`, `fbm*`, `loopNoise`, `loopFbm`, `clamp*`, `lerp*`, `remap*`, `smoothstep`, waves, `TAU`/angles/points, `isHexColor`/`parseHexColor` |

Legacy `@celesta/*` imports warn in favor of `@celesta.studio/*`; run `node <skill>/scripts/migrate-packages.mjs <folder>` to migrate old imports automatically.

### First-party registry plugins (`@celesta-plugin/<id>`)

Add to a project with `celesta plugin add <id>` when the user wants the plugin (see [plugins.md](references/plugins.md)). `code` and `components` are included with Celesta: import them without adding them, and add one only to pin its version:

| Plugin | Provides |
| --- | --- |
| `@celesta-plugin/components` | `Panel`, `Badge`, `PatternBackground`, `FrameChrome`, `TitleCard`, `LowerThird`, `Motion`, `Counter`, `StatCard`, `BarChart`, `Ranking`, `formatNumber`, `Callout`, `MediaFrame`, `CaptionTrack`, `TypewriterText` |
| `@celesta-plugin/code` | `Code`, `codeThemes`, `useCodePoint`, `codeCharacterCount`, `tokenizeCode`, `highlightCode`, `codeLines` |
| `@celesta-plugin/lottie` | `Lottie`, `inspectLottie`, `lottieFrameAt` |
| `@celesta-plugin/score` | `defineScore`, `ScoreAudio`, `parsePitch`, `PATCH_NAMES`, `DRUM_NAMES`, `EFFECT_NAMES` |
| `@celesta-plugin/voicevox` | `prepareNarration`, `prepareNarrationWith`, `timingFromVoicevox`, `lipSyncFromVoicevox`, `voicevoxVowelShape`, `NarrationError` |
| `@celesta-plugin/sharevox` | `prepareNarration`, `timingFromSharevox`, `lipSyncFromSharevox`, `SHAREVOX_DEFAULT_URL`, `NarrationError` |
| `@celesta-plugin/coeiroink` | `prepareNarration`, `timingFromCoeiroink`, `lipSyncFromCoeiroink`, `COEIROINK_DEFAULT_URL`, `NarrationError` |
| `@celesta-plugin/aivis-speech` | `timingFromAivisSpeech`, `lipSyncFromAivisSpeech` |
| `@celesta-plugin/celesta-studio.vrm` | `Vrm` (3D VRM 1.0 avatars, `.vrma` motions, humanoid bone tracks) |

`celesta-studio.vrm` is not first-party in the registry's sense (a dotless id): `celesta-studio` publishes it from its own repository, with versions of its own.

## References

Load only the reference matching your current task:

| Load when working on… | Reference |
| --- | --- |
| Locating CLI/exporter/MCP binaries, `celesta init` & templates, npm packages, TypeScript checking | [setup.md](references/setup.md) |
| Entry file, `prepare()`, common layer/3D/filter props, `Composition`, `Rect`, `Group`/`Mask`, `Theme`/`definePalettes`, `Static`, `Instances`, layout (`Center`, `Stack`, `Grid`, `Fit`, `SafeArea`), vertical video, debug guides | [react-core.md](references/react-core.md) |
| `Image`, `Video`, `Audio`, audio fades & `duck`/`duckGroup`, `Font`/`Assets`, `preloadMedia`, `loadAudioSpectrum`, `frameKeyframes` | [media.md](references/media.md) |
| Vector shapes (`Path`, `Line`, `Polyline`, `Circle`, `Ellipse`, `Arrow`, `Triangle`, `Polygon`, `Star`, `Pie`, `Heart`), path geometry/morphing/SVG helpers, `<Lottie>` | [shapes.md](references/shapes.md) |
| Ready-made UI & data components (`Panel`, `Badge`, `PatternBackground`, `FrameChrome`, `TitleCard`, `LowerThird`, `Motion`, `Counter`, `StatCard`, `BarChart`, `Ranking`, `Callout`, `MediaFrame`, `TypewriterText`) | [components.md](references/components.md) |
| Frame hooks, determinism rules, `interpolate`, `interpolateColor`, `Easings`, `spring`, `progress`, `keyframes` (holds, cuts, drift), `Sequence`, `Loop`, `FreezeFrame`, `MotionBlur`, `Trail`, `Stagger`, `useBeat`, `useCue`, `Camera`, timecodes | [animation.md](references/animation.md) |
| Multi-scene structure, rough cuts, `defineScenes`/`Scenes`/`useScene`, `chapters`, `SceneBoundary`, `Series`, `TransitionSeries`, `Transition`, custom transitions | [scenes.md](references/scenes.md) |
| `Text`, `TextStyle`, `Span`, OpenType features, Japanese `lineBreak: 'phrase'`, font stacks & `lang`, `TextReveal`, `useTypewriter`, `useCountUp`, `useTextMetrics`/`measureText`, `TextBox`/`fitText`, emphasis & timed ranges | [text.md](references/text.md) |
| SRT/WebVTT parsing (`parseSubtitles`), `CaptionTrack` (word-by-word highlights, paging), `Subtitles`, `--subtitles` sidecar export, `formatSubtitles` | [subtitles.md](references/subtitles.md) |
| Character portraits (PNG & PSD), `Character`/`CharacterView`/`Dialogue`, `planDialogue`/`DialogueSeries`, custom `subtitle.render`, `subtitlePages`/`paginateSubtitles`, shared speech cues (`resolveSpeechCues`), `resolveSpeechCues`, WAV lip sync, blinking, JSON dialogue | [dialogue.md](references/dialogue.md) |
| Speech synthesis & external voice pipelines: VOICEVOX, SHAREVOX, COEIROINK (`prepareNarration`), AivisSpeech, `SpeechTiming`, `importVoiceFolder`, `matchVoiceLevels`, `duckingVolume` | [speech-plugins.md](references/speech-plugins.md) |
| Syntax-highlighted code, typing reveals, carets, custom line rendering (`@celesta-plugin/code`) | [code.md](references/code.md) |
| Procedural sound effects, ticks, drums, and music as data (`@celesta-plugin/score`) | [score.md](references/score.md) |
| Custom WGSL fragment filters and shader arrays (`@celesta.studio/shader`) | [shader.md](references/shader.md) |
| Seamless loops for Shorts/TikTok/Reels, periodic motion, `loopNoise`, audio tail folding, `--loop` verification | [loops.md](references/loops.md) |
| Quick lookup before writing a custom utility ("Instead of X, use Y") | [helpers.md](references/helpers.md) |
| Seeded random, Perlin/value noise, math, waves, angles, vectors, hex validation (`@celesta.studio/math`) | [math.md](references/math.md) |
| Template inputs (`defineProjectProperties`, `props.json`, `--props`), `<ProjectTimeline />`, `registerComponent` | [project-data.md](references/project-data.md) |
| `.celesta.json` timeline format, rational times, tracks, items, keyframes, validation rules | [project-json.md](references/project-json.md) |
| Plugin discovery, approval, `celesta plugin` CLI, `celesta.config.json`/`celesta.lock`, media plugins (`ffmpeg`, `ffmpeg-x264`), authoring plugins | [plugins.md](references/plugins.md) |
| 3D VRM 1.0 avatars, cameras, lighting, `.vrma` motions, humanoid bone tracks, several avatars in one 3D space with `<Scene3D>` (`@celesta-plugin/celesta-studio.vrm`) | [vrm.md](references/vrm.md) |
| Headless verification: `celesta doctor`, `inspect.mjs` (`--native`, `--loop`, `--psd-layers`), PNG stills, contact sheets, safe-area guides, `--check-quality` | [verify.md](references/verify.md) |
| CLI/MCP video, audio-only, GIF, and still export flags, hardware/x264 encoders, presets, LUFS loudness, `--json` result schema & error codes, headless CPU Vulkan | [export.md](references/export.md) |
| GPU rendering cost model, `<Static>`, `<Instances>`, group-level effects, benchmarking slow spans | [performance.md](references/performance.md) |
| Reading, fixing, replying to, and resolving review threads in `celesta-comments/` | [review.md](references/review.md) |
| Symptom-to-fix lookup for compiler, runtime, JSON, plugin, quality, and export errors | [errors.md](references/errors.md) |
