// Publishes the packages in NPM_PACKAGES (version.mts) to npm, at Celesta's
// version: the release workflow (.github/workflows/package.yml) runs it after
// the GitHub release, and before it with --dry-run. Each package must pass
// checkPublishable (npm.mts) and be built (`pnpm run build:runtime`); one the
// registry already has at this version is skipped, so a rerun publishes only
// what an earlier run left. A pre-release goes to the `next` dist-tag, a
// release to `latest`. npm adds the repository's license files to each.
//
// npm authenticates through trusted publishing: the registry trusts
// package.yml in the `npm` environment of celesta-studio/Celesta, and npm
// (11.5.1 or later) exchanges the job's OIDC token for a short-lived one, and
// adds provenance. See docs/handoff/2026-12-09-plugin-kit-npm.md.
//
//   node scripts/plugins/publish-npm.mts [--dry-run]
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { checkPublishable, distTag, isPublished, npmSupportsTrustedPublishing, packedFiles, stagePackage } from './npm.mts';
import { NPM_PACKAGES, workspaceVersion } from './version.mts';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const { values } = parseArgs({ options: { 'dry-run': { type: 'boolean', default: false } } });
const dryRun = values['dry-run'];

function fail(message: string): never {
  console.error(`publish-npm.mts: ${message}`);
  process.exit(1);
}

function npm(args: string[], cwd = root) {
  return spawnSync('npm', args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], shell: process.platform === 'win32' });
}

const celestaVersion = workspaceVersion(readFileSync(join(root, 'Cargo.toml'), 'utf8'));
if (!dryRun) {
  const version = npm(['--version']).stdout ?? '';
  if (!npmSupportsTrustedPublishing(version)) fail(`npm ${version.trim()} cannot publish through trusted publishing; it needs 11.5.1 or later`);
}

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
  if (!files.some((file) => file.startsWith('dist/'))) fail(`${folder} has no dist/; run pnpm run build:runtime first`);
  console.log(`${spec} (${distTag(manifest.version)}): ${files.join(', ')}`);
  const published = npm(['publish', stage, '--tag', distTag(manifest.version), ...(dryRun ? ['--dry-run'] : [])]);
  if (published.status !== 0) fail(`npm publish ${spec} failed`);
}
