# CLI-only Release Archives Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Attach CLI-only archives for macOS arm64 and Windows x64 to every release (Linux x64 already has one) and keep a `celesta-cli` Homebrew formula current.

**Architecture:** The CLI archives are assembled from the same builds the app packages use (`package-macos.py`, `package-windows.ps1`), uploaded by `package-build.yml`, and attached by `package.yml`'s release job. The `Update Homebrew tap` job renders the formula from a template in this repository. Runtime discovery resolves links so a Homebrew-linked `celesta` finds its bundled runtime.

**What was built differs from the tasks below in places:** the formula lives in celesta-studio/homebrew-tap rather than as a template here, and the release job sets its version and digests. See `docs/handoff/2026-12-14-cli-release-archives.md`.

**Tech Stack:** Python 3 (packaging scripts, `unittest`), PowerShell 7, Rust (`cargo test`), GitHub Actions, Homebrew Ruby DSL.

**Spec:** `docs/handoff/2026-12-14-cli-release-archives.md`

## Global Constraints

- Asset names: `Celesta-<v>-macos-arm64-cli.tar.gz`, `Celesta-<v>-windows-x64-cli.zip`; the Linux asset `Celesta-<v>-linux-x64.tar.gz` keeps its name. Each archive's top folder is its name without the extension.
- Formula: `Formula/celesta-cli.rb` in `celesta-studio/homebrew-tap`, class `CelestaCli`; macOS arm64 (`depends_on macos: :tahoe`, same as the cask) and Linux x64 only.
- No change to the app DMG, the app ZIP/installer, or `Casks/celesta.rb` behavior.
- Only a stable release updates the tap (existing `prerelease == 'false'` gate).
- Rust toolchain 1.100.1; Python tests run with `python3 -B -m unittest`.
- Never amend commits; commit signing goes through 1Password (ask the user to unlock on "failed to fill whole buffer").

## Review Focus

- `celesta` reached through a symlink (Homebrew `bin/`) on macOS must use `runtime/` beside the link target, not PATH's `node` → Task 1 test.
- A release where one of the three tap assets is missing or has no digest must fail before a tap token is created, and leave the tap untouched → Task 4 test.
- An older stable release run after a newer one must not downgrade the formula or the cask → Task 4 test.
- The macOS CLI tarball moved to another folder must still find its FFmpeg plugin libraries (no absolute or `@executable_path/../Frameworks` paths to the app) → Task 2 `validate_dependencies` over the staged folder.
- The Windows CLI ZIP extracted elsewhere must run `celesta doctor` without the app installed → Task 3 smoke step.

---

### Task 1: Resolve links before locating the bundled runtime

**Files:**
- Modify: `crates/react-bridge/src/runtime.rs`

**Interfaces:**
- Produces: `runtime_paths()` behaves as today for direct paths; for a symlinked executable it uses the link target's folder.

- [ ] **Step 1: Write the failing test** (`#[cfg(unix)]`) `a_linked_executable_uses_the_runtime_beside_its_target`: in a tempdir make `install/bin/celesta` (empty file), `install/bin/runtime/`, and `links/celesta -> ../install/bin/celesta`; assert `super::paths_for(Some(&installed_executable(&link)), Path::new("build")) == (install_bin.join("runtime/node"), install_bin.join("runtime/react/dist/cli.js"))` where paths are compared after canonicalizing the tempdir root (macOS `/var` → `/private/var`).
- [ ] **Step 2: Run** `cargo test -p celesta-react-bridge runtime::tests` — expect a compile failure (`installed_executable` missing).
- [ ] **Step 3: Implement** `fn installed_executable(executable: &Path) -> PathBuf` (canonicalize, falling back to the input) and call it in `runtime_paths()` on `current_exe()`. Update the doc comment.
- [ ] **Step 4: Run** `cargo test -p celesta-react-bridge` — PASS; `cargo clippy -p celesta-react-bridge --all-targets -- -D warnings` clean.
- [ ] **Step 5: Commit** `Resolve links before locating the bundled runtime`.

### Task 2: macOS CLI archive

**Files:**
- Create: `scripts/package-macos-cli.py`
- Modify: `scripts/package-macos.py` (only if a helper needs a parameter, e.g. `validate_dependencies` root), `scripts/test_package_macos.py`, `.github/workflows/package-build.yml`, `.github/workflows/ci.yml` (unittest list if a new test file is added)

**Interfaces:**
- Consumes: `package-macos.py` helpers `run`, `download`, `macho_files`, `plugin_program`, `bundle_libraries`, `validate_dependencies`, `collect_licenses`, `collect_formula_notices`, `library_formulas`, `cargo_build_env`, `notarize`, `STANDARD_NATIVE_FORMULAS`; the release binaries in `target/aarch64-apple-darwin/release/{celesta,celesta-exporter}` built by `package-macos.py` in the same job.
- Produces: `target/packages/Celesta-<v>-macos-arm64-cli.tar.gz`; function `cli_archive_name(version: str, arch: str) -> str` returning `f"Celesta-{version}-macos-{arch}-cli"`.

