# App updates: notification, one-click update, `celesta self-update` (design, 2026-12-06)

Design for celesta-studio/Celesta#944 and the update feature that follows
it. Two pull requests:

- **PR 1 (#944):** the editor checks GitHub Releases and tells the user once
  when a newer version is out, with a link to its release page. Nothing is
  downloaded.
- **PR 2:** the notification's button downloads the new version, installs
  it over the running one, and restarts the editor; `celesta self-update`
  does the same from the command line.

Each PR records its own implementation details and checks in a dated
`docs/handoff/` note; this file is the design both follow.

## Intent

Celesta releases every two weeks or so (0.10.0 to 0.11.0 took about two
weeks), and the editor has no way to say a new version is out. Users have
to watch GitHub Releases themselves and keep hitting bugs that are already
fixed. The owner wants: a notification, and a button on it that downloads
and restarts ("通知を出して、ボタンを押したらダウンロードして再起動"); the
same update from the CLI.

## Goals

- A newer release shows one notification, once per version, in the editor.
- Checks can be turned off; while off, the editor makes no update request.
- Pre-releases are not offered by default.
- Offline or failed automatic checks show nothing.
- What is contacted and what is sent is documented (en/ja).
- Works in the macOS and Windows packages; Linux source builds and the
  container image have a decided behavior (no check, see below).
- PR 2: one button downloads, verifies, installs, and restarts; `celesta
  self-update` updates the installation the `celesta` command belongs to.

## Non-goals

- Silent background download or install. Nothing is downloaded until the
  user presses the button or runs `celesta self-update`.
- Delta updates, rollback UI, update channels beyond release/pre-release.
- Updating media plugins downloaded separately (`ffmpeg-x264`); `celesta
  plugin` already manages registry plugins.
- A settings window. Settings stay in `settings.json`.

## Anti-goals

- Installing something not built by the Celesta release workflow.
- Losing work: no restart while an export runs.
- Nagging: one notification per version, none for failures of automatic
  checks.
- Network traffic from source builds, `cargo install` builds, or the
  container image, which their users update by other means.

## Constraints

- The CLI is not a standalone program in the packages: on macOS it is
  `Celesta.app/Contents/MacOS/Celesta-cli`, on Windows `Celesta-cli.exe` in
  the install folder. Updating "the CLI" means updating the whole
  installation.
- Release assets (from `.github/workflows/package-build.yml`):
  `Celesta-<v>-macos-arm64.dmg` (Developer ID signed, notarized, stapled),
  `Celesta-<v>-windows-x64-setup.exe` (Inno Setup, per-user install in
  `{localappdata}\Programs\Celesta`, **not Authenticode signed**),
  `Celesta-<v>-windows-x64.zip` (same files, portable),
  `Celesta-<v>-linux-x64.tar.gz` (CLI and exporter only; no editor). Tags
  are `vX.Y.Z` or `vX.Y.Z-pre`; pre-releases are GitHub pre-releases.
- `celesta-editor` is published to crates.io, so any crate it depends on
  must be published too. CI's "Check crates.io has every publishable crate"
  fails for a new crate until a `0.0.0` placeholder is published and
  Trusted Publishing is configured
  (`docs/handoff/2026-11-14-crates-io-trusted-publishing.md`).
- HTTP is `ureq` 3 with rustls and the platform verifier (as in
  `celesta-remote`); hashing is `sha2` 0.11; versions are `semver`.
- `settings.json` keeps unknown keys (`UserSettings::other`) and is written
  whole and atomically.

## Approaches

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | Our own updater in a new crate used by the editor and the CLI, over the existing release assets. | No change to the release pipeline or installers beyond small additions; one code path for editor and CLI. We own the verification and the swap logic, and Windows can only be verified by digest. |
| B | Sparkle (macOS) + WinSparkle (Windows). | Mature UI and EdDSA-signed appcasts, but needs an appcast feed, a signing key, and bundled native frameworks; the CLI could not use it, so a second updater would still be needed. |
| D | Move packaging to Velopack. | Delta updates and installer-level verification, but replaces Inno Setup and the DMG and rebuilds the release flow; far beyond these two PRs. |

The `self_update` crate was ruled out: it replaces one binary from an
archive and handles neither app bundles nor installers.

The owner picked A.

## Design

### Crate

A new crate `crates/update`, `celesta-update`, published (the editor
depends on it). It has no GPUI and no Celesta-crate dependencies beyond
what it needs for settings paths. It owns: the release query, version
selection, the check state, and (PR 2) download, verification, and install.
The editor and the CLI call it; neither talks to GitHub directly.

### Which builds check (install kind)

The packaging scripts set `CELESTA_UPDATE_KIND` at build time, read with
`option_env!`, **only for release packages** (`release: true` in
`package-build.yml`, that is, when the scripts are given `--version`).
CI's test packages are version `0.0.0` and, on macOS, signed ad hoc; they
leave it unset and never check, so they neither report every release as
newer nor offer an install that would be refused.

| Value | Set by | Update in PR 2 |
|---|---|---|
| `macos-app` | `scripts/package-macos.py` | replace the `.app` |
| `windows` | `scripts/package-windows.ps1` | installer, or page for the zip (below) |
| `linux-archive` | the Linux CLI archive build in `package-build.yml` | replace the extracted folder |
| unset | source builds, `cargo install`, `packaging/linux/Dockerfile` | none |

When unset, nothing is checked automatically, and a manual check or
`celesta self-update` says the build was not installed from a release
package and should be updated the way it was installed (rebuild, `cargo
install`, pull a newer image). The Linux tarball has no editor, so on Linux
the editor never checks.

At run time (PR 2) the kind is refined from where the executable is:

- `windows`: `unins000.exe` beside the executable means an installer
  install; otherwise it is the zip, which gets the notification with the
  release page, not the install button.
- `macos-app`: the executable must be inside `<X>.app/Contents/MacOS`, not
  on a read-only volume (the DMG itself, App Translocation), and the
  `.app`'s parent folder must be writable by the user; otherwise the page
  fallback.

### What is contacted and sent

`GET https://api.github.com/repos/celesta-studio/Celesta/releases?per_page=30`
with `Accept: application/vnd.github+json`, `X-GitHub-Api-Version:
2022-11-28`, and `User-Agent: Celesta/<version>`. No token, no cookies, no
identifier. GitHub sees the IP address and the User-Agent. PR 2 also
downloads the chosen asset from its `browser_download_url` (GitHub's
release asset host). The unauthenticated API allows 60 requests per hour
per IP, far above one check a day.

`CELESTA_UPDATE_URL`, when set, replaces the releases URL (for testing
against a local server or a fixture file served over HTTP). It is honored
in every build: anyone who can set the editor's environment can already run
code as the user.

### Version selection

From the response, drop drafts and any release whose tag is not
`v<semver>`. Drop pre-releases unless `updates.prerelease` is true or the
running version is itself a pre-release. Offer the highest version greater
than the running one (`CARGO_PKG_VERSION`). The answer carries the version,
the release page URL (`html_url`), and the assets (name, URL, size,
`digest`).

### Settings and state

`settings.json` gains a typed field in `UserSettings`:

```json
"updates": { "check": true, "prerelease": false }
```

Both default as shown when absent. `check: false` stops automatic checks;
the editor then makes no update request on its own. A manual check (menu)
and `celesta self-update` still run, because the user asked.

Check state lives in its own file beside `settings.json`,
`update-check.json`, so a check never rewrites the user's settings:
`{ "lastCheck": "<RFC 3339>", "notifiedVersion": "X.Y.Z" }`. Written
atomically; a missing or broken file reads as empty.

### PR 1: notification

- After the first editor window opens, if the kind is set and
  `updates.check` is true and `lastCheck` is more than 24 hours old (or in
  the future), the editor checks on the background executor and records
  `lastCheck` whatever the outcome.
- If a newer version is found and it is not `notifiedVersion`, the front
  editor window shows one Info toast that stays until closed: "Celesta X.Y.Z
  is available" / "You have A.B.C." with the action "View Release" (opens
  `html_url`). `notifiedVersion` is recorded when shown.
