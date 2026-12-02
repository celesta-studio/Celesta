# Windows FFmpeg packages after the move to celesta-studio (2026-12-02)

## Problem

The repository moved from `mika-f/Celesta` to `celesta-studio/Celesta`.
`.github/actions/setup-ffmpeg` downloads the Windows FFmpeg NuGet packages
from the package source of `GITHUB_REPOSITORY_OWNER`, which is now
`celesta-studio`. The pinned `8.1.2-2` packages were published under
`mika-f` and did not come along, so every `Plugins (Windows x64)` job stopped
in `Download FFmpeg (GitHub Packages)`:

```text
Package with name 'celesta.ffmpeg.windows.standard' and version '8.1.2-2' was not found in the package source 'celesta-studio'
```

## Change

`ffmpeg-windows.yml` was run again on `main` in `celesta-studio` (run
46896200196, vcpkg 2026.07.29, FFmpeg 8.1.2). Its package version takes the
workflow's run number, so it published `8.1.2-3`. `setup-ffmpeg/action.yml`
now pins that version and the SHA-256s the run reported:

| Package | Version | SHA-256 |
| --- | --- | --- |
| `Celesta.FFmpeg.Windows.Standard` | `8.1.2-3` | `ef5bd4f14784cd4ea3bc35f05e3d91f123145a82e25a0e1890ff2aada4eed174` |
| `Celesta.FFmpeg.Windows.X264` | `8.1.2-3` | `9bbff0f2532cdc1a1be480e6981e87c3fd6fa60a282bbc879caabb7ff29829fb` |

The build inputs match the `8.1.2-2` packages (same vcpkg tag and FFmpeg
version). Only the package source, the run number, and the bytes differ.

## Checks

- The versions and hashes are copied from the `Pack` and `Publish` steps of
  run 46896200196.
- `Plugins (Windows x64)` on this pull request downloads the packages and
  checks the hashes. That job is the check for this change. It could not be
  run locally.