- [ ] **Step 1: Write tests** in `scripts/test_package_macos.py` (loading the new module by path as the existing file loads `package-macos.py`): `test_cli_archive_name` (`"0.12.0", "arm64"` → `"Celesta-0.12.0-macos-arm64-cli"`), and `test_cli_dependencies_stay_in_the_archive`: a fake `otool -L` listing with `@executable_path/../Frameworks/libfoo.dylib` for `bin/celesta` raises `RuntimeError` when `validate_dependencies` is rooted at the staged folder without that file.
- [ ] **Step 2: Run** `python3 -B -m unittest scripts/test_package_macos.py` — FAIL.
- [ ] **Step 3: Implement** `scripts/package-macos-cli.py` with `main()` taking `--version` (required form as `package-macos.py`), `--node-version` (default `26.15.0`), `--sign-identity`, `--notary-profile`. Layout: `bin/{celesta,celesta-exporter}`, `bin/runtime/{node,NODE-LICENSE,react/}` (stage with `scripts/stage-react-runtime.mjs`; esbuild stays in `react/node_modules`), `lib/celesta/plugins/{ffmpeg,avfoundation}` built with `scripts/plugins/build.mts --distribution --target aarch64-apple-darwin`, FFmpeg libraries into the plugin's `Frameworks/` via `bundle_libraries`, `licenses/` via `collect_licenses` + `collect_formula_notices(required=STANDARD_NATIVE_FORMULAS)`. Fail if `celesta`, `celesta-exporter`, `node`, or esbuild link any non-system library (they must need no `Frameworks/`). Every Mach-O passes `lipo -verify_arch` and `validate_dependencies` rooted at the staged folder. Sign each Mach-O (`--options runtime --timestamp` with an identity; node with `packaging/macos/node-entitlements.plist`; ad hoc `-` otherwise). With `--notary-profile`, `ditto -c -k --keepParent` the folder to a ZIP in the stage and `notarize` it. Then `tar -czf` the folder; refuse to overwrite an existing archive. Clear group/other write bits as `package-linux.py` does.
- [ ] **Step 4: Run** the unittest — PASS. Then locally: `python3 scripts/package-macos.py --version 0.0.0 && python3 scripts/package-macos-cli.py --version 0.0.0` (PKG_CONFIG_PATH to Homebrew ffmpeg@8), extract to `/tmp`-style scratch, move the folder, `PATH=/usr/bin:/bin <moved>/bin/celesta doctor --json` exits 0, and `celesta export --react packages/cli/examples/title.tsx --to 0.1 title.mov` writes a non-empty file. Also run it through a symlink in another folder.
- [ ] **Step 5: Wire CI** in `package-build.yml` macOS job: after `Build package`, run `package-macos-cli.py` with the same `--version` and signing arguments; upload artifact `celesta-cli-macos-${{ matrix.arch }}` with `target/packages/Celesta-*-macos-${{ matrix.arch }}-cli.tar.gz` when `inputs.release`. Add a `macos-cli-smoke` step in the same job (not release-gated) running the moved-folder `doctor --json` and short export from Step 4.
- [ ] **Step 6: Commit** `Package the CLI alone for macOS`.

### Task 3: Windows CLI ZIP

**Files:**
- Modify: `scripts/package-windows.ps1`, `.github/workflows/package-build.yml`

**Interfaces:**
- Consumes: the staged `$package` folder the script already builds.
- Produces: `target/packages/Celesta-<v>-windows-x64-cli.zip`.

- [ ] **Step 1: Implement** after the app ZIP: a second stage folder `Celesta-$Version-windows-x64-cli` holding `celesta.exe` (from `target/release/celesta.exe`), `celesta-exporter.exe`, the CRT DLLs, and copies of `$package/{runtime,plugins,licenses,README.md}`; run `node.exe scripts/test-package.mjs` only for the app (unchanged); `Compress-Archive` with the 1980 timestamp fix already applied; refuse an existing output like the app ZIP.
- [ ] **Step 2: Wire CI**: add the CLI ZIP to the `celesta-windows-x64` artifact paths. Add a step (always, not release-gated) that extracts the CLI ZIP to `$env:RUNNER_TEMP/cli-moved`, runs `celesta.exe doctor --json` and the short `title.tsx` export from there with `PATH` reduced to `System32`, and checks the MOV is non-empty.
- [ ] **Step 3: Verify** with a manual `ci.yml` run on the branch (Windows cannot be built locally here): the step passes and the artifact lists the CLI ZIP.
- [ ] **Step 4: Commit** `Package the CLI alone for Windows`.

### Task 4: Homebrew formula and tap update

