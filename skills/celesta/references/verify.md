# Headless verification without the GUI

Run checks from fastest to most thorough. **Never claim a video "looks right" unless you rendered PNG stills or a contact sheet and visually inspected the images.**

| Check | Tool | Proves |
| --- | --- | --- |
| Runtime, GPU, plugins, and decoders ready | `celesta doctor --json [source out.png]` | Environment & plugin lock health |
| Entry loads, `prepare()` runs, layer tree, audio spans, missing local files | MCP `inspect` or `node <skill>/scripts/inspect.mjs` | Scene evaluation & timing (not pixels/fonts) |
| TypeScript props and imports | `npx tsc --noEmit -p .` | Static type safety |
| Exact rendered pixels, font fallback/glyph warnings | MCP `render_frames` or `Celesta-export --frame/--frames` | Visual layout, typography, shaders |
| Pacing and layout across the whole film | MCP `contact_sheet` or `Celesta-export --every N --contact-sheet` | End-to-end visual continuity |
| Vertical social UI clearance | `--debug-guides` with `<DebugOverlay safeArea="vertical-social" />` | Copy stays inside safe area |
| Seamless loop continuity (`frame N === frame 0`) | `inspect.mjs --loop` (MCP `inspect` `loop: true`) + seam contact sheet | Zero seam jump |
| Photosensitive flashing, WCAG contrast, `<1 s` shots, blank frame 0 | MCP `check_quality` or `Celesta-export --check-quality` | Pixel- & layer-level safety/readability |
| Encoded streams, audio mix, container duration | Short `--from`/`--to` export + `ffprobe` | Muxed audio & video streams |

## Contents

