# Publishing @celesta.studio/plugin-kit to npm (2026-12-09)

`@celesta.studio/plugin-kit` (`packages/plugin-kit`, from #961) holds the
types of plugin hooks. Unlike the other `@celesta.studio/*` packages it is
meant for plugin authors outside this repository, so it is published to npm
with each Celesta release, at Celesta's version.

## What changed

- **`packages/plugin-kit/package.json`.** Not private. `repository` names
  this repository and the folder (npm's provenance checks the workflow
  against it), `files` lists the built `.js` and `.d.ts` files and the
  license files, `publishConfig.access` is `public`, and `esbuild` is a peer
  dependency for its types. A README for the npm page.
- **`scripts/plugins/version.mts`.** `NPM_PACKAGES` lists the published
  packages. `bump-version.mts` bumps their package.json with Celesta's
  version, and the release workflow's `validate` job refuses a tag their
  version does not match.
- **`scripts/plugins/npm.mts` and `publish-npm.mts`.** For each package:
  check it (`checkPublishable`), skip it when the registry already has the
  version, copy it with the repository's `LICENSE-MIT` and `LICENSE-APACHE`
  into a temporary folder, and `npm publish` that folder with the `next`
  dist-tag for a pre-release and `latest` otherwise. `--dry-run` publishes
  nothing. Publishing for real needs npm 11.5.1 or later (trusted publishing).
- **`.github/workflows/package.yml`.**
  - `verify-npm` (beside the packaging jobs) builds the packages and runs
    the publish with `--dry-run`; `release` waits for it, so a package that
    does not pack stops the release before anything is published.
  - `npm` runs after `release` in the `npm` environment with
    `id-token: write`, and publishes.

## Setting up the registry (maintainer, once)

npm configures a trusted publisher on a package's settings page, so the
package has to exist first:

1. Make sure the `@celesta.studio` scope belongs to the maintainers on
   npmjs.com.
2. Publish the first version by hand with an account that can publish to
   the scope: build (`pnpm --filter @celesta.studio/plugin-kit run build`),
   then `npm publish packages/plugin-kit --access public`, or publish a
   `0.0.0` placeholder as was done for the crates.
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