**Files:**
- Create: `packaging/homebrew/celesta-cli.rb`, `scripts/update-homebrew-tap.py`, `scripts/test_update_homebrew_tap.py`
- Modify: `.github/workflows/package.yml` (`update-homebrew`), `.github/workflows/ci.yml` (unittest list)

**Interfaces:**
- Produces: `release_digests(release: dict, version: str) -> dict[str, str]` keyed `"dmg"`, `"macos-cli"`, `"linux-cli"`; `update_cask(source: str, version: str, sha256: str) -> str | None` (None = leave unchanged); `render_formula(template: str, version: str, macos_sha256: str, linux_sha256: str) -> str`; `main()` with subcommands `digests <release.json> <version>` (prints `name=sha` lines for `$GITHUB_OUTPUT`) and `update <tap dir> <version> <dmg> <macos-cli> <linux-cli>`.

- [ ] **Step 1: Write tests**: digests are read only from a non-draft, non-prerelease release whose three assets are each uploaded once with `sha256:<64 hex>` (missing, duplicate, incomplete, invalid, draft, prerelease → `SystemExit`); `update_cask` keeps today's behavior (older → None, equal/identical → None, malformed → `SystemExit`); `render_formula` output contains `version "0.12.0"`, both URLs `.../v#{version}/Celesta-#{version}-macos-arm64-cli.tar.gz` and `...-linux-x64.tar.gz`, both digests, and no placeholder; an existing `Formula/celesta-cli.rb` with a newer version is not downgraded; `ruby -c` passes on the rendered file when `ruby` exists (`skipUnless`).
- [ ] **Step 2: Run** `python3 -B -m unittest scripts/test_update_homebrew_tap.py` — FAIL.
- [ ] **Step 3: Implement** the template (placeholders `@VERSION@`, `@MACOS_SHA256@`, `@LINUX_SHA256@`; `desc "Command-line renderer for Celesta video compositions"`, `homepage "https://celesta.natsuneko.cat/en/"`, `license any_of: ["MIT", "Apache-2.0"]`, `on_macos`/`on_linux` blocks with `depends_on arch:` and url/sha256, `depends_on macos: :tahoe`, `install` → `libexec.install Dir["*"]; bin.install_symlink libexec/"bin/celesta", libexec/"bin/celesta-exporter"`, `test` → `assert_match version.to_s, shell_output("#{bin}/celesta --version")`) and the script; port the cask logic from the workflow unchanged.
- [ ] **Step 4: Run** the unittest — PASS; `ruby -c` on a rendered formula; `brew style` on it if available.
- [ ] **Step 5: Workflow**: `update-homebrew` checks out this repository (sparse: `scripts/update-homebrew-tap.py`, `packaging/homebrew`) into `celesta/`, replaces the digest step with `gh api …/releases/tags/$RELEASE_TAG > release.json; python3 celesta/scripts/update-homebrew-tap.py digests release.json "$VERSION" >> "$GITHUB_OUTPUT"` (before the token step), and the update step with the `update` subcommand, then `git add -- Casks/celesta.rb Formula/celesta-cli.rb` and commit `chore: update Celesta to $RELEASE_TAG`. Run `node scripts/check-actions-lock.mts` and actionlint (excluding the known `concurrency.queue` diagnostic).
- [ ] **Step 6: Release wiring**: confirm `package.yml`'s `release` job attaches the new artifacts (it downloads all with `merge-multiple`); no change expected.
- [ ] **Step 7: Commit** `Keep a celesta-cli Homebrew formula with each release`.

### Task 5: Docs and Skill

**Files:**
- Modify: `packages/website/content/{en,ja}/docs/01-(getting-started)/01-installation.md`, `packages/website/content/{en,ja}/docs/06-(more)/06-headless-linux.md`, `skills/celesta/SKILL.md` (where it covers installing the CLI), `skills/celesta/scripts/inspect.mjs`, `docs/handoff/2026-12-14-cli-release-archives.md`

- [ ] **Step 1: inspect.mjs**: the PATH search for `celesta-exporter` (`linuxPath`) covers every system (`celesta-exporter.exe` on Windows). Verify by running `node skills/celesta/scripts/inspect.mjs packages/cli/examples/title.tsx --frames 0` with only an extracted CLI archive's `bin` on PATH: output names that `celesta-exporter (found)`.
- [ ] **Step 2: Guides (en and ja)**: an "Install only the CLI" section in installation: Homebrew (`brew install celesta-studio/tap/celesta-cli`, upgrade, uninstall), the three archives with their names and what to keep together, and that the Linux archive is the same one the headless guide uses.
- [ ] **Step 3: Handoff note**: append implementation details and the checks actually run (local macOS archive, CI run URL, tests), plus the remaining manual steps (tap README; first stable release verifies the formula with `brew install` and `brew test`).
- [ ] **Step 4: Verify** `pnpm --filter @celesta.studio/website run build` (or the site's check script) passes.
- [ ] **Step 5: Commit** `Document installing the CLI alone`.
