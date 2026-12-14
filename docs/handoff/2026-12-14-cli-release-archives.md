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

- The formula, like the cask, lives in celesta-studio/homebrew-tap as
  `Formula/celesta-cli.rb`: it is edited there, and this repository keeps
  no copy. The `Update Homebrew tap` job reads the digests of the DMG and
  the two CLI archives from the published release, updates the cask as
  before, and sets the formula's `version` and the `sha256` after each
  archive's `url`. A tap missing either file fails the job. The logic moves
  from inline workflow Python to
  `scripts/update-homebrew-tap.py` with unit tests.
- The formula installs the archive into `libexec` and links
  `celesta` and `celesta-exporter` into `bin`; `test` runs
  `celesta --version`.

### Docs

- User guide (en/ja) installation pages, the tap README text (job writes
  only the formula; the README change is a manual tap edit, listed below),
  and the Celesta Agent Skill's install notes. `skills/celesta/scripts/inspect.mjs`
  finds `celesta-exporter` on `PATH` on every system, not only Linux.

## Implementation

- `crates/react-bridge/src/runtime.rs`: `runtime_paths` resolves links
  (`installed_executable`) before looking for `runtime/`.
- `scripts/package-macos-cli.py` builds the macOS archive from the
  programs `package-macos.py` built (`--skip-build` in CI). It shares
  `package-macos.py`'s helpers; Node.js staging moved into
  `stage_node`. It fails when `celesta`, `celesta-exporter`, Node.js, or
  esbuild link a non-system library (the archive has no `Frameworks/` for
  them), when any Mach-O needs a macOS later than the formula's
  (`FORMULA_MINIMUM_MACOS`, 26.0), and on any dependency outside the folder.
  The tarball is written with `--no-mac-metadata` and `COPYFILE_DISABLE`.
- Homebrew installs a formula from its URL with `fix_dynamic_linkage`:
  on macOS it rewrites every dylib ID in the keg to its `opt/` path and
  re-signs each changed file ad hoc, and the FFmpeg plugin program (Developer
  ID, hardened runtime, library validation) would refuse such libraries. So
  the script gives the plugin's libraries `@rpath/<name>` IDs (programs load
  them by their `@executable_path` load commands, never by ID), the formula
  declares `preserve_rpath`, and packaging fails on any other ID or on an
  absolute rpath (`check_homebrew_keeps`). `otool -L` lists a library's own ID
  first, so the dependency check drops that entry (`dependency_listing`),
  which otherwise took the `@rpath` ID for an unbundled dependency. On Linux Homebrew only
  relativizes symlinks, and the archive has none.
