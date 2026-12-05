# Update notification (2026-12-06)

celesta-studio/Celesta#944: the desktop app tells the user when a newer
Celesta is released. This is PR 1 of the design in
[`2026-12-06-app-updates-design.md`](2026-12-06-app-updates-design.md);
downloading, installing, and `celesta self-update` are PR 2.

## Specification

- Only release packages check: `CELESTA_UPDATE_KIND` is compiled in
  (`option_env!`) by `scripts/package-macos.py --updates` (`macos-app`) and
  `scripts/package-windows.ps1 -Updates` (`windows`), which
  `package-build.yml` passes only when `release` is true. Source builds,
  `cargo install`, CI's `0.0.0` test packages, the Linux archive, and the
  Linux image have no kind and never check on their own.
- Once the first window is open, the editor checks if `updates.check` in
  `settings.json` is not `false` and the last check is a day or more ago (or
  ahead of the clock). Whatever the answer, the check is recorded.
- It asks `GET https://api.github.com/repos/celesta-studio/Celesta/releases?per_page=30`
  (`CELESTA_UPDATE_URL` replaces the URL for testing) with `Accept:
  application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28`, and
  `User-Agent: Celesta/<version>`; nothing else that identifies the user.
  Each phase of the request may take 10 s; at most 4 MiB of the answer is
  read.
- Drafts and tags that are not `v<semver>` are ignored. Pre-releases count
  with `updates.prerelease: true` or when the running version is a
  pre-release. The highest version above the running one is offered.
- A newer version shows one Info toast in the front editor window, "Celesta
  X.Y.Z is available" / "You have A.B.C.", with "View Release" (opens the
  release page; the toast stays until closed). Each version is announced
  once (`notifiedVersion`). Up to date and failures show nothing.
- Celesta → Check for Updates… (after About Celesta) always checks and
  always answers: the available toast, "Celesta is up to date", "Could not
  check for updates" with the reason, or, in a build without a kind,
  "Updates are not checked in this build" without any request.
- The state is `update-check.json` beside `settings.json`
  (`{ "lastCheck": "<RFC 3339>", "notifiedVersion": "X.Y.Z" }`), written
  atomically; a missing or broken file reads as never checked.

## Implementation

- `crates/update` (`celesta-update`, published): `kind.rs` (`InstallKind`,
  `install_kind`, `current_version`, `user_agent`), `release.rs`
  (`Release`, `Asset` with GitHub's `digest` for PR 2, `CheckError`,
  `parse_releases`, `newest`), `check.rs` (`RELEASES_URL`, `releases_url`,
  `check`, `check_at`, `fetch_releases_within`), `state.rs` (`CheckState`,
  `STATE_FILE`, `CHECK_INTERVAL`).
- `celesta-plugin-host`: `UpdateSettings` (`check` default `true`,
  `prerelease` default `false`) as `UserSettings::updates`.
- `crates/editor/src/updates.rs`: `init` (the `CheckForUpdates` action),
  `check_on_launch` (called in `main.rs` after the first window opens), the
  pure `launch_check_wanted` and `notice_for`, `Notice` (the toast copy),
  and `front_window`. The check, the settings and state reads, and the state
  write run on the background executor. The toast is pushed through
  `App::update_window`, not `WindowHandle<Root>::update`, because
  `push_notification` reads the window's `Root` and would find it leased.
- The settings folder is created with `create_private_dir_all` before the
  state is written, as the settings themselves are.

## Owner's step before merge

`celesta-update` is a new publishable crate. CI's "Check crates.io has
every publishable crate" fails until a `0.0.0` placeholder is published and
its Trusted Publishing configuration is added
([`2026-11-14-crates-io-trusted-publishing.md`](2026-11-14-crates-io-trusted-publishing.md)).

## Checks

To be filled in with the results of the final verification.
