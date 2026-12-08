# Publishing @celesta.studio/plugin-kit to npm (2026-12-09)

`@celesta.studio/plugin-kit` (`packages/plugin-kit`, from #961) holds the
types of plugin hooks. Unlike the other `@celesta.studio/*` packages it is
meant for plugin authors outside this repository, so it is published to npm
with each Celesta release, at Celesta's version.

## What changed

- **`packages/plugin-kit/package.json`.** Not private. `repository` names
  this repository (npm's provenance checks the workflow against its URL) and
  the folder (npm's page links to it), `files` lists the built `.js` and
  `.d.ts` files and the license files, `publishConfig.access` is `public`,
  and `esbuild` is a peer dependency for its types. A README for the npm
  page, which tells authors to install the Celesta version they build for
  and to let npm pick `esbuild` within the peer range.
- **`scripts/plugins/version.mts`.** `NPM_PACKAGES` lists the published
  packages. `bump-version.mts` bumps their package.json with Celesta's
  version, and the release workflow's `validate` job refuses a tag their
  version does not match.
- **`scripts/plugins/npm.mts` and `publish-npm.mts`.** For each package:
  - check it (`checkPublishable`), and skip it when the registry already has
    the version;
  - copy it with the repository's `LICENSE-MIT` and `LICENSE-APACHE` into a
    temporary folder (`stagePackage`), and refuse it when `main`, `types` or
    an `exports` target is not in what it packs;
  - `pnpm publish` that folder (`--access public --no-git-checks`: the
    release runs on a tag, and the folder is a copy): to `next` for a
    pre-release, to `latest` for a release, or to `release-<major>.<minor>`
    when the registry's `latest` is already newer (a fix to an older line).
    A real publish passes `--provenance`, so it fails rather than leaving the
    provenance out. pnpm falls back to configured credentials when the
    trusted-publishing exchange fails, and the job has none, so a failure
    says to check the trusted publisher and that `--loglevel=debug` shows
    why the exchange failed.

  npm only reads the registry (`npm view`) and lists what a package packs
  (`npm pack --dry-run`); the tarball pnpm builds from the same folder holds
  the same files. `--dry-run` publishes nothing. Both need pnpm 12.12.1 or
  later (trusted publishing; mise pins 12.24.0); the dry run checks it too.
- **`.github/workflows/package.yml`.**
  - `verify-npm` (beside the packaging jobs) builds the packages and runs
    the publish with `--dry-run`; `release` waits for it, so a package that
    does not pack stops the release before anything is published.
  - `npm` runs after `release` in the `npm` environment with
    `id-token: write`, and publishes. It installs only the published
    packages, with `--ignore-scripts`, so no dependency's install script
    runs where an npm token can be minted.

## Setting up the registry (maintainer, once)

npm configures a trusted publisher on a package's settings page, so the
package has to exist first:

1. Make sure the `@celesta.studio` scope belongs to the maintainers on
   npmjs.com.
2. Publish a `0.0.0` placeholder by hand, with an account that can publish
   to the scope, as was done for the crates. Do not publish the real
   package by hand: a hand-made tarball misses the license files and the
   provenance the release adds, a version cannot be replaced once
   published, and the version in the repository may be one whose release
   has no plugin-kit. For example:

   ```sh
   mkdir plugin-kit-placeholder && cd plugin-kit-placeholder
   printf '%s\n' '{' \
     '  "name": "@celesta.studio/plugin-kit",' \
     '  "version": "0.0.0",' \
     '  "description": "Placeholder; the real package comes with Celesta releases.",' \
     '  "license": "MIT OR Apache-2.0",' \
     '  "repository": { "type": "git", "url": "git+https://github.com/celesta-studio/Celesta.git", "directory": "packages/plugin-kit" }' \
     '}' > package.json
   npm publish --access public
   ```

   The first release whose version the repository's package.json gives
   then publishes the real package, as `latest`.
3. In the package's settings on npmjs.com, add a trusted publisher for
   GitHub Actions: organization `celesta-studio`, repository `Celesta`,
   workflow `package.yml`, environment `npm`, and allow `npm publish`. A new
   trusted publisher must complete its first publish within two days, or it
   expires and has to be made again; add it shortly before a release.
4. In the repository's settings, create the `npm` environment (the
   `crates-io` one is the model), with whatever protection the crates have.
5. Optionally, in the package's settings, disallow publishing with tokens,
   so only the workflow can publish.

Until then, the `npm` job of a release fails and the rest of the release is
unaffected: it runs after `release`, and a rerun publishes only what is
missing.

## Checks

- `pnpm --dir scripts/plugins test` (`npm.test.mts` packs the built package
  and checks its file list; `bump-version.test.mts` bumps it)
- `node scripts/plugins/publish-npm.mts --dry-run` after
  `pnpm run build:runtime`
