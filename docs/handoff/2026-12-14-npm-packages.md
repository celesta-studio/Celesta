# Publishing the Celesta packages to npm (2026-12-14)

`@celesta.studio/plugin-kit` and `@celesta.studio/plugin-build` were the
only npm packages (see
[`2026-12-09-plugin-kit-npm.md`](2026-12-09-plugin-kit-npm.md)). A plugin
kept in a repository of its own still needed a checkout of Celesta for the
`@celesta.studio/*` packages its module imports. Those
packages are now published with each release too, at Celesta's version,
through the same script and workflow.

Compositions are unchanged: Celesta still supplies `react` and every
`@celesta.studio/*` package to the entries it runs, and a composition does
not install them. The npm packages are for the types and tests of code kept
outside Celesta.

## What is published

Every workspace package (pnpm-workspace.yaml) whose package.json is not
`"private": true`. `npmPackages` in `scripts/plugins/version.mts` finds them
and orders them so each comes after the workspace packages it depends on;
the others keep the order of their folders. The packages used to be listed
by hand (`NPM_PACKAGES`), which a new package could be left out of; now a new
package is published unless it is marked private, and one that is not ready
(no `repository`, `files`, or license, or not at Celesta's version) fails
`checkPublishable` in `scripts/plugins`' tests on every pull request, so it
cannot slip through either way. Published now:

- `packages/math`, `react`, `media-utils`, `layout`, `shapes`, `text`,
  `shader`, `project`, `character`, `debug`, `transitions`, `exporter`,
  `plugin-kit`, `plugin-build` (`@celesta.studio/*`);
- `plugins/code/js`, `plugins/components/js`, `plugins/score/js`
  (`@celesta-plugin/*`).

Private, so left out:

- `@celesta.studio/cli`, private already, which depends on the plugins
  under `externals/`, which are not published, so it could not be
  installed;
- `@celesta.studio/web` (made private here): its worker bundles the source
  of `@celesta.studio/lottie` from `externals/` into its build (the
  package.json names it only as a devDependency), so the published package
  would carry that plugin's code;
- the plugins under `externals/` (`@celesta.studio/aivis-speech`,
  `coeiroink`, `lottie`, `sharevox`, `voicevox`), on their way to
  repositories of their own;
- `@celesta.studio/templates`, which the CLI copies, and the website, logos,
  examples, and `scripts/plugins`;
- `@celesta-plugin/vrm`, which has no build of its own (only the plugin's
  build bundles it) and is moving to a repository of its own.

## What changed

- **Each published package.json.** Not private; `homepage`, `bugs`, and
  `repository` with its folder (npm's provenance checks the workflow
  against it); `files` lists the built `.js` and `.d.ts` files and the
  license files, so `tsbuildinfo` stays out, plus the declarations the
  built ones reference (`subtitle-files.d.ts` for `@celesta.studio/react`,
  `wgsl.d.ts` for `@celesta.studio/shader`); `publishConfig.access` is
  `public`. The peer dependency on `@celesta.studio/react` was `0.0.0`, left
  from before the first version bump, which would have named the `0.0.0`
  placeholder on npm; it is `workspace:^` now (`^<version>` once published).
  A README for npm's page says what the package is, that a composition does
  not install it, and which version to install.
- **`scripts/plugins/npm.mts`.**
  - `checkPublishable` accepts the `@celesta-plugin` scope too.
  - `stagePackage` writes the staged package.json through
    `publishedManifest`: each `workspace:` dependency becomes the version
    it is published at (`workspace:*` the version, `workspace:^` and
    `workspace:~` a range on it, as pnpm does), and the devDependencies are
    left out. The staged copy is outside the workspace, so pnpm would not
    replace them itself. A `workspace:` dependency on a package not
    published before it (a private one) is refused, so a package that
    depends on an unpublished one never reaches npm.
  - `missingReferences` names a declaration that a packed `.d.ts` file
    references with `/// <reference path>` but the package does not pack.
- **`scripts/plugins/publish-npm.mts`** passes the versions of the packages
  published so far (or already on npm) to `stagePackage`, and fails on a
  missing reference as on a missing entry point.
- **`scripts/plugins/version.mts`.** `workspaceFolders` reads the
  `packages` globs of pnpm-workspace.yaml (a plain list; a negated pattern
  is refused) and `npmPackages` keeps the packages not marked private, in
  dependency order, refusing packages that depend on one another.
  `bump-version.mts` bumps the version of each.
- **`scripts/plugins/npm-packages.mts`** prints the folders `npmPackages`
  gives, or with `--filters` pnpm's `--filter=<name>...` for each,
  so the workflows need not list them.
- **`.github/workflows/package.yml`.**
  - `validate` checks the version of every package `npmPackages` gives,
    with Node.js from mise; it fails when the script fails or lists none.
  - `verify-npm` installs the packages and their workspace dependencies
    (`--ignore-scripts`), generates `@celesta.studio/react`'s bindings
    (`codegen`, which needs Rust), builds, runs the publish with
    `--dry-run`, and uploads the built `dist` folders as the `npm-packages`
    artifact.
  - `npm` no longer installs or builds: it downloads `npm-packages` and
    publishes it. `@celesta.studio/react`'s `codegen` compiles crates (its
    `build` is `tsc -b`), and no build script should run in a job that can
    mint an npm token.
    `publish-npm.mts` needs no `node_modules`.
  - `release` downloads only the `celesta-*` artifacts, so the
    `npm-packages` artifact does not become a release asset.