- `runtime_paths` keeps Windows paths as given: there, `canonicalize`
  returns a verbatim `\\?\` path that would reach Node.js and messages.
- `scripts/package-windows.ps1` copies the app staging folder's runtime,
  plugins, and licenses beside `celesta.exe`, `celesta-exporter.exe`, and
  the CRT DLLs into `Celesta-<v>-windows-x64-cli`, and zips it.
- `package-build.yml`: the macOS job builds the CLI archive, then extracts,
  moves, and links it, and runs `doctor --json` and 0.1 s MOV and WebM
  exports (WebM needs the FFmpeg plugin) with
  only the link and `/usr/bin:/bin` on PATH; the Windows job extracts the
  CLI ZIP elsewhere and runs the same with only System32 on PATH. Both run
  on every packaging run; only a release uploads the archives
  (`celesta-cli-macos-arm64`, and the CLI ZIP in `celesta-windows-x64`).
- The formula was added to the tap by celesta-studio/homebrew-tap#1, with
  placeholder version and digests, and the tap README section by
  celesta-studio/homebrew-tap#4. `brew style` rejects `url` directly under
  `on_macos`/`on_linux`, so each sits in `on_arm`/`on_intel`;
  `preserve_rpath` goes after the `on_*` blocks.
- `scripts/update-homebrew-tap.py` (`digests`, `update`) replaces the inline
  workflow Python. `update-homebrew` sparse-checks out the script at the
  release's commit, reads the three digests before creating
  the tap token, and commits the files the script prints as
  `chore: update Celesta to vX.Y.Z`. Neither file is downgraded. A missing
  file, or a formula whose `sha256` lines are not exactly one after each
  archive's `url`, fails the job before either file is written.
- `skills/celesta/scripts/inspect.mjs` looks for `celesta` and
  `celesta-exporter` on PATH on every system, links resolved, for the
  runtime and the native exporter.

## Checks

- `cargo test -p celesta-react-bridge --lib` passes, with
  `a_linked_executable_uses_the_runtime_beside_its_target` (failed before the
  change); clippy and rustfmt are clean.
- `python3 -B -m unittest scripts/test_package_macos.py
  scripts/test_package_media_plugins.py scripts/test_publish_plugins.py
  scripts/test_update_homebrew_tap.py`: 77 tests pass. The tap tests cover
  draft, prerelease, missing, duplicate, incomplete, and invalid assets,
  older and equal releases (no change, no downgrade), malformed files, a
  tap without the formula, and a formula missing a digest or an archive or
  with an extra digest. `CommandTests` run `update` as the job does, in a
  subprocess, and compare the whole cask and formula, so each positional
  digest is pinned to its file and block: swapping the CLI digests, giving
  the cask a CLI digest, or reordering `ASSETS` each fails the suite.
- `brew style` and `ruby -c` accept the formula to commit to the tap, and
  `update_formula` on it changes only `version` and the two `sha256` lines.
- actionlint 1.7.12 reports nothing new in the three workflows (the existing
  diagnostics remain); `node scripts/check-actions-lock.mts` passes.
- macOS, by hand: with the standard LGPL FFmpeg from
  `FFMPEG_VARIANT=standard scripts/build-ffmpeg-linux.sh`,
  `package-macos-cli.py --version 0.0.0` built an 86 MiB archive (minimum
  macOS 26.0) with `bin/{celesta,celesta-exporter,runtime}`,
  `lib/celesta/plugins/{ffmpeg,avfoundation}`, `licenses/`, and README.
  Against Homebrew's GPL `ffmpeg@8` the `--distribution` check refuses, as
  it does for the app. Extracted, moved, and linked elsewhere, `celesta
  --version` ran through the link. `doctor` and an export from the archive
  were not run here: every newly written executable (the official Node.js
  included) hangs at `_dyld_start` when launched from the agent's shell on
  this Mac, so the packaging jobs' smoke steps are the first run of them.
- `inspect.mjs`'s PATH search, run against the linked archive, returns the
  archive's `bin` folder.
- `pnpm --dir packages/website run check`: no new issues. Like every other
  Japanese anchor link, the one to `#cli-だけをインストールする` is
  reported because the checker does not decode non-ASCII anchors.
- `scripts/package-windows.ps1` parses with no errors; the Windows archive
  and its smoke step run only in CI.
- The `@rpath` IDs and the check were run on a copy of the archive's
  libvpx: the old ID was refused, `install_name_tool -id` gave
  `@rpath/libvpx.12.dylib`, and the check accepted it. `brew style` accepts
  the formula with `preserve_rpath`.
- Pending: a manual `CI` run of this branch (macOS and Windows smoke steps,
  and `a_windows_executable_path_stays_as_given`, which only Windows runs),
  and, before the first stable release with these archives, `brew install`
  of a Developer ID-signed macOS archive from a local tap followed by a WebM
  export: no job installs through Homebrew.

## Manual steps after merge

- The formula (celesta-studio/homebrew-tap#1) and the tap README section
  (celesta-studio/homebrew-tap#4) are merged. The formula keeps its
  placeholder version and digests, so `brew install celesta-cli` fails to
  download, until the first stable release after this change.
- After the first stable release with these archives, run
  `brew install celesta-studio/tap/celesta-cli && brew test celesta-cli`
  on macOS and Linux.
