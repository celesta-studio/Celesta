# Simplifying `@celesta.studio/plugin-build` (2026-12-13)

`@celesta.studio/plugin-build` (`packages/plugin-build`) is published to npm for
standalone plugin repositories (including first-party plugins as they move out
of this monorepo). Previously it carried a zero-dependency-at-load-time
constraint (`loading.test.ts` / `loading.test.mts`) for repository scripts run
before `pnpm install`, along with hand-rolled Cargo config/SemVer/manifest
implementations.

## Changes

- **Dropped the zero-dependency loading constraint**:
  - Removed `packages/plugin-build/test/loading.test.ts` and
    `scripts/plugins/test/loading.test.mts`.
  - `.github/workflows/ci.yml` (Plugins job),
    `.github/workflows/package-build.yml` (Linux x264 archive), and
    `packaging/linux/Dockerfile` (`build-x264` stage) now run
    `pnpm install --frozen-lockfile --ignore-scripts --filter "@celesta.studio/plugin-build..."`
    before invoking `scripts/plugins/affected.mts` or `build.mts`.
- **Replaced hand-rolled logic with standard npm libraries**:
  - `src/range.ts`: thin Cargo `VersionReq` syntax adapter over npm's `semver`,
    unifying `isSemver`, `parseVersion`, `toNpmRange`, `isCargoRequirement`,
    `satisfies`, `checkCelestaRange`, and `celestaRange`.
  - `src/manifest.ts`: `zod` (`z.strictObject`) for `plugin.json` validation,
    `spdx-expression-parse` for real SPDX grammar parsing and `LicenseRef-*`
    extraction, removed duplicate SemVer/requirement regexes and the 39-OS
    Rust target list (replaced with supported OSes `macos`, `linux`, `windows`).
- **Removed `src/cargo-config.ts`, automatic `crt-static` injection, and `smol-toml` dependency**:
  - Target selection uses `--target` or `CARGO_BUILD_TARGET` (or the host).
  - Removed automatic `-C target-feature=+crt-static` injection on Windows MSVC
    so `plugin-build` neither silently overrides a plugin's `build.rustflags`
    nor conflicts with `/MD` native dependencies (such as FFmpeg); plugins that
    want static CRT linking configure it in their own `.cargo/config.toml`.
  - Removed unused `rustCfg` from `src/platform.ts`.
- **Flexible `celesta` range injection & build cleanup (`src/build.ts`, `src/cli.ts`, `scripts/plugins/build.mts`)**:
  - Replaced the `workspace | plugin` union with `CelestaOptions`
    (`override`, `default`, `versions`, `followers`) and added `--celesta <range>`
    to both `celesta-plugin-build` and `scripts/plugins/build.mts`.
  - Open upper bounds (e.g. `">=0.12.0"`) work in `plugin.json` and `--celesta`,
    and monorepo plugins can also declare an explicit `celesta` range rather
    than being forced into an auto-generated upper bound. `"workspace"`
    dependencies resolve against `workspaceRange` (`celesta.default`) rather
    than an overridden open `celesta` range.
  - Deduplicated `cargoMetadata`, `rustPlatform`, and `rustTriple` calls per
    plugin, always pass `--target <triple>` to `cargo build` (preventing a
    `.cargo/config.toml` `build.target` from diverting Cargo while copying a
    stale host binary), kept `tsc` scratch directories under `<out>` cleaned
    in `finally` so bare imports in emitted dependency declarations resolve
    from ancestor `node_modules/`, and replaced dynamic `import()` calls with
    top-level imports.

## Behavioral / breaking changes from previous `@celesta.studio/plugin-build`

- `.cargo/config.toml` (`build.target`, `include`, `rustflags`) is no longer
  parsed by `plugin-build`, and automatic `+crt-static` injection on Windows
  MSVC was removed (configure `rustflags` in the plugin's `.cargo/config.toml`
  if static CRT linking is desired).
- `plugin.json`'s `os` is validated against Celesta's supported platforms
  (`macos`, `linux`, `windows`) instead of all 39 Rust `std::env::consts::OS`
  names.
- `range.ts` evaluates ranges with npm `semver`: standard ranges match Cargo,
  while combinations of a pre-release bound with a partial-version comparator
  (such as `>=0.11.0-alpha.1, <=0.11` or `>=1.5.0-beta.1, 1.*`) follow npm
  `semver` semantics rather than Rust's `semver` crate.

## Checks

- `tsc -p packages/plugin-build/tsconfig.json` and `tsc -p packages/plugin-build/test`
- `tsc -p scripts/plugins/test`
- `vitest run --root packages/plugin-build` (9 files, 295 tests)
- `vitest run --root scripts/plugins` (after `pnpm run build:runtime`)