- **`.github/workflows/ci.yml`** builds every npm package before
  `scripts/plugins`' tests, which pack them (`exporter` and `score` are not
  in `build:runtime`).
- **`packages/cli/src/cli.ts`.** `bundledPlugin` serves a first-party
  plugin's package in place of the plugin only when the CLI depends on it.
  Once CI built `@celesta-plugin/score`, the CLI's tests found it through
  pnpm's hidden hoisting (`node_modules/.pnpm/node_modules`) and ran it
  instead of reporting that no `score` plugin is installed. The packaged
  runtime holds only the CLI's dependencies, so it is unchanged.
- **`plugins/score/js/.gitignore`** ignores its build output, as code's
  does.
- **Docs.** The plugin guide (en, ja) installs the packages from npm instead
  of linking a checkout; the math page no longer says it is unpublished.

## Setting up the registry (maintainer, once)

As for plugin-kit (see the earlier note), for each published package,
`@celesta.studio/plugin-kit` and `plugin-build` included, since none is on
npm yet, and for each package that later stops being private:

1. The `@celesta.studio` and `@celesta-plugin` organizations on npmjs.com
   belong to the maintainer.
2. Publish a `0.0.0` placeholder of each by hand (name, version 0.0.0, a
   description, the license, and `repository` with its `directory`), not
   the real package.
3. Add each package's trusted publisher (`celesta-studio` / `Celesta`,
   workflow `package.yml`, environment `npm`) shortly before a release: an
   unused one expires after two days.
4. Create the repository's `npm` environment.

Follow-ups from the review are in
[`2026-12-14-npm-packages-follow-ups.md`](2026-12-14-npm-packages-follow-ups.md).

## Checks

- `pnpm --dir scripts/plugins test` after
  `pnpm $(node scripts/plugins/npm-packages.mts --filters) run build`
  (328 passed)
- `node scripts/plugins/publish-npm.mts --dry-run`, in the repository and
  in a copy with no `node_modules` and only the built `dist` folders, as
  the `npm` job has it
- Every staged package packed with `npm pack` and installed from the
  tarballs into an empty project with `react`, `@types/react`, and
  `typescript`: `tsc` with `skipLibCheck: false` checks an import of each.
  `@celesta.studio/exporter`'s declarations need `@types/node`, as a
  Node.js library's do.
- `pnpm --dir packages/website test`
- `node scripts/check-actions-lock.mts`
