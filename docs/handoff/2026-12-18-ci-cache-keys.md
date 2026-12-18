# CI duration and cache keys (2026-12-18)

## Scope

Find why a pull request's CI takes about 30 minutes and remove the causes
that need no policy decision, then free cache quota as the owner chose:
Windows arm64 and Linux arm64 run on a push to main and on a manual run
only, without a rust-cache or mise cache. The caches still need more than
the quota (below).

## Measurements

Runs 50218508670, 50193312731, 50092751754 (pull requests) and 50091463998
(main).

- The longest job is Plugins (macOS arm64), 23 to 30 minutes, then
  Test (Windows x64), 17 to 32 minutes.
- `setup-ffmpeg` built FFmpeg from source on Linux and macOS in every run
  measured: 8 to 12 minutes, which the job waits for before rust-cache.
- In run 50218508670 rust-cache found nothing for Test (macOS arm64),
  Test (Linux x64), and Plugins on macOS and both Linux systems.
- Jobs started up to 18 minutes late when several Renovate pull requests
  ran at once.
- Test (Windows x64) spends 600 to 830 seconds in `cargo nextest run`
  against 215 on Linux. `celesta-gpu-renderer`'s tests take 2,059 seconds
  of test time there against 417 on Linux
  (`tests::scene::every_target_draws_the_same_scenes` alone 120 seconds
  against 24).

## Causes

1. The FFmpeg cache key and the plugin jobs' rust-cache `env-vars` held
   `ImageVersion`. GitHub rolls an image out over days: main saved for
   macos26 20261215 and ubuntu26 20261214 while pull requests ran on
   20261207 and 20261129. Each mismatch rebuilt FFmpeg and compiled the
   plugins workspace cold.
2. The repository's caches need about 20 GB and GitHub keeps 10 GB, so it
   evicts the least recently used ones. `gh cache list` showed 13.7 GB with
   no Test (macOS arm64) and no Plugins (macOS arm64) Rust cache. Sizes main
   saves: Plugins about 2.5 GB on each Windows system and 1.4 GB on Linux;
   Test 0.9 to 1.4 GB per system; Package about 1.2 GB (Windows), 0.9 GB
   (macOS), and 0.7 GB (Linux); FFmpeg and mise about 0.13 GB each per
   system; and the two Performance caches.

## Changes

- `setup-ffmpeg` no longer exports `FFMPEG_IMAGE_VERSION`, and the FFmpeg
  cache key no longer holds it. The key keeps the image's release
  (`ImageOS`), the codec libraries' versions (`FFMPEG_DEPS_HASH`), FFmpeg's
  version, and the hash of the build script and the action.
- `ci.yml` and `package-build.yml` drop it from rust-cache's `env-vars`.
- Test and Plugins run Windows arm64 and Linux arm64 on a push to main and
  on a manual run only. Neither is a required check. Their matrix is a JSON
  list that leaves the two out on `pull_request`, since a matrix job cannot
  skip an entry by event without starting its runner.
- Those two entries are `uncached`: rust-cache and mise neither restore nor
  save for them, so they build cold. mise-action gets `cache: false`, and
  rust-cache a `prefix-key` nothing is saved under; `save-if: false` alone
  would still restore the entries main saved before, and each restore keeps
  an entry in the quota as recently used (the Windows arm64 keys do not
  change in this pull request). rust-cache still runs, for the
  `CARGO_INCREMENTAL=0` it sets. That frees about 6.6 GB (Plugins 2.5 and
  1.4, Test 1.0 and 1.3, mise 0.13 each) once the old entries are evicted,
  and takes four jobs off each pull request. No Plugins job is a required
  check; the ruleset requires the three Test jobs.
  `setup-ffmpeg` still saves Linux arm64's FFmpeg (0.13 GB), so
  the runs on main skip its 10-minute build. plugin-release.yml's Linux
  builds run in an `ubuntu:22.04` container, whose FFmpeg cache has its own
  key.

The action's hash is in the key, so every FFmpeg cache is rebuilt once after
this merges. The Windows arm64 and Linux arm64 rust-cache and mise entries
main already saved (about 3.9 GB on 2026-12-18; Linux arm64's Rust entries
were evicted already) stay until GitHub evicts them, which it does first
once this merges, as nothing restores them any more. `gh cache delete <key>`
on the `v0-rust-*-arm64-*` and `mise-v1-{windows,linux}-arm64-*` keys frees
them at once; that was not done here.

## Not changed

About 14 GB of caches remain against 10 GB, so eviction continues, less
often. The remaining candidates:

- Build with `CARGO_PROFILE_DEV_DEBUG=0` in CI: smaller `target/`, mostly on
  Windows, at the cost of line numbers in backtraces. Not measured.
- Stop saving the Package job's release caches on every push to main: about
  2.8 GB, and a slower release build.

A breakage on Windows arm64 or Linux arm64 alone now shows on main after the
merge, not on the pull request. To check before merging, run the workflow by
hand on the branch, which runs all five systems:
`gh workflow run ci.yml --ref <branch>`. A manual run also builds the
unsigned packages and the exporter image, and releases nothing. Do that after a change to the
matrix's second JSON fragment or to `setup-ffmpeg`'s Windows arm64 packages,
which no pull request run exercises. The Windows GPU renderer tests were not
looked into.

## Checks

- `node scripts/check-actions-lock.mts`
- `actionlint` 1.7.12 on `ci.yml` and `package-build.yml` reports nothing on
  the changed lines. It reports the `$/` local action paths, which it does
  not know, and two shellcheck notes, all there before.
- The matrix expression's JSON, put together by hand for each event, parses
  to the three systems for `pull_request` and to the five otherwise.
- No run of the workflow itself. GitHub evaluates the matrix expression only
  in a run, and the keys change only what a run restores, so both show in
  this pull request's run and in the runs after it merges to main.