- Failures and "up to date" show nothing on the automatic check.
- Menu: "Check for Updates…" in the Celesta menu, after "About Celesta".
  It always checks, and always answers with a toast: the same available
  toast (even if notified before), "Celesta is up to date (A.B.C)", the
  unset-kind message, or "Could not check for updates" with the reason.

### PR 2: download, install, restart

The toast's action becomes "Download and Restart" when the refined kind
supports installing; "View Release" stays as a second action (or link).
Pressing it:

1. Refuses with a toast while an export runs in the editor ("Restart after
   the export finishes"), or while any other process of the same
   installation runs (below).
2. Shows progress (a toast or the status area) while downloading the asset
   to a fresh folder in the system temp directory.
3. Verifies the SHA-256 against the asset's `digest` (`sha256:<hex>`) from
   the API. No digest, or a mismatch: refuse and delete the download.
4. Installs by kind (below), then restarts. Any failure leaves the current
   installation as it was and shows the reason with the "View Release"
   fallback.

Asset per kind: `macos-app` → `Celesta-<v>-macos-<arch>.dmg` (arch
`arm64`, or `x64` as `scripts/package-macos.py` names Intel builds; no
asset → page fallback), `windows` →
`Celesta-<v>-windows-x64-setup.exe`, `linux-archive` →
`Celesta-<v>-linux-x64.tar.gz`.

**Other processes of the installation.** Before downloading (and again
just before installing), list running processes whose executable is inside
the installation root (the `.app` on macOS, the install folder on Windows,
`<root>` on Linux), leaving out the current process and its descendants
(the editor's own media plugin and Node.js processes, which end with it).
If any remain, such as a `Celesta-export` or `Celesta-mcp` an agent
started, or another `celesta`, refuse and name them (program and process
ID): "Quit these first". The editor and `celesta self-update` apply the
same rule, so the Windows installer's `/CLOSEAPPLICATIONS` only ever meets
the editor that started it.

**Reopening.** The restarted editor opens the project of the window whose
button was pressed (its entry or project path, as the editor's command line
takes it); a window without a project (the demo, a new window) passes
nothing. Trust is kept in `settings.json`, so a trusted project opens
without asking again.

**macOS.** `hdiutil attach -nobrowse -readonly -noautoopen -mountpoint
<tmp>`; find `Celesta.app` in it. Check `codesign --verify --deep --strict`
and that the new app's TeamIdentifier equals the running app's (read with
`codesign -dv`); a running app without one (ad hoc) refuses. Copy with
`ditto` to a hidden sibling `.<Name>.app.update`, rename the current bundle
to `.<Name>.app.old`, rename the new one into place, delete the old one
(restoring it if the rename fails), detach the image. Restart: start a
detached `/bin/sh` that waits for this process ID to exit and then runs
`open <app> --args <project path>` (no `--args` without a project), then
quit the editor normally.

**Windows (installer).** Change `packaging/windows/Celesta.iss`: add a
`[Run]` entry that starts `{app}\Celesta.exe` with `Check:` a Pascal
function that is true when the command line has `/RELAUNCH`, and
`Parameters` from `/OPEN="<path>"` (`{param:OPEN}`, quoted; empty when
absent). The editor starts `setup.exe /VERYSILENT /SUPPRESSMSGBOXES
/NORESTART /CLOSEAPPLICATIONS /DIR="<install folder>" /RELAUNCH
[/OPEN="<project path>"]` detached and quits.
Because the new installer's script is the one that runs, older versions
updating to it get the relaunch. The downloaded file carries no
Mark-of-the-Web, so SmartScreen does not prompt. Integrity rests on HTTPS
and the digest, since the installer is not signed.

**Linux archive.** Only the CLI applies. The installation root is the
folder two levels above the executable (`<root>/bin/celesta`). Extract the
tarball into a sibling temp folder, check it has `bin/celesta`, rename
`<root>` to a hidden `.old` sibling, rename the new top folder to `<root>`
(the folder keeps its old name even though it holds the new version),
delete the old one, restoring on failure.

### `celesta self-update`

Name chosen over `celesta update`, which would read as the existing
`celesta plugin update`.

```
celesta self-update [--check] [--prerelease] [--yes] [--json]
```

- No background or automatic checks from the CLI: it runs in scripts and
  agents.
- `--check`: report the newest version and whether an update is
  available; download nothing. Exit 0 either way.
- Without `--check`: show current → new and the release page, ask for
  confirmation on a terminal (`--yes` skips; without a terminal and without
  `--yes`, refuse with a usage error), then download, verify, and install
  as above.
- `--prerelease`: consider pre-releases for this run, regardless of
  settings.
- Refuses while another process of the same installation runs, the
  editor included (see "Other processes of the installation").
- Windows: `Celesta-cli.exe` is in the folder the installer replaces, so it
  starts the installer (without `/RELAUNCH`) detached, prints that the
  installation continues in the background, and exits 0.
- macOS and Linux: install, print the new version, exit 0.
- Unset kind: an error saying how to update this build; non-zero exit.
- `--json`: one JSON object (`current`, `latest`, `available`, `url`, and
  after an install `installed`), following the existing `--json` style of
  `celesta plugin`.

### Documentation

- User guide (en and ja): a section on updates: when the editor checks,
  the setting, what is contacted and sent, which builds check, and
  `celesta self-update`; the installation page links to it.
- `skills/celesta/`: mention `celesta self-update` where the skill lists
  CLI commands.
- `HANDOFF.md`: workspace-map row for `celesta-update` and the
  `CELESTA_UPDATE_KIND` note under executable names.

### Testing

- Unit tests in `celesta-update` with fixture release JSON: tag parsing,
  drafts and pre-releases, pre-release running version, highest-version
  choice, assets and digests, state file throttling (24 h, future time,
  broken file), settings defaults and round-trip with unknown keys.
- An HTTP test against a local server (`CELESTA_UPDATE_URL` path) for the
  check and, in PR 2, the download and digest mismatch.
- PR 2: install logic behind functions that take paths, tested with temp
  folders (Linux swap and restore on failure; macOS swap with the
  `codesign` step behind a seam).
- CLI integration tests in `crates/cli/tests/` against a local server:
  `--check`, `--json`, unset kind, no terminal without `--yes`.
- End to end on real packages, after merge: release PR 2 in a pre-release
  (such as `0.12.0-alpha.1`), then release a second pre-release and update
  to it from the first, on macOS (button and `celesta self-update`) and
  Windows (button, `celesta self-update`, and the zip's page fallback).
  Until then, only the unit, HTTP, and temp-folder tests above run; the
  PR 2 note records this.
- PR 1 can be checked on a source build by setting `CELESTA_UPDATE_KIND`
  in the build environment and `CELESTA_UPDATE_URL` to a local fixture.

## Decided by the owner

- Approach A.
- Notification, then a button that downloads and restarts.
- Two PRs: notification (#944) first, update second.
- Only release packages check; the install is verified end to end with two
  pre-releases after PR 2 merges.
- Refuse to update while another process of the same installation runs.
- After the restart, reopen the project of the window whose button was
  pressed.
- New crate `celesta-update`; the owner publishes its `0.0.0` placeholder
  and Trusted Publishing configuration before PR 1 merges.

## Left to the builder (Claude's calls, correctable)

- Command name `celesta self-update` and its flags.
- Settings shape `updates.check` / `updates.prerelease`; state in
  `update-check.json`.
- 24-hour interval; once per version; manual check always answers.
- `CELESTA_UPDATE_KIND` compile-time marker; zip and non-writable
  installs fall back to the release page.
- Toast wording, progress display, and exact module layout.
