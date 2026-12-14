# Setup: tools, projects, dependencies, TypeScript

## Contents

- [Find the Celesta tools](#find-the-celesta-tools)
- [Use the Celesta MCP server](#use-the-celesta-mcp-server)
- [Create a React project](#create-a-react-project)
- [npm dependencies](#npm-dependencies)
- [Type-check](#type-check)
- [Desktop app behavior](#desktop-app-behavior)

## Find the Celesta tools

| Install | Unified CLI (`celesta`) | Exporter (`Celesta-export`) | MCP server | Bundled Node.js & runtime (`cli.js`) |
| --- | --- | --- | --- | --- |
| macOS app | `/Applications/Celesta.app/Contents/MacOS/Celesta-cli` | `…/Contents/MacOS/Celesta-export` | `…/Contents/MacOS/Celesta-mcp` | `…/Contents/Helpers/node`, `…/Contents/Resources/react/dist/cli.js` |
| Windows installer | `%LOCALAPPDATA%\Programs\Celesta\Celesta-cli.exe` | `…\Celesta-export.exe` | `…\Celesta-mcp.exe` | `…\runtime\node.exe`, `…\runtime\react\dist/cli.js` |
| Windows portable ZIP | `<extracted>\Celesta-cli.exe` | `…\Celesta-export.exe` | `…\Celesta-mcp.exe` | `…\runtime\node.exe`, `…\runtime\react\dist/cli.js` |
| Homebrew `celesta-cli` or `celesta-cli@beta` (macOS Apple Silicon, Linux x86_64) | `celesta` on PATH | `celesta-exporter` on PATH | — | `$(brew --prefix celesta-cli)/libexec/bin/runtime/node` (or `celesta-cli@beta`), `…/runtime/react/dist/cli.js` |
| macOS CLI archive (`macos-arm64-cli.tar.gz`) | `<extracted>/bin/celesta` | `…/bin/celesta-exporter` | — | `…/bin/runtime/node`, `…/bin/runtime/react/dist/cli.js` |
| Windows CLI ZIP (`windows-x64-cli.zip`) | `<extracted>\celesta.exe` | `…\celesta-exporter.exe` | — | `…\runtime\node.exe`, `…\runtime\react\dist/cli.js` |
| Linux x86_64 archive (glibc 2.35+) | `<extracted>/bin/celesta` | `…/bin/celesta-exporter` | `…/bin/celesta-mcp` | `…/bin/runtime/node`, `…/bin/runtime/react/dist/cli.js` |
| Linux Docker image | `docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" celesta-exporter` | `… celesta-exporter export …` | `--entrypoint /opt/celesta/celesta-mcp` | inside image (`/opt/celesta`) |
| Source checkout | `cargo run -p celesta-cli --release --` | `cargo run -p celesta-exporter --release --` | `target/release/celesta-mcp` | `node` on PATH, `packages/cli/dist/cli.js` |

- **Unified CLI vs standalone exporter:** `celesta` (`Celesta-cli` in macOS/Windows bundles) provides `init`, `templates`, `plugin`, `doctor`, `info`, and `export`. `celesta export …` accepts the exact same flags as `Celesta-export` (`celesta-exporter`). Examples across this skill write `celesta` or `Celesta-export`; substitute the path on the host machine.
- Installers and archives do not modify `PATH` (Homebrew links `celesta` and `celesta-exporter` into its `bin`); quote full executable paths (in PowerShell: `& "C:\…\Celesta-cli.exe" …`). The CLI archives and the Homebrew formula have no editor and no MCP server.
- **Preflight check:** Run `celesta doctor --json` to verify Node.js, the staged React runtime, and GPU drivers without rendering, or `celesta doctor --json --react film.tsx --frame 0 out.png` to also verify project plugins and media decoders (never writes `out.png`).
- **Source checkouts** require building the React runtime once (`pnpm install && pnpm run build:runtime`) and, for video/audio decoding or encoding, building the media plugin (`node scripts/plugins/build.mts plugins/ffmpeg` and `export CELESTA_PLUGIN_PATH="$PWD/plugins/dist"`).
- If no installation is found at the paths above, ask the user for their Celesta path.

## Use the Celesta MCP server

When `Celesta-mcp` tools are available in your environment, prefer them over shell commands: they return rendered images directly into your context and need no binary path discovery.

Registering with Claude Code on macOS:

```sh
claude mcp add celesta -- /Applications/Celesta.app/Contents/MacOS/Celesta-mcp
```

| CLI / script task | MCP tool |
| --- | --- |
| `celesta init <folder> [--template <name>]` | `init_project` (`directory`, `template`) |
| `celesta templates` | `list_templates` |
| `node inspect.mjs <entry> [--frames …] [--every …] [--loop] [--timeout …]` | `inspect` (`entry`, `composition`, `frames`, `every`, `loop`, `props`, `propsFile`, `timeout`) |
| `Celesta-export --json … --frame/--frames/--every … out.png` | `render_frames` (`source`, `frames`, `every`, `start`, `end`, `format`, `quality`, `debugGuides`, `muxer`, `videoEncoder`) |
| `Celesta-export --json … --contact-sheet out.png` | `contact_sheet` (`source`, `output`, `frames`, `every`, `columns`, `tileWidth`, `debugGuides`, `quality`) |
| `Celesta-export --json … --check-quality` | `check_quality` (`source`, `composition`, `start`, `end`, `props`, `propsFile`) |
| `Celesta-export --json … out.mp4` (or `.mov`, `.webm`, `.gif`, `.m4a`, `.wav`, `.mp3`, `--subtitles`) | `export_video` (`source`, `output`, `start`, `end`, `preset`, `presetFile`, `muxer`, `videoEncoder`, `audioEncoder`, `loudness`, `truePeak`, `peakHandling`, `loop`, `final`, `subtitles`, `overwrite`) |
| `Celesta-export --list-components [--check]` | `list_components` (`check`) |
| `Celesta-export --describe <plugin/id>` | `describe_component` (`component`) |
| Review threads in `celesta-comments/` | `list_comments`, `reply_to_comment`, `resolve_comment` |
| Skill reference topics | `read_docs` (`topic` omitted lists all topics) |

- Tool arguments use camelCase (`propsFile`, `debugGuides`, `start`/`end` for `--from`/`--to`). A `source` ending in `.json` is treated as a `.celesta.json` project; anything else is a React entry.
- **MCP `inspect` limits:** Evaluates at most **1,000 frames** per call and times out after `timeout` seconds (default `180`, including `prepare()`). To inspect every frame of a video longer than 1,000 frames, run `node <skill>/scripts/inspect.mjs film.tsx --every 1 --timeout 600` in a shell.
- `inspect.mjs --psd-layers <file.psd>` has no MCP equivalent; run it in a shell.
- `read_docs` also takes `project` (a project folder or a file in it; the server's working directory by default) and then lists the Agent Skills of the project's locked plugins as topics. `npx skills add` installs only the core skill; `celesta skills sync` copies the plugins' skills into the project ([plugins.md](plugins.md#agent-skills-from-plugins)).

## Create a React project

Scaffold new projects with `celesta init` rather than writing boilerplate by hand:

```sh
celesta init my-video                        # blank starter (1920x1080, 30 fps, bundled Inter font)
celesta templates                            # list available starter templates
celesta init my-video --template slideshow   # slideshow | ranking | dialogue
```

| Template | Generated structure |
| --- | --- |
| `blank` | `film.tsx` (5 s title card), bundled `fonts/Inter-Regular.woff2` + `inter.css`, `package.json`, `tsconfig.json`, `celesta.config.json`, `.celesta/` type declarations, `.gitignore`. |
| `slideshow` | Title card + photo slides with captions, transitions, and optional BGM (`props.json`, `slides.json`, `assets/`). |
| `ranking` | Animated ranking chart driven by data (`props.json`, `data.json`, `variants/`). |
| `dialogue` | Two-speaker character scene with subtitles and lip sync (`props.json`, `script.json`, `assets/`). |

- Non-`blank` templates generate `props.json` (auto-loaded by preview, export, and `inspect.mjs`) and data files; edit `props.json` and the data file first before customizing `film.tsx`.With `--template`, `celesta init` refuses to run if any target file already exists.
- Re-running `celesta init` (without `--template`) in an existing project refreshes `.celesta/` type declarations and fills in missing starter files without overwriting existing ones.
- Keep `props.json` valid JSON; the desktop app's Properties panel reads and writes the same file.

## npm dependencies

- `react` and all `@celesta.studio/*` packages are supplied by Celesta's runtime. **Never add them to `package.json` or install them from npm.**
- Content plugins (`@celesta-plugin/<id>`) are managed via `celesta plugin add <id>`, never npm.
- Any other third-party npm library (`d3-scale`, `zod`, etc.) is installed normally in the project directory (`pnpm add <pkg>` or `npm install <pkg>`). Preview and export load it with Node.js from its installed folder, so packages that use `__dirname`, `import.meta.url`, dynamic `require`, workers, or native addons (`sharp`) work; its imports of `react` and `@celesta.studio/*` get the runtime's copies.
- The composition's own files are bundled: in them, `import.meta.url`, `import.meta.dirname`, and `require` refer to the entry file's folder, not to each file's.
- Inside the Celesta monorepo, `examples/<name>/` directories are workspace packages: use `pnpm --dir examples/<name> add <pkg>`.

## Type-check

Projects initialized with `celesta init` have a `tsconfig.json` extending `./.celesta/tsconfig.json`, which stages matching types for `@celesta.studio/*`, installed plugins, React, and Node.js:

```sh
npx tsc --noEmit -p .          # or: pnpm typecheck
```

- `.celesta/` is placed at the project root (the nearest ancestor with `celesta.config.json`, or the entry's folder) and refreshed automatically when Celesta opens the project or `celesta init` runs.
- Inside the Celesta monorepo, do not run `celesta init` inside `examples/<name>/`; instead add `{ "extends": "./.celesta/tsconfig.json" }` and run `pnpm run typecheck:examples <name>` from the repository root after `pnpm run build:runtime`.

## Desktop app behavior

- Opening a `.tsx` entry (`Celesta film.tsx` or **File → Open…**) watches the entry, imported modules, stylesheets, `.srt`/`.vtt` captions, and `props.json`, hot-reloading on save.
- `.celesta.json` timelines require **File → Reload** after external edits.
- The desktop app's canvas tools and Properties tab can write supported JSX prop edits back to `.tsx` files and update `props.json`; re-read the entry file before editing if the user has been adjusting layers in the app.
