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
(`manifest.rs`, re-exported) reads each comparator as Cargo does, without the
pre-release gate. This is node-semver's `includePrerelease`, with one
difference:

- A full version compares by semver order: `>=0.11.0, <1.0` includes
  `0.12.0-beta.1`; `>=0.12.0, <1.0` does not (`0.12.0-beta.1 < 0.12.0`);
  `>=0.12.0-beta.1, <1.0` includes beta.1 and beta.2.
- A partial version covers all of its versions, pre-releases included, and
  its bounds lie before the first of them: `<1.0`, `^0.11.0` (`<0.12.0-0`),
  `~0.11.2` leave out the next line's pre-releases; `0.11.*`, `=0.11`,
  `>=0.11`, `<=0.11`, `~0.11`, `^0.11` include `0.11.0-beta.1`.
- The difference: `<X.Y.Z` with no pre-release also leaves out the
  pre-releases of `X.Y.Z` (node-semver would include `1.0.0-alpha.1` in
  `<1.0.0`). `celesta_range_for`, `scripts/plugins/build.mts`, and
  `celesta-plugin-build` write default ranges such as `>=0.12.0, <0.13.0`, and
  published plugins carry them; under node's reading those plugins would
  load in `0.13.0-alpha.1`, the release that may break them. This is the same
  as PEP 440's rule for `<V`. A bound naming a pre-release (`<1.0.0-beta.1`)
  compares by order.

Plugin-to-plugin `dependencies` and a project's requirements keep Cargo's
rule (`approval.rs`, `lock_check.rs`, `registry-client`'s `meets`).

## Implementation

- `crates/plugin-host/src/manifest.rs`: `celesta_range_includes` and
  `comparator_includes` evaluate each operator (`=`, `>`, `>=`, `<`, `<=`,
  `~`, `^`, wildcards) themselves; the semver crate's `Comparator::matches`
  applies the gate too (`eval.rs`, `matches_comparator`), so it is not used.
  `Manifest::works_with` uses it.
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
  `celesta_ranges_read_every_operator_without_the_pre_release_gate` (every
  operator, with and without pre-releases and partial versions), and
  `a_celesta_pre_release_is_in_a_range_by_order` (registry offer).
- `cargo clippy -p celesta-plugin-host -p celesta-registry-client
  --all-targets -- -D warnings`, `cargo fmt --all --check`.
- `packages/plugin-build`: `tsc -p test`, `vitest run` (the
  `celestaIncludes` cases mirror the Rust table), `pnpm run lint`.
