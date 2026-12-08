// Publishes the packages in NPM_PACKAGES (version.mts) to npm, at Celesta's
// version: the release workflow (.github/workflows/package.yml) runs it after
// the GitHub release, and before it with --dry-run. Each package must pass
// checkPublishable (npm.mts) and be built (`pnpm run build:runtime`), with
// every entry point its package.json names in what it packs; one the
// registry already has at this version is skipped, so a rerun publishes
// only what an earlier run left. A pre-release goes to the `next` dist-tag, a
// release to `latest`, or to `release-<major>.<minor>` when `latest` is
// already newer. stagePackage adds the repository's license files to each.
//
// npm authenticates through trusted publishing: the registry trusts
// package.yml in the `npm` environment of celesta-studio/Celesta, and npm
// (11.5.1 or later) exchanges the job's OIDC token for a short-lived one. A
// real publish passes --provenance, so it fails instead of leaving the
// provenance out. See docs/handoff/2026-12-09-plugin-kit-npm.md.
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
  npmSupportsTrustedPublishing,
  packedFiles,
  stagePackage,
} from './npm.mts';
import { NPM_PACKAGES, workspaceVersion } from './version.mts';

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
const npmVersion = (spawnSync('npm', ['--version'], { encoding: 'utf8', shell }).stdout ?? '').trim();
if (!npmSupportsTrustedPublishing(npmVersion)) fail(`npm ${npmVersion || '(not found)'} cannot publish through trusted publishing; it needs 11.5.1 or later`);

const staging = mkdtempSync(join(tmpdir(), 'celesta-npm-'));
process.on('exit', () => rmSync(staging, { recursive: true, force: true }));

for (const folder of NPM_PACKAGES) {
  const manifest = JSON.parse(readFileSync(join(root, folder, 'package.json'), 'utf8'));
  try {
    checkPublishable(manifest, folder, celestaVersion);
  } catch (error) {
    fail((error as Error).message);
  }
  const spec = `${manifest.name}@${manifest.version}`;
  if (await isPublished(manifest.name, manifest.version)) {
    console.log(`${spec}: already published`);
    continue;
  }
  const stage = stagePackage(root, folder, staging);
  const files = packedFiles(stage);
  const missing = missingEntryPoints(manifest, files);
  if (missing.length > 0) fail(`${folder} would not hold ${missing.join(', ')}; run pnpm run build:runtime first`);
  const tag = distTag(manifest.version, await latestVersion(manifest.name));
  console.log(`${spec} (${tag}): ${files.join(', ')}`);
  const published = spawnSync('npm', ['publish', stage, '--tag', tag, ...(dryRun ? ['--dry-run'] : ['--provenance'])], {
    cwd: root,
    stdio: 'inherit',
    shell,
  });
  if (published.status !== 0) {
    fail(
      `npm publish ${spec} failed. An ENEEDAUTH or E403 here usually means npm did not trust this run: check the package's ` +
        'trusted publisher on npmjs.com (celesta-studio / Celesta, workflow package.yml, environment npm) and ' +
        'docs/handoff/2026-12-09-plugin-kit-npm.md',
    );
  }
}
