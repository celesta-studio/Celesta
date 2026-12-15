# Windows arm64 FFmpeg packages Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Publish arm64 builds of the two Windows FFmpeg packages and let `setup-ffmpeg` and CI's `plugins` job use them on `windows-11-arm`.

**Architecture:** `ffmpeg-windows.yml` gains an arch dimension (x64, arm64) selected by a dispatch input and cross-compiles arm64 on `windows-latest` with vcpkg. Arm64 packages get their own IDs and pins; `setup-ffmpeg` picks IDs, pins and triplet from `runner.arch`.

**Tech Stack:** GitHub Actions YAML, PowerShell 7, vcpkg 2026.07.29, NuGet / GitHub Packages, Pester 5.

**Spec:** `docs/superpowers/specs/2026-12-15-windows-arm64-ffmpeg-design.md`

## Global Constraints

- x64 package IDs, pins (`STANDARD_PACKAGE_*`, `X264_PACKAGE_*` = `8.1.4-5`) and triplet stay unchanged.
- Arm64 IDs: `Celesta.FFmpeg.Windows.Arm64.Standard`, `Celesta.FFmpeg.Windows.Arm64.X264`.
- Triplets per arch `<a>` (`x64` | `arm64`): static `<a>-windows-static-md-release`, dynamic `<a>-windows-release`.
- Arm64 pin variables: `ARM64_STANDARD_PACKAGE_VERSION`, `ARM64_STANDARD_PACKAGE_SHA256`, `ARM64_X264_PACKAGE_VERSION`, `ARM64_X264_PACKAGE_SHA256`.
- Dispatch input `arch`: choice `all` | `x64` | `arm64`, default `all`.
- Never dispatch `ffmpeg-windows.yml` (publishes permanently) without the user's explicit go-ahead.
- No changes to release/packaging scripts (`plugin-release.yml`, `package-*.py`, `package-windows.ps1`).
- Commits never amended; each ends with the session's attribution lines.

## Review Focus

1. A Windows arm64 job running before arm64 pins exist must fail with a message naming the missing pins, not a 404 from GitHub Packages. (Task 2 smoke check.)
2. A Windows x64 job must select exactly the x64 IDs, pins and `x64-windows-static-md-release` as before. (Task 2 smoke check.)
3. An arm64 package must not pass Pack's checks or the licence check by looking at x64 paths: every checked path uses the job's triplets. (Task 1 Pester case and review.)
4. Dispatching with `arch: x64` must build only the two x64 jobs; `arm64` only the two arm64 jobs. (Task 1 matrix expansion check.)
5. A runner arch other than X64/ARM64 on Windows must fail clearly. (Task 2 smoke check.)

---

### Task 1: Arch dimension in `ffmpeg-windows.yml`

**Files:**
- Modify: `.github/workflows/ffmpeg-windows.yml`
- Test: `scripts/check-ffmpeg-features.Tests.ps1`

**Interfaces:**
- Produces: job summary / log lines `ARM64_STANDARD_PACKAGE_VERSION: '…'` etc. for arm64 (prefix `<ARCH>_` only for arm64; x64 keeps `STANDARD_…` / `X264_…`), consumed by Task 2's pins.

- [ ] **Step 1: Install tools** — `pwsh` 7 from the GitHub release tarball, Pester 5 (`Install-Module Pester -Scope CurrentUser`), `actionlint` via `go install github.com/rhysd/actionlint/cmd/actionlint@latest`.
- [ ] **Step 2: Add Pester cases** `'passes arm64 triplets given with -Triplets'` (status tree with `arm64-windows-static-md-release` + `arm64-windows-release`, `-Triplets` both → no throw) and `'reports a missing arm64 triplet'` (only static arm64 present → throws `ffmpeg:arm64-windows-release is not installed`).
- [ ] **Step 3: Run** `pwsh -c "Invoke-Pester -Path scripts/check-ffmpeg-features.Tests.ps1 -Output Detailed"`. Expected: all pass (script already takes `-Triplets`).
- [ ] **Step 4: Change the workflow**
  - `workflow_dispatch.inputs.arch` (choice as in Global Constraints).
  - Matrix: `arch: ${{ fromJSON(inputs.arch == 'all' && '["x64","arm64"]' || format('["{0}"]', inputs.arch)) }}`, `variant: [Standard, X264]`, and `include` entries keyed by `variant` that add `features`, `license`, `notice`, `ports`.
  - Job env: `ARCH`, `STATIC_TRIPLET`, `DYNAMIC_TRIPLET`; `PACKAGE_ID` = `Celesta.FFmpeg.Windows.<Variant>` for x64, `Celesta.FFmpeg.Windows.Arm64.<Variant>` for arm64. Job name includes arch.
  - Build, Pack (`vcpkg list` match, nuspec description, expected entries, DLL glob) and the licence check (`-Triplets $env:STATIC_TRIPLET, $env:DYNAMIC_TRIPLET`) use those triplets. Comments updated: arm64 is cross-compiled on the x64 runner.
  - Publish prefix `ARM64_<VARIANT>` for arm64.
