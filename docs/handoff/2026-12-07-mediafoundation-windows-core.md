# Media Foundation plugin: `windows-core` through `windows` (2026-12-07)

## Problem

`plugins/mediafoundation` depended on both `windows` 0.62.2 and
`windows-core` 0.62.2, and passed `windows_core` types (`GUID`, `Interface`,
`HSTRING`, `PWSTR`, `Error`, `Result`) to `windows` APIs. Renovate's
celesta-studio/Celesta#811 bumped `windows-core` alone to 0.100.0. No
`windows` 0.100 is on crates.io, so `windows` stayed at 0.62.2 and its own
`windows-core ^0.62.2`. The plugin then saw two `windows-core` versions, and
`Plugins (Windows x64)` failed at Clippy with 175 errors such as E0308
"expected `windows_core::GUID`, found `windows::windows_core::GUID`".

A Renovate cap (`allowedVersions: "<0.63"`) would protect one side only.
Once `windows` 0.100 ships, Renovate would bump it alone and break the
build the same way in the other direction.

## Change

- The direct `windows-core` dependency is removed from
  `plugins/mediafoundation/Cargo.toml`.
- The six files under `src/mf/` import these items from `windows::core`
  instead. `windows` re-exports its `windows-core` (`pub use windows_core as
  core;`), so these are the same types and the two can't drift apart.
- `plugins/Cargo.lock` drops `windows-core` from the plugin's dependency
  list. `windows-core` 0.62.2 stays in the lock as a dependency of `windows`.

With no direct dependency left, Renovate has no `windows-core` update to
propose for this plugin and closes #811.

For the later real bump to `windows` 0.100: those crates use edition 2024
and need Rust 1.95. The plugin's `rust-version` (1.89) has to move with it.

## Checks

- `cargo fmt -p celesta-codec-mediafoundation --check` passes.
- `cargo clippy --target x86_64-pc-windows-msvc` could not run on macOS:
  `ring`'s C build needs Windows headers. `Plugins (Windows x64)` on the pull
  request is the check for this change.
