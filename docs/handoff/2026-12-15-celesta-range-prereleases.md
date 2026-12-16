# Celesta pre-releases in a plugin's `celesta` range (2026-12-15)

## Problem

A manifest's `celesta` range was matched against the running Celesta with
`semver::VersionReq::matches`, Cargo's rule: a pre-release matches only when
a comparator names a pre-release of the same `major.minor.patch`. So
`>=0.11.0, <1.0` refused Celesta `0.12.0-beta.1`, though it lies inside.
`celesta-plugin-live2d` (PR #17) works with 0.11 and on, but had to declare
`>=0.12.0-beta.1, <1.0` to load in the beta, which cut off 0.11. A plugin
cannot name pre-releases that come after it, and this is one comparison
against the host's version, not dependency resolution, so the gate does not
fit.

## Specification

`celesta_range_includes(range, version)` in `crates/plugin-host`
(`manifest.rs`, re-exported) evaluates each comparator with the semver crate,
as Cargo does, without the pre-release gate. So a pre-release is in a range
by semver order (node-semver's `includePrerelease`):

- `>=1.2.0, <2.0` includes `1.3.0-beta.1`; `>=1.3.0, <2.0` does not
  (`1.3.0-beta.1 < 1.3.0`); `>=1.3.0-beta.1, <2.0` includes beta.1 and
  beta.2.
- Upper bounds with a partial version, `^` and `~` leave out the next line's
  pre-releases (`<2.0` and `^1.2.3` leave out `2.0.0-alpha.1`).
- One bound keeps the gate: `<X.Y.Z` with no pre-release leaves out the
  pre-releases of `X.Y.Z`, as Cargo does (node-semver would include
  `2.0.0-alpha.1` in `<2.0.0`). `celesta_range_for`,
  `scripts/plugins/build.mts`, and `celesta-plugin-build` write default
  ranges such as `>=0.12.0, <0.13.0`, and published plugins carry them; read
  as node does, those plugins would load in `0.13.0-alpha.1`, the release
  that may break them. A bound naming a pre-release (`<2.0.0-beta.1`)
  compares by order.
- A pre-release inside a partial version's own line (`1.2.0-rc.1` against
  `>=1.2` or `1.2.*`) is as the semver crate reads it, and may differ from
  npm `semver` on the TypeScript side. Ranges written by Celesta's tools use
  full versions.

Plugin-to-plugin `dependencies` and a project's requirements keep Cargo's
rule (`approval.rs`, `lock_check.rs`, `registry-client`'s `meets`).

## Implementation

- `crates/plugin-host/src/manifest.rs`: `celesta_range_includes`. A release
  is matched by `VersionReq::matches`. For a pre-release `X.Y.Z-p`, a range
  with `<X.Y.Z` is refused; otherwise `>=X.Y.Z-0` (true for every
  pre-release of `X.Y.Z`) is added to the comparators, which passes the
  semver crate's gate (`eval.rs`, `pre_is_compatible`), and the crate
  evaluates the rest by order. `Manifest::works_with` uses it.
- Everything else that tests a `celesta` range against the host uses it:
  `Lockfile::unloadable` (`lock.rs`), the registry client's candidates,
  locked-version reuse, rejection reasons (`resolve.rs`), and the offer's
  `NeedsCelesta` (`offer.rs`).
- `packages/plugin-build/src/range.ts`: `celestaIncludes` gives the same
  answers with npm `semver`'s `includePrerelease`, after rewriting `<X.Y.Z`
  to `<X.Y.Z-0`. `checkCelestaRange` (the build's check that the range
  includes `@celesta.studio/plugin-build` and the `celesta-plugin` crate)
  uses it. `satisfies` stays Cargo's rule.
- User guide (`05-plugin-development.md`, en and ja) and the skill's
  `references/plugins.md` describe the new reading.

## Checks

- `cargo test -p celesta-plugin-host -p celesta-registry-client`:
  `celesta_ranges_match_pre_releases_by_order`,
  `celesta_ranges_read_pre_releases_by_order` (releases, pre-releases by
  order, bounds naming pre-releases, `<X.Y.Z`, `^`, `~`, wildcards, build
  metadata), and
  `a_celesta_pre_release_is_in_a_range_by_order` (registry offer).
- `cargo clippy -p celesta-plugin-host -p celesta-registry-client
  --all-targets -- -D warnings`, `cargo fmt --all --check`.
- `packages/plugin-build`: `tsc -p test`, `vitest run` (the
  `celestaIncludes` cases mirror the Rust table), `pnpm run lint`.
