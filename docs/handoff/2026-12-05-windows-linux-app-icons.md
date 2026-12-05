# Windows and Linux app icons

Follows [`2026-12-05-macos-app-icon.md`](2026-12-05-macos-app-icon.md). The
Windows and Linux icons are prepared files of the same illustration, as the
user supplied them, not converted from the macOS `.icon` document.

## Specification

- **Windows executable.** `Celesta.exe` (the `celesta-editor` binary) carries
  `crates/editor/resources/windows/celesta.ico` (16, 24, 32, 48, 64, 128 and
  256 pixels, PNG-compressed entries) as icon group resource 1. Explorer, the
  Start menu shortcut and the taskbar show an executable's first icon group,
  and GPUI loads icon resource 1 for its window class (`load_icon` in both
  `gpui-pre-windows` and `gpui-fast-windows`), so the one resource serves all
  of them. GPUI's own build script embeds its manifest as an `RT_MANIFEST`
  resource; the icon is `RT_ICON`/`RT_GROUP_ICON`, so they do not collide.
- **Installer.** `packaging/windows/Celesta.iss` sets `SetupIconFile` to the
  same `.ico`; the uninstall entry already used `Celesta.exe`'s icon
  (`UninstallDisplayIcon`).
- **Published crate.** The editor crate's `include` adds `/resources`, so a
  build from the published crate embeds the icon as well.
- **Linux.** `packaging/linux/icons/hicolor/<size>/apps/celesta.png` (16 to
  512) is kept for a future desktop package. No Linux download uses it: the
  CLI archive and the container have no desktop entry or window.

## Implementation

| Where | What |
| --- | --- |
| `crates/editor/resources/windows/` | `celesta.ico`, and `celesta.rc` declaring it as icon 1. |
| `crates/editor/build.rs` | `embed_app_icon` on a Windows target: `embed_resource::compile` with the folder as include directory. |
| `crates/editor/Cargo.toml`, `Cargo.lock` | `embed-resource = "3.0.12"` build dependency (already in the lock file through GPUI); `/resources` in `include`. |
| `packaging/windows/Celesta.iss`, `packaging/windows/README.md` | `SetupIconFile`; where the icon lives. |
| `packaging/linux/icons/` | The hicolor PNGs and a README on how a package would install them. |

## Checks

- `llvm-rc -no-preprocess` compiles `celesta.rc` into one `RT_GROUP_ICON`
  (name 1) and seven `RT_ICON` entries.
- `embed_app_icon`'s code type-checks against `embed-resource` 3.0.12 in a
  scratch crate (Linux; the call itself runs only for a Windows target).
- Not run here: a Windows build of the editor and `ISCC.exe`. On Windows,
  check that `Celesta.exe` shows the icon in Explorer and on the taskbar while
  running, and that the setup program and the Apps list entry show it.
