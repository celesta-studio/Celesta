# FFmpeg for Windows arm64 and the Windows arm64 plugins job

## Specification

Issue #1099. `ffmpeg-windows.yml` builds and publishes arm64 FFmpeg packages
beside the x64 ones, natively on `windows-11-arm`, as separate packages:
`Celesta.FFmpeg.Windows.Arm64.Standard` and `Celesta.FFmpeg.Windows.Arm64.X264`,
holding the `arm64-windows-static-md-release` and `arm64-windows-release`
triplets. The x64 packages keep their names (`Celesta.FFmpeg.Windows.Standard`,
`Celesta.FFmpeg.Windows.X264`) and pins. `setup-ffmpeg` picks the packages and
`VCPKGRS_TRIPLET` from the runner's architecture, and `ci.yml`'s `plugins`
matrix gets `Windows arm64` back as a check that is not required.
`plugin-release.yml` still releases no Windows arm64 plugin.

## Implementation

- `ffmpeg-windows.yml`: the matrix is architecture × variant. A
  `workflow_dispatch` input `arch` (`all`, `x64`, `arm64`; default `all`)
  limits a run to one architecture, so publishing the arm64 packages does not
  publish new x64 versions. vcpkg ships neither `arm64-windows-static-md-release`
  nor `arm64-windows-release`, so the build writes each missing triplet from
  its x64 counterpart with `VCPKG_TARGET_ARCHITECTURE` replaced, failing if the
  x64 file does not have exactly one such line. The pack checks and
  `check-ffmpeg-features.ps1` (`-Triplets`) use the run's triplets. The job
  summary names the arm64 pins `ARM64_STANDARD_*` and `ARM64_X264_*`.
- `setup-ffmpeg`: `RUNNER_ARCH` `X64` or `ARM64` selects the package ids, the
  pins (`ARM64_` prefix for arm64), and the triplets; other architectures fail.
- `ci.yml`: `Windows arm64` (`windows-11-arm`) in `plugins`.
- `plugins/mediafoundation/tests/support/yuv_decode.rs`:
  `hevc_nv12_and_ten_bit_fallback_when_available` is ignored on Windows
  aarch64. There Media Foundation's HEVC NV12 type leaves the matrix and
  chroma siting unset, `NativeLayout::of` refuses it, and decoding fails
  with no RGBA fallback (CI job `152696960175`). The owner chose the skip on
  2026-12-15; issue #1102 tracks the fix, needed before Windows arm64 ships.

## Checks

- `actionlint` on `ffmpeg-windows.yml` (clean; `ci.yml` reports only the
  existing `background`/`wait-all` findings that actionlint does not know).
- The PowerShell of the changed steps parses (`pwsh` 7.7 parser), and the
  triplet derivation was run locally on copies of vcpkg's x64 triplet files
  (CRLF and LF).
- `ffmpeg-windows.yml` dispatched from the pull request branch with
  `arch=arm64`, and the pull request's `Plugins (Windows arm64)`; the PR body
  links both runs.
