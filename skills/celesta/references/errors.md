# Error messages, warnings, and fixes

Fast symptom-to-fix lookup. CLI `--json` and MCP failures include `error.code` ([export.md](export.md#json-results)).

## Contents

- [React entries and hooks](#react-entries-and-hooks)
- [Typography, fonts, and inspection](#typography-fonts-and-inspection)
- [Projects (.celesta.json) and properties](#projects-celestajson-and-properties)
- [Export, presets, and plugins](#export-presets-and-plugins)
- [Quality warnings](#quality-warnings)
- [Media, ducking, PSDs, and speech](#media-ducking-psds-and-speech)

## React entries and hooks

| Message | Fix |
| --- | --- |
| `the entry module must have a default export that is a React component` | Add `export default function Root() { … }`. |
| `… must render a single root <Composition> element` / `non-empty string id` / `duplicate …` | Return one `<Composition>`, or a fragment of `<Composition id="…">` elements where every root has a unique non-empty `id`. |
| `<Composition> requires a positive integer fps prop` (or `width`/`height`/`durationInFrames`) | Pass static integers `>= 1` (`Math.ceil(...)` for computed frame counts). |
| `unsupported element <div>; use Celesta's built-in components` / `bare text is only supported inside <Text>` | Replace HTML/DOM tags with `Rect`, `Group`, `Text`, etc., and wrap strings in `<Text>`. |
| `<Text> children must be a string, a number, or an array of those` | Use template literals and `<Span>` only—no other JSX components inside `<Text>` or `<TextBox>`. |
| `… must be called from within a Celesta <Composition>` / `Invalid hook call` | Call `useCurrentFrame()`, `useVideoConfig()`, etc. only inside rendered components, never in `prepare()` or module scope. |
| `interpolate() requires inputRange to be strictly increasing` / `finite input, not NaN` | Sort `inputRange` without duplicates and fix upstream `NaN`/`undefined` arithmetic (`'clamp'` does not mask `NaN`). |
| `interpolateColor() requires #RRGGBB or #RRGGBBAA colors` / `extrapolateLeft must be 'extend' or 'clamp'` | Pass `#RRGGBB` / `#RRGGBBAA` strings (or resolve `<Theme>` colors via `useTheme()`); omit `'identity'`. |
| `<Rect> fill "…" is neither a #RRGGBB or #RRGGBBAA color nor a <Theme> color name` | Fix typo in hex string or `<Theme colors>` key. |
| `Could not resolve "<pkg>"` | Install third-party npm packages in the project (`pnpm add <pkg>`). Never npm-install `react`, `@celesta.studio/*`, or `@celesta-plugin/*`. |
| `@celesta.studio/react does not export Circle; import it from @celesta.studio/shapes` | Import from the named package, or run `node <skill>/scripts/migrate-packages.mjs <folder>`. |
| `warning: nondeterministic_render: the entry calls Math.random() …` | Replace `Math.random()` / `Date.now()` / `new Date()` during render with `random(seed)` / `noise(seed, t)` (`@celesta.studio/math`) and `useCurrentFrame()`. |
| `scene "<id>" (<name>) threw while rendering: <err>` | Fix the exception inside that `<Scenes>` / `<Series>` / `<TransitionSeries>` / `<SceneBoundary>` component. |
| `<Static> cannot contain <video>` (or `<audio>`, `<sequence>`, …) | Move time-varying or media elements outside `<Static>`. |

## Typography, fonts, and inspection

| Message | Fix |
| --- | --- |
| `UNSUPPORTED inspection: inspect.mjs cannot shape text…` (exit `2`) | Rerun with `node <skill>/scripts/inspect.mjs entry.tsx --native <Celesta-export>` or use MCP `inspect` / PNG export. |
| `<TextBox> text "…" does not fit W×H … even at minFontSize N` | `overflow="error"` triggered: shorten copy, enlarge box, raise `maxLines`, or lower `minFontSize`. |
| `warning: font family "X" (weight N) is not installed or loaded` | Load the font inside `<Assets><Font … /></Assets>` and use its internal family name (not filename or `'sans-serif'`). |
| `warning: font family "X" … has no glyph for "…"` | Add missing characters to `<Font google text="…" />`, add a CJK family in a font stack `['Inter', 'Noto Sans JP']`, or set `fontFallback="loaded"`. |

## Projects (`.celesta.json`) and properties

| Message | Fix |
| --- | --- |
| `invalid project JSON: …` | If source is `.tsx`, add `--react`. Otherwise fix strict JSON syntax or camelCase field names. |
| `invalid project: tracks[0]…` (`project_validation`) | Fix every `{ path, message }` issue against [project-json.md](project-json.md#validation-rules). |
| `invalid project properties:` (`invalid_properties`) | Match `defineProjectProperties()` types/options, declare missing keys, and ensure local `path` files exist. |
| `project property "key" was read at module scope` | Read properties inside `prepare()` (`getProjectProperty`) or render (`useProjectProperty`), not module top level. |
| `<ProjectTimeline /> requires evaluated project layers` / `missing component` | Pass `--react entry.tsx --project file.celesta.json` and ensure `registerComponent` names match JSON `component` items. |

## Export, presets, and plugins

| Message | Fix |
| --- | --- |
| `video export requires non-zero even dimensions` (`unsupported_dimensions`) | Use even `width` and `height` (e.g. `1920×1080`). |
| `no muxer writes .<ext> files` (`unsupported_output`) | Add `--frame` / `--frames` / `--every` for `.png`/`.jpg`/`.webp`, or ensure the `ffmpeg` media plugin is available (`CELESTA_PLUGIN_PATH` in source builds). |
| `<plugin/id> is unavailable` (`component_unavailable`) | Run `--list-components --check`. On Linux, if neither NVENC nor VA-API is available, install `ffmpeg-x264` for MP4 (or export `.mov`/`.webm`); if unapproved, allow in app or pass `--allow-plugin`. |
| `unknown preset "<name>"` (`unknown_preset`) | Check `export-presets.json` case-sensitively. For x264 speed presets, pass `--video-encoder ffmpeg-x264/libx264 --video-option preset=<name>`. |
| `plugins_unsatisfied` / `celesta.lock …` | Run `celesta plugin install` (or `celesta plugin update` if Celesta minor version changed, with user agreement). Never hand-edit `celesta.lock`. |

## Quality warnings

Reported in `quality` / `codedWarnings` (and exit `1` under `--check-quality`): `flashing`, `red_flashing`, `low_contrast_text`, `short_scene`, `short_shot`, `blank_first_frame`—see [verify.md](verify.md#quality-gate-flashing-contrast-and-pacing---check-quality) for exact thresholds and fixes.

## Media, ducking, PSDs, and speech

| Message | Fix |
| --- | --- |
| `no_decoder` / `unsupported_media` | Ensure `ffmpeg` media plugin can run, or transcode unsupported input to H.264/AAC MP4 or PCM WAV. |
| `not a RIFF/WAVE file` / `could not analyze …` | `loadLipSync` and `matchVoiceLevels` require local uncompressed PCM/float WAV (`ffmpeg -i in.mp3 -c:a pcm_s16le out.wav`), or set `voiceLevel: false`. |
| `<Audio> duck.to must be …` | Keep `duck.to` in `0..1` (or `{ db }` `<= 0`), times `>= 0`, and `duck.under` non-empty. |
| `PSD asset … has no layer …` / `favorite "x" not found` | Check exact `/` layer paths via `node <skill>/scripts/inspect.mjs --psd-layers file.psd` and valid `.pfv` favorite names. |
| `prepareNarration(): … failed at audio_query` | Start the local speech engine (`VOICEVOX :50021`, `SHAREVOX :50025`, `COEIROINK :50032`) or check `baseUrl`. |
| `prepareNarration(): … failed at accent_phrases: … answered 400: …` | Fix the line's `kana`: every accent phrase needs exactly one ASCII `'` (after the last mora for a flat phrase), katakana only, phrases split by `/` or `、`. |
| `prepareNarration(): … failed at prosody: prosody[N]: …` | `matches K times … add \`nth\``: add `nth` (from 1, or `'all'`) or lengthen `match`. `is not in the reading '…'`: take `match` from that reading (whole moras, katakana). A pitch `would be … keep it above 0`: use a smaller negative `pitch`. |
