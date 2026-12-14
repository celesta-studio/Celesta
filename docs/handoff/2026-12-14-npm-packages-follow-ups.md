# npm packages: follow-ups from the review (2026-12-14)

The follow-ups from the review of #1052, listed in #1053, done before the
first npm release. See
[`2026-12-14-npm-packages.md`](2026-12-14-npm-packages.md) for the
publish itself.

## Docs that become npm pages

A package's README is its npm page until the next publish.

- `packages/exporter`, `packages/plugin-build`, and `plugins/code/js` no
  longer say the packages are not on npm. The exporter's README says how to
  install it, and that TypeScript users add `@types/node`. plugin-build's
  says to install the module's imports from npm at the same version.
- `plugins/score/js/README.md` is an npm page now, written like the others.
  Its notes on the synthesizer (exact arithmetic, the SHA-256 pins,
  `SYNTH_VERSION`) moved to `plugins/score/README.md`. The build-and-try
  steps and the #107 note in `plugins/code/js/README.md` moved to
  `plugins/code/README.md`.
- Repository-relative links in published READMEs (the exporter's, code's)
  are absolute GitHub links, which work on npmjs.com.
- The React-based packages' READMEs install `@types/react` with the package.
  npm installs the `react` peer, but their `.d.ts` files need its types.
- `skills/celesta/references/plugins.md` and `examples/plugins/README.md`
  install the packages from npm instead of linking a checkout.
- The plugin guide (en, ja) no longer lists `@celesta.studio/exporter` among
  the packages Celesta supplies to a plugin: the CLI does not depend on it,
  so `resolveSharedRuntime` cannot resolve it, and it is a Node.js library.
  It also no longer calls `score` an included plugin: a project adds it with
  `celesta plugin add score`, and `bundledPlugin` serves only the CLI's
  dependencies.
- The earlier note said `@celesta.studio/cli` was made private in #1052; it
  was private already. `@celesta.studio/web` was made private there, and the
  reason given (a dependency on `externals/`) did not hold, as that is a
  devDependency: its worker bundles the source of `@celesta.studio/lottie`
  into its build. The note and `npmPackages`' comment say so now. They also
  said `@celesta.studio/react`'s build compiles crates: its `codegen` does.

## The publish

- **Every package must be on the registry first.** `publish-npm.mts` reads
  each package's `latest` dist-tag before it publishes any, a dry run too.
  A package the registry does not have (no `0.0.0` placeholder, so no
  trusted publisher) fails the run, naming each such package. So the
  release's `verify-npm` job stops on it, before `gh release create`,
  instead of the `npm` job failing partway through. The first release needs
  17 placeholders, and trusted publishers expire two days after they are
  added unused.
- **The dist-tag is chosen from `latest` as it is at publish time.** The
  check above does not keep what it read: each package reads `latest` again
  just before it is published, so a fix to an older series released while a
  newer release publishes still goes to `release-<major>.<minor>`, not
  `latest`. The `npm` job also runs in one `npm-publish` concurrency group
  (`queue: max`, as `update-homebrew` does), so two releases never publish
  at the same time.
- **An empty list fails.** `publish-npm.mts` and `npm-packages.mts` fail
  when `npmPackages` gives no packages. `workspaceFolders` refuses an empty
  `packages` list, and reads one whose items start in the key's column
  (`packages:` then `- "packages/*"`), which is valid YAML it used to read
  as empty.
- **Staging folders are named after the package**
  (`<staging>/@celesta.studio/math`), not after its folder: `packages/x`
  and `plugins/x/js` would have been staged into one folder and merged.
  Staging a package twice is refused.
- **No lifecycle script runs.** `pnpm publish` and `npm pack` get
  `--ignore-scripts`, so a later `prepack` or `prepare` cannot run in the
  job that can mint an npm token.
- **The artifact holds exactly what was packed.** `npm-packages.mts
  --packed` prints every file each package packs, after the build.
  `verify-npm` tars those files and uploads the tarball as `npm-packages`;
  the `npm` job extracts it into its checkout. The fixed globs
  (`packages/*/dist`, `plugins/*/js/dist`) would have left out, without an
  error, a built file outside them that is neither an entry point nor a
  declaration's reference.
- **The workflows assign `npm-packages.mts --filters` to a variable** before
  passing it to pnpm (`package.yml`'s `verify-npm`, `ci.yml`'s build), so a
  failing script stops the step instead of running pnpm unfiltered.
- Comments: `publishedRange`'s JSDoc names its real parameters;
  `publish-npm.mts`'s header says a `workspace:^` dependency becomes
  `^<version>`; `npm-packages.mts` names both workflows.

## Tests

- `publish-npm.test.mts`: the stand-in `npm view` answers `version` and
  `dist-tags.latest` separately. New: a rerun where only
  `@celesta.studio/math` is published, which skips it and gives
  `@celesta.studio/layout` its version (the map `publish-npm.mts` keeps for
  packages already on the registry); and a dry run refused, publishing
  nothing, when two packages have no placeholder.
- `npm.test.mts`: `packages/score` and `plugins/score/js` stage into
  separate folders; staging one twice is refused.
- `version.test.mts`: a `packages` list in the key's column, and an empty
  one.

## Checks

- `pnpm --dir scripts/plugins test` after
  `pnpm --dir packages/react run codegen --locked`, `pnpm run build:runtime`,
  and the npm packages' build (333 passed). Run the build under bash, as
  the workflows do: zsh does not split an unquoted `$filters`, so pnpm
  matches no project.
- `node scripts/plugins/publish-npm.mts --dry-run` against the registry:
  every package has its `0.0.0` placeholder, so it reaches the end.
- `node scripts/plugins/npm-packages.mts --packed` lists each package's
  README, package.json, built files, and `subtitle-files.d.ts` and
  `wgsl.d.ts`.
- `pnpm --dir packages/website test` (57 passed)
- `node scripts/check-actions-lock.mts`
