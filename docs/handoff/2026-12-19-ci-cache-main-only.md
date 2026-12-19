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

An entry saved on a pull request or a tag is visible to that ref alone, so it
helped no other run and only crowded main's entries out of the 10 GB quota
(docs/handoff/2026-12-18-ci-cache-keys.md).

## Changes

- setup-ffmpeg's save step also requires `github.ref == 'refs/heads/main'`.
  Restoring is unchanged, so pull requests and tags still restore main's
  FFmpeg. In a reusable or called workflow `github.ref` is the caller's ref.
- `package-build.yml` splits the Node.js runtime cache into
  `actions/cache/restore` and an `actions/cache/save` step after
  "Build package", run only on main and on a miss. The key is unchanged
  (`windows-node-runtime-v26.15.1`).

## Consequences

- A pull request that changes the FFmpeg key (the build script, the action,
  or new codec libraries on the runner image) builds FFmpeg on every run,
  about 10 minutes on Linux and macOS, until it merges and main saves the new
  key. Before, it built once and then restored its own entry.
- plugin-release.yml's `ubuntu:22.04` container job, which only tags run, now
  never saves its FFmpeg. It could not restore an earlier tag's entry anyway.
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
