# macOS app icon from an Icon Composer document

The macOS app had no icon: `Info.plist` named none and `Contents/Resources`
held no icon file, so Finder and the Dock showed the generic app icon.

## Specification

- **Source.** `packaging/macos/AppIcon.icon` is the icon as Icon Composer saves
  it: `icon.json` and one layer image, `Assets/IconComposer-1024-fullbleed.png`
  (1024 × 1024, full bleed; the system applies the icon shape, the glass and
  the shadow). The folder is committed as it is; the compiled outputs are not.
- **Build.** `scripts/package-macos.py` compiles it with `xcrun actool`
  (`--app-icon AppIcon`, `--platform macosx`, `--minimum-deployment-target` set
  to the app's computed `LSMinimumSystemVersion`) after the Mach-O checks and
  before signing, so `codesign` seals the icon with the other resources.
- **Bundle.** `Contents/Resources/Assets.car` (macOS 26 and later, through
  `CFBundleIconName`) and `Contents/Resources/AppIcon.icns` (earlier releases,
  through `CFBundleIconFile`). Both keys come from actool's partial Info.plist.
- **Failures.** The script stops before building when the selected developer
  directory is not Xcode 26 or later (the Command Line Tools have no actool),
  and after actool when `Assets.car` is missing, or the `.icns` is missing while
  the minimum macOS is below 26.
- **Requirement change.** Building the DMG now needs Xcode 26 or later, not
  only the Command Line Tools. Building Celesta with Cargo does not; the
  website's build-from-source page covers only that and is unchanged.
- An `.icon` document is Apple's format only. The Windows and Linux icons are
  separate files; see
  [`2026-12-05-windows-linux-app-icons.md`](2026-12-05-windows-linux-app-icons.md).

## Implementation

| Where | What |
| --- | --- |
| `packaging/macos/AppIcon.icon/` | The Icon Composer document. |
| `scripts/package-macos.py` | `APP_ICON`, `xcode_major_version`, `compile_app_icon` (runs actool), `install_app_icon` (checks and copies its outputs, returns the Info.plist keys); the Xcode check in `main`; the keys merged into `Info.plist`. |
| `scripts/test_package_macos.py` | The committed `icon.json` names only images in `Assets/`; `install_app_icon` copies both outputs, accepts `Assets.car` alone for a macOS 26 minimum, and rejects a missing `.icns` or `Assets.car`. |
| `packaging/macos/README.md` | Xcode 26 requirement, the bundle layout, and an App icon section. |
| `.gitignore` | `.DS_Store`, which Finder writes into folders such as the `.icon` document. |

## Checks

- `python3 -B -m unittest scripts/test_package_macos.py scripts/test_package_media_plugins.py scripts/test_publish_plugins.py`
  passes (49 tests) on Linux.
- Not run here: `package-macos.py` itself, which needs a Mac with Xcode 26.
  On a Mac, check that `Celesta.app/Contents/Resources` holds `Assets.car` and
  `AppIcon.icns`, that `plutil -p Celesta.app/Contents/Info.plist` shows both
  icon keys, and that Finder shows the icon. The CI package job runs on
  `macos-latest` with its default Xcode; it fails at the Xcode check if that
  image's default is older than 26.
