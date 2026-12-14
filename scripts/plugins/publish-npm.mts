// Publishes the packages npmPackages (version.mts) names, every workspace
// package not marked private, to npm, at Celesta's version: the release
// workflow (.github/workflows/package.yml) runs it after the GitHub release,
// and before it with --dry-run. Each package must pass checkPublishable
// (npm.mts) and be built
// (`pnpm $(node scripts/plugins/npm-packages.mts --filters) run build`), with
// every entry point its package.json names in what it packs; one the
// registry already has at this version is skipped, so a rerun publishes
// only what an earlier run left. Every package must already be on the
// registry, as the 0.0.0 placeholder its trusted publisher is set on: the
// script checks them all before it publishes any, a dry run too, so the
// release's verify-npm job stops on a missing one before the release is
// created. A pre-release goes to the `next` dist-tag, a release to `latest`,
// or to `release-<major>.<minor>` when `latest` is already newer.
// stagePackage adds the repository's license files to each, and gives each
// dependency on a workspace package as a range on the version it is
// published at (publishedRange in npm.mts: `workspace:*` the version,
// `workspace:^` `^<version>`): npmPackages puts a package after those it
// depends on, which are published first, and one that depends on a private
// package (such as one under externals/) is refused. Each declaration file
// a packed one references must be packed too. No lifecycle script runs:
// this job can mint an npm token.
//
// pnpm publishes, authenticating through npm's trusted publishing: the
// registry trusts package.yml in the `npm` environment of
// celesta-studio/Celesta, and pnpm (12.12.1 or later) exchanges the job's
// OIDC token for a short-lived one, kept in memory. A real publish passes
// --provenance, so it fails instead of leaving the provenance out. pnpm's git
// checks are skipped: the release runs on a tag, and the folder published is
// a copy. npm reads the registry and lists what a package packs. See
// docs/handoff/2026-12-09-plugin-kit-npm.md.
//
//   node scripts/plugins/publish-npm.mts [--dry-run]
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import {
  checkPublishable,
  distTag,
  isPublished,
  latestVersion,
  missingEntryPoints,
  missingReferences,
  packedFiles,
  pnpmSupportsTrustedPublishing,
  stagePackage,
} from './npm.mts';
import { npmPackages, workspaceVersion } from './version.mts';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const { values } = parseArgs({ options: { 'dry-run': { type: 'boolean', default: false } } });
const dryRun = values['dry-run'];

function fail(message: string): never {
  console.error(`publish-npm.mts: ${message}`);
  process.exit(1);
}

const shell = process.platform === 'win32';

const celestaVersion = workspaceVersion(readFileSync(join(root, 'Cargo.toml'), 'utf8'));
// Checked for a dry run too, so the release's verify-npm job finds it first.
const pnpmVersion = (spawnSync('pnpm', ['--version'], { encoding: 'utf8', shell }).stdout ?? '').trim();
if (!pnpmSupportsTrustedPublishing(pnpmVersion)) {
  fail(`pnpm ${pnpmVersion || '(not found)'} cannot publish through trusted publishing; it needs 12.12.1 or later`);
}

const staging = mkdtempSync(join(tmpdir(), 'celesta-npm-'));
process.on('exit', () => rmSync(staging, { recursive: true, force: true }));

const packages = npmPackages(root).map((folder) => {
  const manifest = JSON.parse(readFileSync(join(root, folder, 'package.json'), 'utf8'));
  try {
    checkPublishable(manifest, folder, celestaVersion);
  } catch (error) {
    fail((error as Error).message);
  }
  return { folder, manifest };
});
if (packages.length === 0) fail('npmPackages (scripts/plugins/version.mts) gives no packages to publish');

// What each package's `latest` dist-tag points at. A package the registry
// does not have cannot be published here: trusted publishing is set on its
// placeholder.
const latest = new Map<string, string>();
const unregistered: string[] = [];
for (const { manifest } of packages) {
  const version = await latestVersion(manifest.name);
  if (version === undefined) unregistered.push(manifest.name);
  else latest.set(manifest.name, version);
}
if (unregistered.length > 0) {
  fail(
    `the registry does not have ${unregistered.join(', ')}. Publish a 0.0.0 placeholder of each by hand and add its trusted ` +
      'publisher, as docs/handoff/2026-12-14-npm-packages.md says',
  );
}

// The packages published by now, or already published, by name, with their versions.
const versions = new Map<string, string>();

for (const { folder, manifest } of packages) {
  const spec = `${manifest.name}@${manifest.version}`;
  if (await isPublished(manifest.name, manifest.version)) {
    console.log(`${spec}: already published`);
    versions.set(manifest.name, manifest.version);
    continue;
  }
  let stage: string;
  try {
    stage = stagePackage(root, folder, staging, versions);
  } catch (error) {
    fail((error as Error).message);
  }
  const files = packedFiles(stage);
  const missing = [...missingEntryPoints(manifest, files), ...missingReferences(stage, files)];
  if (missing.length > 0) fail(`${folder} would not hold ${missing.join(', ')}; build it first, or add them to its files list`);
  const tag = distTag(manifest.version, latest.get(manifest.name));
  console.log(`${spec} (${tag}): ${files.join(', ')}`);
  const published = spawnSync(
    'pnpm',
    [
      'publish',
      stage,
      '--tag',
      tag,
      '--access',
      'public',
      '--no-git-checks',
      '--ignore-scripts',
      ...(dryRun ? ['--dry-run'] : ['--provenance']),
    ],
    { cwd: root, stdio: 'inherit', shell },
  );
  if (published.status !== 0) {
    fail(
      `pnpm publish ${spec} failed. An ENEEDAUTH or E403 here usually means the registry did not trust this run: check the ` +
        "package's trusted publisher on npmjs.com (celesta-studio / Celesta, workflow package.yml, environment npm); " +
        'rerunning with --loglevel=debug shows why pnpm fell back from trusted publishing. See ' +
        'docs/handoff/2026-12-09-plugin-kit-npm.md',
    );
  }
  versions.set(manifest.name, manifest.version);
}