- [inspect.mjs and native text shaping (--native)](#inspectmjs-and-native-text-shaping---native)
- [PNG still frames (render_frames)](#png-still-frames-render_frames)
- [Contact sheets (contact_sheet)](#contact-sheets-contact_sheet)
- [Vertical safe-area verification](#vertical-safe-area-verification)
- [Seamless loop, JSON project, and audio checks](#seamless-loop-json-project-and-audio-checks)
- [Quality gate: flashing, contrast, and pacing (--check-quality)](#quality-gate-flashing-contrast-and-pacing---check-quality)

## `inspect.mjs` and native text shaping (`--native`)

Evaluates a React entry using Celesta's exact bundler and runtime protocol without rendering GPU pixels:

```sh
node <skill>/scripts/inspect.mjs film.tsx                        # frames 0, middle, last
node <skill>/scripts/inspect.mjs film.tsx --frames 0,45,-1       # -1 = last frame
node <skill>/scripts/inspect.mjs film.tsx --every 1 --timeout 600 # every frame of a long video
node <skill>/scripts/inspect.mjs film.tsx --composition portrait --props-file variants/a.json
node <skill>/scripts/inspect.mjs film.tsx --loop                 # compare frame N/N+1 vs 0/1
node <skill>/scripts/inspect.mjs --psd-layers ./hana.psd         # list PSD layer paths
```

- **Exit codes:** `0` clean, `1` load/render error or `MISSING FILE`, `2` `UNSUPPORTED inspection` (text measurement needed without a native exporter).
- **MCP `inspect` cap:** MCP `inspect` evaluates at most **1,000 frames** per call (`timeout` default `180` s). Use `inspect.mjs --every 1` in a shell for videos exceeding 1,000 frames.
- **Measured text (`--native`):** Entries using `useTextMetrics`, `measureText`, `TextBox`, `useFitText`, `fitText`, `<Badge>`, `<Callout>`, `<StatCard>`, `<BarChart>`, `<TitleCard>`, `<LowerThird>`, `<TypewriterText>`, `<CaptionTrack highlight>`, `<TextReveal maxWidth>`, `@celesta-plugin/code`, or `subtitle.render` `metrics` require native font shaping via `Celesta-export --inspect`. `inspect.mjs` auto-detects `Celesta-export` in standard install and `target/{release,debug}` paths (`native: <path> (found)`), or pass `--native <path-to-Celesta-export>` explicitly.
- Companion timelines (`<ProjectTimeline />`) require the Rust project evaluator; verify them directly with PNG exports passing `--project`.

## PNG still frames (`render_frames`)

Always inspect real pixels as **lossless PNG** (`.jpg`/`.webp` blur fine text edges) written to scratch paths (`/tmp/celesta-*.png`), and read `warnings` in the `--json` output for missing fonts or missing glyphs:

```sh
Celesta-export --json --overwrite --react film.tsx --frames 0,89,90,149 /tmp/celesta-check.png
Celesta-export --json --overwrite project.celesta.json --frame 0 /tmp/celesta-project.png
```

- Single `--frame` writes the exact filename; multiple frames write `celesta-check-000000.png`, `celesta-check-000089.png`, … (always read exact paths from JSON `outputs`).
- `--every <n>` samples `0, n, 2n, …` plus the final frame (combinable with `--from`/`--to`, max 1,000 separate images; `--frame`/`--frames` cannot combine with `--from`/`--to`).

## Contact sheets (`contact_sheet`)

Renders up to 400 sampled frames (max `16384×16384` px) into one labeled grid PNG (`#frame HH:MM:SS:FF`):

```sh
Celesta-export --json --overwrite --react film.tsx --every 150 --contact-sheet /tmp/celesta-sheet.png
Celesta-export --json --overwrite --react film.tsx --every 10 --from 20 --to 30 \
  --contact-sheet --columns 4 --tile-width 480 /tmp/celesta-span.png
```

- If individual frames throw during evaluation/rendering, the contact sheet **still writes** with dark-red `FAILED` tiles and exits `1` with `error.code === "frames_failed"` and `error.failedFrames` listing each `{ frame, code, message }`. Fix those frames and re-verify with `--frame <n>`.

## Vertical safe-area verification

1. Render `<DebugOverlay safeArea="vertical-social" />` as the topmost child of `<Composition>`.
2. Export stills or a contact sheet with `--debug-guides` (`debugGuides: true` in MCP) and confirm all text, captions, logos, and faces stay inside the outline throughout entrances, zooms, and shakes.

## Seamless loop, JSON project, and audio checks

- **JSON project:** Rendering `--frame 0` validates the entire `.celesta.json` schema and asset references on load.
- **Audio streams:** Stills skip audio mixing. Export a short `--from 0 --to 3` `.mov` or `.wav` and inspect streams/duration with `ffprobe -v error -show_entries format=duration:stream=codec_type,codec_name -of json`.

## Quality gate: flashing, contrast, and pacing (`--check-quality`)

Run before final delivery (renders every frame without writing an output file; exits `1` on any finding):

```sh
Celesta-export --json --react film.tsx --check-quality
```

| `quality[].code` | Source | Threshold & fix |
| --- | --- | --- |
| `flashing` | Pixels | `> 3` luminance flashes/sec across `> 25%` of a `1/3 × 1/3` window (WCAG 2.3.1 seizure hazard). Slow flashes to `<= 3/s`, shrink area, or reduce contrast delta. |
| `red_flashing` | Pixels | Saturated red flashing `> 3/s`. Eliminate red strobes. |
| `low_contrast_text` | Layers & pixels | Glyph contrast `< 4.5:1` (`< 3:1` for large text `>= 24 px` / `18.66 px` bold at 1080p). Increase text/background contrast or add a `<Panel>`, `stroke`, or `shadow`. |
| `short_scene` | Layers | Top-level chapter or JSON video item `< 1 s`. Lengthen or merge. |
| `short_shot` | Pixels | Hard-cut visual shot lasting `< 1 s`. Hold longer or use a transition. |
| `blank_first_frame` | Layers & pixels | Frame `0` (video thumbnail) shows only flat background. Start title/subject visible at frame `0`. |
