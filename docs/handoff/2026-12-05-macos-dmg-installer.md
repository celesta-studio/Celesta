# macOS DMG installer window (2026-12-05)

The DMG opened as a plain Finder window (the default size, icons wherever
Finder placed them). It now opens an installer window modeled on the Claude
for Desktop installer. The app icon itself comes from
[`2026-12-05-macos-app-icon.md`](2026-12-05-macos-app-icon.md); this change
only places it.

## Specification

- A light lavender background with "Install Celesta" and "Drag to
  Applications", the app icon on the left, the Applications shortcut on the
  right, and a thin Lucide-style arrow between them. 128-point icons, no
  toolbar, sidebar, or status bar.
- The volume icon is the app's `AppIcon.icns`. When the app's minimum macOS is
  26 or later, actool makes no `.icns` and the volume keeps the default icon.
- Signing, notarization, and stapling of the DMG are unchanged; the format
  stays UDZO on HFS+.

## Implementation

- `packaging/macos/artwork.swift` draws `background.png` (660 × 480 points)
  and `background@2x.png` with AppKit. Helvetica Neue matches the website's
  type. The canvas is taller than the window's ~420-point content area, so a
  shorter title bar on older macOS leaves no undrawn strip.
- `packaging/macos/dmg-settings.py` is the dmgbuild settings file: the
  window frame (660 × 452, title bar included), icon size and centers, the
  `/Applications` symlink, and the optional volume icon.
- `scripts/package-macos.py`
  - `dmgbuild_python` makes `target/package-tools/dmgbuild`, a venv with
    `packaging/macos/dmgbuild-requirements.txt` installed with
    `--require-hashes --only-binary=:all: --no-deps` (dmgbuild 2.0.0,
    ds_store 1.3.4, mac_alias 2.2.4), and rebuilds it when the requirements
    file changes.
  - `create_dmg(app, volume_icon, stage, destination)` renders the
    background, then runs `python -m dmgbuild` with the app, the background,
    and (if any) the `.icns` from `CFBundleIconFile` as `-D` defines. The
    five-attempt retry for "Resource busy" now wraps the dmgbuild call.
  - Preflight requires Python 3.11, dmgbuild's minimum.

dmgbuild writes the `.DS_Store` directly instead of driving Finder with
AppleScript, so the layout does not depend on Finder automation permission or
a logged-in GUI session on CI runners.

## Checks

- `python3 -B -m unittest scripts/test_package_macos.py
  scripts/test_package_media_plugins.py scripts/test_publish_plugins.py`:
  50 tests pass. The new test checks that the icon centers and window size in
  `dmg-settings.py` match `artwork.swift`, and that no icon define leaves the
  volume icon unset.
- A test DMG built with `compile_app_icon` and `create_dmg` around a stub
  `Celesta.app` (macOS 26.6, actool 27.2, dark mode) opened in Finder with the
  layout below. Labels stay dark on the light background in dark mode.

| Before | After |
| --- | --- |
| ![](2026-12-05-macos-dmg-installer/before.png) | ![](2026-12-05-macos-dmg-installer/after.png) |

Not checked locally: a full `package-macos.py` release build with signing and
notarization. The package workflow's macOS jobs are the check.
