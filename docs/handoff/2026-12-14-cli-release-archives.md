# CLI-only release archives and the Homebrew formula

## Intent

CI, headless and server machines, and agents need the `celesta` command
without the editor. Each release attaches a CLI-only archive for every
supported system, and the Homebrew tap installs the CLI as a formula.

## Goals and non-goals

- Goals: a CLI-only archive for macOS arm64, Linux x64 (exists), and
  Windows x64; `brew install celesta-studio/tap/celesta-cli` on macOS
  arm64 and Linux x64; the release workflow keeps the formula current.
- Non-goals: Windows installers, Scoop or winget manifests, Intel Macs,
  Linux arm64, building the formula from source.
- Anti-goals: changing the app packages or the `celesta` cask; a CLI that
  silently falls back to the user's own Node.js when its runtime is missing.

## Approaches

1. **Binary formula `celesta-cli` in the existing tap, from the release
   archives (chosen).** No name clash with the `celesta` cask, so the app
   and the CLI can be installed side by side.
2. Formula named `celesta`, same as the cask: shorter, but
   `brew install celesta-studio/tap/celesta` becomes ambiguous.
3. Source formula: needs Rust, Node.js, pnpm, and an FFmpeg build at install
   time; not practical.

## Design

### Archives

| System | Asset | Top folder |
| --- | --- | --- |
| macOS arm64 | `Celesta-<v>-macos-arm64-cli.tar.gz` | `Celesta-<v>-macos-arm64-cli/` |
| Linux x64 | `Celesta-<v>-linux-x64.tar.gz` (unchanged) | `Celesta-<v>-linux-x64/` |
| Windows x64 | `Celesta-<v>-windows-x64-cli.zip` | `Celesta-<v>-windows-x64-cli/` |

- macOS and Linux: `bin/{celesta,celesta-exporter}`, `bin/runtime/`
  (Node.js, the React runtime with its esbuild), and the standard FFmpeg
  plugin under `lib/celesta/plugins/ffmpeg` (its libraries in the plugin's
  own `Frameworks/` on macOS). macOS also bundles the AVFoundation plugin
  there, as the app does. Licenses as each system's app package has them.
- Windows: `celesta.exe`, `celesta-exporter.exe`, the MSVC CRT DLLs,
  `runtime/`, `plugins/{ffmpeg,mediafoundation}`, `licenses/`, README; the
  same files as the app ZIP without the editor and the MCP server, under
  their source build names.
- macOS signs every Mach-O file with the Developer ID (hardened runtime,
  Node.js with its entitlements), notarizes a ZIP of the folder, and ships
  the tarball (a tarball cannot carry a stapled ticket; Homebrew's formula
  downloads are not quarantined, and Gatekeeper checks a direct download's
  notarization online).

### Runtime discovery

`crates/react-bridge/src/runtime.rs` looks for `runtime/` beside the
running executable without resolving links. Homebrew links
`$(brew --prefix)/bin/celesta` to the keg, and macOS reports the link's
path, so the bundled runtime was not found. It resolves links first, as
plugin discovery already does.

### Homebrew

- `packaging/homebrew/celesta-cli.rb` is the formula template, with the
  version and the two SHA-256 digests to fill in. The `Update Homebrew
  tap` job reads the digests of the DMG and the two CLI archives from the
  published release, updates the cask as before, and writes
  `Formula/celesta-cli.rb` from the template (so the tap needs no manual
  first commit). The logic moves from inline workflow Python to
  `scripts/update-homebrew-tap.py` with unit tests.
- The formula installs the archive into `libexec` and links
  `celesta` and `celesta-exporter` into `bin`; `test` runs
  `celesta --version`.

### Docs

- User guide (en/ja) installation pages, the tap README text (job writes
  only the formula; the README change is a manual tap edit, listed below),
  and the Celesta Agent Skill's install notes. `skills/celesta/scripts/inspect.mjs`
  finds `celesta-exporter` on `PATH` on every system, not only Linux.

## Left to the builder

- Smoke tests for the macOS and Windows archives in `package-build.yml`
  (moved folder, `celesta doctor --json`, a short export), as the Linux one.

## Manual steps after merge

- Edit the tap README to document `celesta-cli`.
