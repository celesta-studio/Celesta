# Documentation-only pull requests skip CI's builds (2026-12-07)

## Problem

A pull request that changed only documentation ran all of CI: the Test job
on Windows, macOS, and Linux (7 to 12 minutes each, the full Rust and
JavaScript build and test), and the Plugins job built and tested any plugin
whose folder held a changed README. #957 tested four plugins on three
systems because of `packages/code/README.md` and the FFmpeg license notices
in `packaging/`. Nothing in those runs read what changed.

## Specification

1. **What is documentation** (`scripts/changes.mts`, `isDocumentation`):
   anything under `docs/` or `packages/website/`, and any `*.md` outside
   `skills/`, `templates/`, and `crates/mcp/`.
   - `packages/website/` is a leaf: nothing depends on it, and CI checks it
     only with `pnpm --dir packages/website test`, which needs no build.
   - celesta-mcp embeds `skills/celesta` and `crates/mcp/src/instructions.md`
     and its tests check them; the CLI copies `templates/` into new
     projects. Those stay code.
   - A plugin's Markdown license file (`packaging/FFMPEG-SOURCE.md`) is
     documentation: the build only copies it, and `repositoryPlugins`
     (`scripts/plugins/inputs.mts`) fails every Plugins job when a listed
     license file is missing.
2. **Test job.** A new `scope` step runs
   `node scripts/changes.mts --base <PR base> --github-output`, after
   fetching the base as the Plugins job does, and writes `docs-only`. When it
   is `true`, every later step is skipped except installing JS packages and
   a new `Test the website` step, both on Linux only. The job itself always
   runs: `Test (Windows x64)`, `Test (macOS arm64)`, and `Test (Linux x64)`
   are required by the `CI Green` ruleset, and a job-level `if` on a matrix
   job reports one unexpanded check name. mise moved before the scope step,
   which needs Node.js. `wait: typecheck` became `wait-all:`, since `wait`
   does not take `if` and the skipped type check starts nothing to wait for.
   Pushes to main and manual runs have no base and run everything.
3. **Plugins job.** `affectedPlugins` passes over documentation, so a
   README or a Markdown license notice affects no plugin.
   `scripts/changes.mts` is a shared input.

## Effect on recent pull requests

| Pull request | Before | After |
| --- | --- | --- |
| #958, #959 (guides, website examples and tests) | full Test job ×3, no plugins | Linux website tests only |
| #957 (READMEs, website, `skills/celesta`) | full Test job ×3, 4 plugins ×3 | full Test job ×3 (skills), no plugins |
| #964 (registry-format code and docs) | unchanged | unchanged |

## Not done

A change to `skills/celesta` alone still runs the whole Test job. Its only
check is celesta-mcp's tests, and celesta-mcp builds the exporter and
renderer, so a narrower run would still be a large Rust build.

## Checks

- `pnpm --dir scripts/plugins test`: the new `test/changes.test.mts` and the
  `affectedPlugins` cases pass. Four `build.test.mts` cases need
  `pnpm run build:runtime` first, as their comment says, and fail without it
  locally, with or without this change.
- `pnpm --dir packages/website test` passes with no package built.
- `node scripts/changes.mts --base <merge>^1 --head <merge>` and
  `node scripts/plugins/affected.mts` on the merge commits of #957, #958,
  #959, and #964 give the table above.
- actionlint reports the same findings on `ci.yml` before and after, all of
  them `background`, `wait`, and `$/` local action syntax it does not know.
