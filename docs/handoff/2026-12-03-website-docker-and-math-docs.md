# Website docs: Docker image and math note heading cleanup (2026-12-03)

## Specification

Align outdated website documentation with the current Linux container implementation and fix a contradictory note heading in the English `@celesta.studio/math` guide:

- `packages/website/content/{en,ja}/docs/05-(more)/06-headless-linux.md` ("Without building: the Docker image" / "ビルドせずに使う: Docker イメージ"):
  - Reflect that `packaging/linux/Dockerfile` bundles both the standard `ffmpeg` plugin (LGPL) and the separate GPL `ffmpeg-x264` plugin in `/opt/celesta/plugins/`, so PNG, MOV, WebM, and MP4 (H.264) export without downloading or mounting extra codec plugins.
  - Reflect that `packaging/linux/entrypoint.sh` automatically routes unified `celesta` subcommands (`export`, `doctor`, `info`, `init`, `plugin`, etc.) to `/opt/celesta/celesta` without needing `--entrypoint /opt/celesta/celesta`, while invocations without a subcommand continue to run `celesta-exporter`.
  - Update the command example to export `film.mp4` directly with `celesta-exporter export --react film.tsx film.mp4 --json` (and pass `-f ~/celesta/packaging/linux/Dockerfile` so the build command works from any directory).
- `packages/website/content/en/docs/04-(packages)/01-(math)/01-math.md`:
  - Change the NOTE heading on line 95 from `**Keep the seed, change the look**` to `**Change the seed, change the look**` so it matches the following sentence about changing the seed prefix (`star-` to `sky-`) and aligns with the Japanese heading (`**シードを変えて見た目を調整**`, which needed no change).

## Implementation

- Audited `packages/website/content/`, `skills/celesta/`, `README.md`, and `packaging/linux/README.md` for remaining outdated mentions of `--entrypoint /opt/celesta/celesta` or the Linux Docker image lacking `ffmpeg-x264`. All other pages (`02-(guides)/09-export.md`, `05-(more)/05-plugins.md`, `skills/celesta/references/setup.md`, `skills/celesta/references/export.md`, `packaging/linux/README.md`, `README.md`) were already updated in PR #913; only `06-headless-linux.md` (EN/JA) retained the stale description.
- Updated `packages/website/content/en/docs/05-(more)/06-headless-linux.md`, `packages/website/content/ja/docs/05-(more)/06-headless-linux.md`, and `packages/website/content/en/docs/04-(packages)/01-(math)/01-math.md`.

## Checks

- `pnpm --dir packages/website test`: passed (9 test files, 57 tests).
- `pnpm --dir packages/website check`: passed (`No issues found`, 99 existing OGP image warnings).
- `git diff --check`: passed with no whitespace or conflict-marker issues.
