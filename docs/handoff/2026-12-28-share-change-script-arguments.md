# Share argument parsing and git diff between the CI change scripts

`scripts/changes.mts` and `scripts/plugins/affected.mts` each parsed `--base`,
`--head` and `--github-output`, checked `$GITHUB_OUTPUT` and ran the same
`git diff`. `changes.mts` now exports that as `readChangeRequest`, with `fail`
for the errors, and `affected.mts` uses both. Output, messages and exit codes
do not change.

- The shared code stays in `changes.mts`, which `SHARED_INPUTS` and
  `scripts/plugins/test/tsconfig.json` already name.
- CI runs `changes.mts` before `pnpm install`, so it must import only Node's
  own modules.

Checks: `pnpm --dir scripts/plugins test`, and the standard output, standard
error, exit code and step outputs of both scripts compared before and after
the change, for valid arguments, usage errors, an unknown revision and a
missing or empty `$GITHUB_OUTPUT`.
