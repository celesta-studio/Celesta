# crates.io Trusted Publishing for celesta-studio/Celesta (2026-12-03)

The repository moved from `mika-f/Celesta` to `celesta-studio/Celesta`.
Each crate's Trusted Publishing configuration, set up in
[`2026-11-14-crates-io-trusted-publishing.md`](2026-11-14-crates-io-trusted-publishing.md),
names `mika-f/Celesta`. crates.io records the repository owner's GitHub ID
with the configuration and checks it against the OIDC token's
`repository_owner_id`, so the old configurations do not accept release runs
from the new repository even though GitHub redirects the old name. Every
publishable crate needs a configuration for the new repository.

## Specification

- `scripts/crates-trusted-publishing.sh` configures
  `celesta-studio/Celesta`, `package.yml`, environment `crates-io`, for
  every publishable crate of both workspaces, as before. Its User-Agent
  names the new repository URL.
- For each crate it also lists the crate's other GitHub configurations
  (`<owner>/<repository> <workflow> <environment>`). With `--prune`, it
  deletes them (`DELETE /api/v1/trusted_publishing/github_configs/<id>`),
  so the `mika-f/Celesta` configurations do not outlive the move. Without
  it, it only prints them. Options can be combined
  (`--prune --trustpub-only`).
- The `repository` of the root workspace's crates and of the plugin crates
  is `https://github.com/celesta-studio/Celesta`, so crates.io links the
  next published versions to the new repository.
- `plugin-release.yml`'s comment names the publish workflow ref
  `celesta-studio/Celesta/.github/workflows/plugin-release.yml@refs/tags/v*`,
  which the registry has to allow in place of the `mika-f/Celesta` one.

## One-time setup (crates.io owner)

1. Create an API token with the `trusted-publishing` endpoint scope
   (crates.io: Account Settings > API Tokens) and run:

   ```bash
   CRATES_IO_TOKEN=... scripts/crates-trusted-publishing.sh --prune
   ```

   Revoke the token afterwards.
2. In `celesta-studio/Celesta`'s Settings > Environments, check that the
   `crates-io` environment and its protection rules (tags matching
   `v*.*.*`) came over with the transfer, and recreate them if not.

## Checks

- `bash -n scripts/crates-trusted-publishing.sh`.
- The script against stubbed `curl` and `cargo`, with a crate that already
  has the new configuration (owner and repository in another letter case),
  the `mika-f/Celesta` one and an unrelated one, and a crate that has only
  the `mika-f/Celesta` one: without options it creates the missing
  configuration and prints the others; with `--prune` it also sends a
  `DELETE` for each of them and for nothing else; an unknown option prints
  the usage and exits 2.
- `cargo metadata --no-deps` for both workspaces reports the new
  repository URL for every package.
- Not run: the script against crates.io, which needs the owner's token,
  and a release.
