# First-party plugins for Linux arm64 and Windows arm64

## Specification

The owner decided (2026-12-16) that the first-party plugins with a program
(ffmpeg, ffmpeg-x264, mediafoundation, vrm) are published to the registry for
`linux-aarch64` and `windows-aarch64` as well, and that a project without
`plugins.targets` builds for those two targets too. The registry and
`publish-plugin-action` already take any `<os>-<arch>`; the target names are
rustc's `target_os`-`target_arch`, as `packages/plugin-build/src/platform.ts`
and `crates/plugin-host` give them.

## Implementation

- `.github/workflows/plugin-release.yml`: `PLUGIN_TARGETS` lists the five
  targets, and the build matrix adds `linux-aarch64` on `ubuntu-24.04-arm` in
  the same `ubuntu:22.04` container as `linux-x86_64` (the glibc 2.35
  baseline), and `windows-aarch64` on `windows-11-arm`, where `setup-ffmpeg`
  picks the `Celesta.FFmpeg.Windows.Arm64` packages by `RUNNER_ARCH`
  (`2026-12-15-ffmpeg-windows-arm64.md`).
- `scripts/package-media-plugins.py`: `ARM64`, which `platform.machine()`
  gives on Windows arm64, is a known architecture, and `windows_runtime` copies the MSVC CRT
  of the Rust host's architecture (`arm64` for `aarch64-pc-windows-msvc`,
  through the `VC.Tools.ARM64` component), not always the x64 one.
- `crates/plugin-host/src/project.rs`: `RELEASE_TARGETS` holds the five
  targets. The lock check does not compare targets, so an existing
  `celesta.lock` still loads. The next `celesta plugin install` resolves a
  plugin again when the lock lacks a new target (`keep` in
  `crates/registry-client/src/resolve.rs`), and a version without a build
  for a target is still chosen, with a `MissingTargets` warning, so projects
  keep resolving while the registry has no arm64 build.
- `crates/registry-client/tests/project.rs` publishes for `RELEASE_TARGETS`
  rather than its own copy of the three targets.
- The user guide (en and ja: plugin registry, plugin development, vrm),
  `packages/plugin-build/README.md` and `packaging/plugins/README.md` name
  the new targets. The Celesta skill no longer describes
  `celesta.config.json`'s contents; it only says to commit `celesta.lock` and
  never edit it by hand (review on the pull request).

## Checks

- `cargo fmt --all --check`; `cargo clippy -p celesta-plugin-host -p
  celesta-registry-client --all-targets -- -D warnings`; `cargo test -p
  celesta-plugin-host -p celesta-registry-client`; `cargo test -p celesta-cli
  --test registry --test project`.
- `python3 -B -m unittest scripts/test_package_media_plugins.py
  scripts/test_publish_plugins.py`; `pnpm --dir packages/website test`;
  `node scripts/check-actions-lock.mts`.
- `plugin-release.yml` has no branch trigger (the registry accepts only tag
  runs), so the arm64 build jobs were exercised on a throwaway branch by a
  copy of the build job without signing or publishing. In run 49743036500
  both jobs passed. The Windows arm64 archives hold ARM64 (`0xaa64`) programs
  and `vcruntime140.dll`. The Linux arm64 archives hold aarch64 ELF programs
  and their bundled codec libraries, recorded as `ubuntu 22.04`. Every
  manifest names all five targets, except mediafoundation, which names only
  the two Windows targets.
