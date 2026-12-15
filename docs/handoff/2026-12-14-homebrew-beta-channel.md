# Homebrew beta channel (2026-12-14)

The tap had only stable releases: `update-homebrew` in `package.yml` was
skipped for a pre-release, and its script took `X.Y.Z` only. To try
`v0.12.0-beta.1` through Homebrew, the tap now has a beta channel too. This
builds on the CLI archives and the `celesta-cli` formula
(celesta-studio/Celesta#1064, celesta-studio/homebrew-tap#1; see
[`2026-12-14-cli-release-archives.md`](2026-12-14-cli-release-archives.md)).

## Specification

| Channel | Cask | Formula | Follows |
| --- | --- | --- | --- |
| stable | `celesta` | `celesta-cli` | stable releases |
| beta | `celesta@beta` | `celesta-cli-beta` | the newest release, pre-releases included |

- A pre-release updates the beta files alone. A stable release updates the
  stable files and the beta files, each only when the release is newer than
  the file's version, so `celesta@beta` moves from `0.12.0-beta.1` to `0.12.0`
  but stays on it when `0.11.1` comes out after it.
- Versions are compared by semver's precedence (`version_key` in
  `scripts/update-homebrew-tap.py`): `0.12.0-alpha.1 < 0.12.0-beta.1 <
  0.12.0-beta.11 < 0.12.0-rc.1 < 0.12.0`.
- `digests` takes a release only when GitHub marks it a pre-release exactly
  when its version is one.
- Every file of the channels the version updates must be in the tap: all
  four for a stable release, the two beta files for a pre-release. A missing
  one fails the update and changes nothing, as #1064 does for the stable
  formula. So the tap's beta files must be merged before this workflow
  runs a release.
- The job runs `git add` on the paths the script prints, as #1064 made it.

## The tap files

- `Casks/celesta@beta.rb` starts at `0.11.0`, the stable cask's version and
  digest, so it installs before the first pre-release. It
  `conflicts_with cask: "celesta"`, and the stable cask declares the
  conflict back: both install `Celesta.app`.
- `Formula/celesta-cli-beta.rb` (class `CelestaCliBeta`) is
  `celesta-cli.rb` with its own class name, at the `0.0.0` placeholder. Each
  formula `conflicts_with` the other: both link `celesta` and
  `celesta-exporter`.
- The formula is not named `celesta-cli@beta`, after the cask. Homebrew
  derives a formula's class from its name (`Formulary.class_s`) and turns
  `@` into `AT` only before a digit (`python@3.12` → `PythonAT312`), so
  `celesta-cli@beta` would need the class `CelestaCli@beta`, which Ruby
  cannot define, and no `brew install` could load it. A cask's token is not a
  class name, so `celesta@beta` works. (`celesta-cli-beta` is also not a
  versioned formula, so `brew style` accepts its `conflicts_with`.)
- The tap README has a Pre-releases section.

## Order

1. Merge celesta-studio/homebrew-tap#3 (#1 is merged), so the tap has
   every file the job requires.
2. Merge celesta-studio/Celesta#1064, then this pull request.
3. Tag `v0.12.0-beta.1`. The job moves `celesta@beta` and
   `celesta-cli-beta` to it and leaves `celesta` and `celesta-cli` alone.

## Checks

- `python3 -B -m unittest scripts/test_package_macos.py
  scripts/test_update_homebrew_tap.py`, with `CommandTests` running the
  script for a pre-release, `digests`, and malformed arguments, and
  `update_tap` fails without either beta file, for a stable release and a
  pre-release alike.
- The job's `run` script, copied from `package.yml` with the bot lookup and
  the push stubbed, against clones of the tap: with the beta files
  (`0.12.0-beta.1` changes the two beta files; then `0.11.1` the two stable
  ones; then `0.12.0` all four), and against the tap's `main`, which has
  no beta files yet (both versions fail, and the tap is left unchanged).
- `Formulary.load_formula_from_path`, as `brew install` loads a tap's
  formula, loads `celesta-cli-beta.rb` as `CelestaCliBeta` (and
  `celesta-cli.rb`), each conflicting with the other; the earlier
  `celesta-cli@beta.rb` fails there with `FormulaClassUnavailableError`.
- `brew style` and `ruby -c` on the four tap files, before and after the
  script updated them to `0.12.0-beta.1` and `0.12.0`.
- `node scripts/check-actions-lock.mts`; actionlint reports the same
  diagnostics for `package.yml` as on #1064's branch.
- Not checked: `brew install` of either beta file against a real release, and
  the job on GitHub (GitHub App authentication included).
