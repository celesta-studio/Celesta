# Save CI caches from main only (2026-12-19)

## Scope

Only a run on main should save an Actions cache. rust-cache (`save-if`) and
mise-action (`cache_save`) already save only on `refs/heads/main`, but
`gh cache list` on 2026-12-19 still showed entries on
`refs/pull/1070/merge`, `refs/pull/1094/merge`, and `refs/pull/1132/merge`:
all of them `ffmpeg-variants-*`, 20 to 143 MB each.

## Causes

1. `.github/actions/setup-ffmpeg` saved the native FFmpeg builds with
   `actions/cache/save` on any cache miss, whatever the ref. It never had a
   main-only condition. A pull request misses whenever it runs before main
   has saved the current key, or changes the key itself (the build script,
   the action, or the runner's codec libraries).
2. `package-build.yml`'s Windows job cached the bundled Node.js runtime with
   `actions/cache`, whose post step saves on a miss on any ref: a manual CI
   run on a branch, or a release tag (package.yml).

An entry saved on a pull request or a tag is visible to that ref alone. It
helped that ref's later runs, but no other pull request or tag, and crowded
main's entries out of the 10 GB quota
(docs/handoff/2026-12-18-ci-cache-keys.md).

## Changes

- setup-ffmpeg's save step also requires `github.ref == 'refs/heads/main'`.
  Restoring is unchanged, so pull requests and tags still restore main's
  FFmpeg. In a reusable or called workflow `github.ref` is the caller's ref.
- `package-build.yml` splits the Node.js runtime cache into
  `actions/cache/restore` and an `actions/cache/save` step after
  "Build package", run only on main and on a miss. The Node.js key is
  unchanged (`windows-node-runtime-v26.15.1`). The old post step saved only
  if the whole job passed; the new step saves once "Build package" passes,
  even if the later CLI ZIP check fails, which is harmless:
  package-windows.ps1 checks the Node.js archive's SHA-256 before using it.

## Consequences

- This change itself changes every `ffmpeg-variants-*` key, as the action's
  hash is in the key. After it merges, pull requests build FFmpeg until the
  first push to main saves the new keys, and the current main entries (about
  0.5 GB) wait for eviction.
- A pull request that changes the build script or the action builds FFmpeg
  on every run, about 10 minutes on Linux and macOS, until it merges and main
  saves the new key. Before, it built once and then restored its own entry.
- `FFMPEG_DEPS_HASH` comes from the codec packages apt or brew installs at
  run time, not from the pull request. When those change upstream, or when a
  pull request runs before main has saved the current key, every pull request
  builds FFmpeg on every run until the next push to main saves.
- plugin-release.yml runs two `ubuntu:22.04` container jobs, on tags only.
  linux-x86_64 computes the same key as package-build's `linux-plugins` job,
  which main saves (`ffmpeg-variants-Linux-X64-ubuntu22.04-*`), so it
  restores main's entry. linux-aarch64 has no counterpart on main and builds
  FFmpeg each time. What changes for both is that re-running a failed job on
  the same tag no longer restores the first attempt's entry.
- The three pull request entries above stay until GitHub evicts them or
  someone runs `gh cache delete`; not done here.

## Checks

- `node scripts/check-actions-lock.mts`: passes; `actions/cache/restore` and
  `actions/cache/save` are paths of the locked `actions/cache@v6.1.0`.
- `actionlint` 1.7.12 on `package-build.yml` reports nothing on the changed
  lines, only the `$/` local action paths and a shellcheck note that were
  there before.
- No workflow run. The effect shows in `gh cache list` after this merges:
  no new entry under `refs/pull/*` or `refs/tags/*`.
