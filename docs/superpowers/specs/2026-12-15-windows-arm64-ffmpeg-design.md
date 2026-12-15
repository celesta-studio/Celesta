# Windows arm64 FFmpeg packages

## Intent

Let CI's `Plugins` job run on Windows arm64 (`windows-11-arm`) again
(issue #1099). It was dropped in #1095 because `setup-ffmpeg` only downloads
x64 FFmpeg (`x64-windows-static-md-release`), so `celesta-codec-ffmpeg` and
`celesta-codec-ffmpeg-x264` fail to link for `aarch64-pc-windows-msvc`.

- **Goals:** arm64 builds of both FFmpeg packages (Standard, X264) published
  to GitHub Packages by `ffmpeg-windows.yml`; `setup-ffmpeg` picks the
  package and triplet that match the runner; `ci.yml`'s `plugins` matrix
  runs Windows arm64 again.
- **Non-goals:** distributing Windows arm64 plugins (`plugin-release.yml`
  `PLUGIN_TARGETS`, `package-media-plugins.py`'s x64 CRT copy,
  `package-windows.ps1`). That is a separate issue.
- **Anti-goals:** changing or re-pinning the x64 packages; making x64 jobs
  download more; publishing a package that fails the licence check.

## Constraints

- vcpkg 2026.07.29 lists no `supports` restriction for arm64-windows on
  ffmpeg, zlib, opus, libvpx, mp3lame, or x264, and its CI baseline marks
  none of them failing on arm64-windows.
- A published package version cannot be replaced; dispatching the workflow
  publishes permanently, so it needs the user's go-ahead first.
- `check-ffmpeg-features.ps1` defaults to the x64 triplets; callers must pass
  the arm64 ones.

## Approaches

| Approach | Trade-off |
| --- | --- |
| **A. Separate arm64 packages, cross-compiled on `windows-latest`** (picked) | x64 pins and downloads untouched; vcpkg's own CI builds arm64-windows this way. Two more pins to maintain. |
| B. Add arm64 triplets to the existing packages | One pin pair, but every x64 job downloads about twice as much and x64 must be rebuilt. |
| C. Build natively on `windows-11-arm` | Matches the consumer, but MSYS2 and nasm run under emulation (slower) and vcpkg exercises this path less. |

## Design

1. **Package IDs:** `Celesta.FFmpeg.Windows.Arm64.Standard` and
   `Celesta.FFmpeg.Windows.Arm64.X264`, holding `arm64-windows-static-md-release`
   and `arm64-windows-release`. The x64 IDs stay as they are.
2. **`ffmpeg-windows.yml`:** the matrix becomes variant × arch. A
   `workflow_dispatch` input `arch` (`all`, `x64`, `arm64`; default `all`)
   selects which arches build, so an arm64 run does not rebuild x64. Pack's
   checks and the licence check use the job's triplets. The job summary
   prints pins with an arch prefix for arm64 (`ARM64_STANDARD_PACKAGE_*`).
3. **`setup-ffmpeg`:** on Windows, `runner.arch` (`X64` / `ARM64`) selects the
   package IDs, pins, and triplet; `VCPKGRS_TRIPLET` follows. arm64 pins live
   in their own variables beside the x64 ones.
4. **`ci.yml`:** `Windows arm64` (`windows-11-arm`) returns to the `plugins`
   matrix once the arm64 packages are pinned.
5. **Docs:** a `docs/handoff/2026-12-15-windows-arm64-ffmpeg.md` note, and
   `HANDOFF.md`'s Windows FFmpeg line mentions arm64.

## Left to the builder

- Exact expression for filtering the matrix by the `arch` input.
- Whether the Pester tests gain an arm64-triplet case for
  `check-ffmpeg-features.ps1` (the script already takes `-Triplets`).