- [ ] **Step 5: Verify** `actionlint .github/workflows/ffmpeg-windows.yml` → no output; each `run:` script parses with `[System.Management.Automation.Language.Parser]::ParseInput` with no errors; the matrix expression evaluated by hand for `all`, `x64`, `arm64` gives 4, 2, 2 jobs.
- [ ] **Step 6: Commit** workflow + tests.

### Task 2: `setup-ffmpeg` selects by runner arch, plus docs

**Files:**
- Modify: `.github/actions/setup-ffmpeg/action.yml`
- Create: `docs/handoff/2026-12-15-windows-arm64-ffmpeg.md`
- Modify: `HANDOFF.md` (Windows FFmpeg bullet), `packaging/windows/README.md` only if it states x64 is the only option for CI.

**Interfaces:**
- Consumes: Task 1's package IDs and pin names.
- Produces: env `VCPKG_ROOT`, `FFMPEG_X264_VCPKG_ROOT`, `VCPKGRS_TRIPLET` (`<a>-windows-static-md-release`), `FFMPEG_VERSION` (as today, plus arch in each entry for arm64 so rust-cache keys differ).

- [ ] **Step 1: Change the Windows download step**: add the four `ARM64_*` env pins (empty strings for now, with a comment that `ffmpeg-windows.yml` with `arch: arm64` fills them) and `RUNNER_ARCH` handling: `X64` → x64 IDs/pins/triplet, `ARM64` → arm64 ones, anything else → `throw "No Windows FFmpeg packages for $env:RUNNER_ARCH"`. File checks and `check-ffmpeg-features.ps1` get `-Triplets` for the chosen arch. Empty pin message names the variable to set.
- [ ] **Step 2: Smoke-check selection locally**: extract the step's script, stub the network part by running only the selection block under `pwsh` with `RUNNER_ARCH` = `X64`, `ARM64`, `ARM` and arm64 pins empty. Expected: X64 → x64 IDs and `x64-windows-static-md-release`; ARM64 → throws naming `ARM64_STANDARD_PACKAGE_VERSION`; ARM → throws "No Windows FFmpeg packages for ARM".
- [ ] **Step 3: Parse check** the whole step script with the PowerShell parser; run `pnpm vitest run scripts/plugins/test/actions-lock.test.mts` (from the package that owns it). Expected: pass.
- [ ] **Step 4: Docs**: handoff note (specification, implementation, checks, the publish-and-pin step still pending); `HANDOFF.md` Windows bullet mentions the arm64 packages and triplet.
- [ ] **Step 5: Commit.**

### Task 3: Publish, pin, and re-enable the CI job (gated)

Blocked on: the user's go-ahead to dispatch, and PR celesta-studio/celesta#1095 (adds `windows-11-arm` jobs and `mise.lock` windows-arm64) merging.

- [ ] **Step 1:** Push the branch; with the user's OK, `gh api repos/celesta-studio/celesta/actions/workflows/ffmpeg-windows.yml/dispatches -f ref=claude/windows-arm64-ffmpeg -f 'inputs[arch]=arm64'`, then watch the run.
- [ ] **Step 2:** Copy the four `ARM64_*` values from the run's log into `setup-ffmpeg/action.yml` with the run id in the comment; commit.
- [ ] **Step 3:** After #1095 merges, rebase onto `main`; add `Windows arm64` (`windows-11-arm`, not a required check) to the `plugins` matrix and reword #1095's "No Windows arm64" comments; update the handoff note; commit and push.
- [ ] **Step 4:** Confirm `Plugins (Windows arm64)` passes in the PR's CI.
