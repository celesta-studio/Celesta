# mr-boxington 2.0 (2026-12-13)

Renovate's #800 proposed mr-boxington 1.29.2 → v1.32.0. Upstream had
already released 2.0.0 (2026-12-04) and 2.0.1 (2026-12-06), so this moves
`mise.toml` straight to 2.0.1 and replaces #800.

## Specification

- `mise.toml` pins `mr-boxington = "2.0.1"`, without a leading `v`, like
  the other tools. `mise.lock` is regenerated with `mise lock`; only the
  mr-boxington entries change.
- `renovate.json` gains a rule for `mr-boxington` with
  `extractVersion: "^v(?<version>\\d+\\.\\d+\\.\\d+)$"`. #800 wrote
  `"v1.32.0"` into `mise.toml` because upstream tags its CLI releases
  `vX.Y.Z`. The anchors leave out the `mbx-cache-rustc-v…` and
  `mbx-cache-store-v…` tags upstream puts on the same commits.
- CI is unchanged: every workflow sets
  `MISE_DISABLE_TOOLS: rust,mr-boxington`, so CI never runs mbx. The
  upgrade affects developer machines only.

## What 2.0 changes for this repository

From the 2.0.0 "Upgrading from 1.x" notes:

- Incremental CI builds (`MBX_SHARED_INCREMENTAL`) are on only when `CI` or
  `GITHUB_ACTIONS` is set. Local builds are unchanged, and CI here does not
  use mbx.
- mbx now sweeps unused build units from every target directory it builds
  into, including one named by `CARGO_TARGET_DIR` (30 days unused, a week
  after being replaced, older test/program builds). Top-level programs and
  libraries of a profile are kept. `mbx gc --dry-run` shows what it would
  remove; `[target] keep = [...]` or `max_age = "none"` protect directories.
- Read-only hard-linked outputs (`store_hardlink`) apply in CI on
  filesystems that cannot clone; APFS clones, so local builds are not
  affected.
- The shim/agent protocol is now version 16. After `mise install`,
  `mbx doctor` reports whether the fallback shim at
  `~/Library/Application Support/mbx/bin/cargo` is current.
- The `ra-jit` fallback for the experimental `MBX_BLAZE=1` is gone; not
  used here.
- 1.32.0's and 2.0's pruning of replaced executables and outdated
  dependency versions needs Cargo 1.100 or later; with Rust 1.99.1 they do
  nothing yet.

## Checks (macOS arm64)

- `mise lock`: the new checksums match the `digest` of the v2.0.1 release
  assets (checked for `mbx-aarch64-apple-darwin.tar.gz` and
  `mbx-x86_64-unknown-linux-gnu.tar.gz`). The signer is unchanged.
- `mise install --locked`: installs mr-boxington 2.0.1; `mbx --version`
  prints `mbx 2.0.1`.
- `mbx doctor`: 0 failures. One warning: the cache volume's `targets/v1`
  does not refresh access times, so age-based target cleanup is skipped
  there. That is a property of the local volume, not of this change.
- `cargo build --workspace` through mise's Cargo wrapper (mbx shim),
  `PKG_CONFIG_PATH` at `ffmpeg@8`: succeeds in 10m23s from a cold 2.0
  cache (0 hits, as the 2.0 notes predict for new keys). A second run
  finishes in 2.3 s.
- `cargo test -p celesta-editor-theme`: 12 passed.
- `npx renovate-config-validator renovate.json`: validated.
