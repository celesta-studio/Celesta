# Homebrew tap release updates

## Release behavior

The `Update Homebrew tap` job in `.github/workflows/package.yml` runs after
the official repository publishes a stable release. It reads the GitHub
release asset digest for `Celesta-<version>-macos-arm64.dmg`, then updates the
`version` and `sha256` stanzas of `Casks/celesta.rb` in
`celesta-studio/homebrew-tap`.

The jobs run one at a time. An older version leaves the tap at its current
version, and an identical cask produces no commit. A missing asset or invalid
digest fails the job before it obtains a write token. The workflow commits
updates as the GitHub App's bot.

After fixing the App setup or the tap, re-run just the **Update Homebrew tap**
job within 30 days of the initial run. GitHub uses the original workflow
revision for the rerun. If the workflow itself needs a fix or the rerun
window has expired, update the cask's version and SHA-256 in the tap manually.

## GitHub App setup

Set up a private GitHub App owned by `celesta-studio`. Give it repository
`Contents: Read and write` and install it on `homebrew-tap` only.

Set these repository secrets in the Actions settings of `celesta-studio/Celesta`.

| Secret | Value |
| --- | --- |
| `HOMEBREW_TAP_APP_CLIENT_ID` | GitHub App Client ID |
| `HOMEBREW_TAP_APP_PRIVATE_KEY` | GitHub App private key (PEM) |

## Validation

- Verified the digest step against the live v0.11.0 release and rejected draft,
  prerelease, missing, duplicate, incomplete, and invalid asset fixtures.
- Ran the update step against a temporary Git remote. A newer release changed
  only the two cask stanzas. Equal and older releases made no commit. A stale
  checkout could not overwrite the remote, and a malformed cask failed.
- Ran `node scripts/check-actions-lock.mts` and checked the updated cask with
  `ruby -c`. GitHub Actions supports `concurrency.queue`. Actionlint 1.7.12
  still flags that key, so the lint check excluded that diagnostic and the
  existing diagnostics.
- GitHub App authentication and the hosted release run are pending.
