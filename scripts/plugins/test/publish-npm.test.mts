// publish-npm.mts against a stand-in `npm` (which reads the registry and
// packs) and `pnpm` (which publishes) on PATH that record how they were
// called. The packages are the repository's, as
// `pnpm $(node scripts/plugins/npm-packages.mts --filters) run build`
// (repository root) built them. The stand-ins are shell scripts, so these
// run outside Windows only.
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { npmPackages } from '../version.mts';

const script = resolve(dirname(fileURLToPath(import.meta.url)), '..', 'publish-npm.mts');
const npmFolders = npmPackages(resolve(dirname(script), '..', '..'));

let bin: string;
let calls: string;

function stand(name: string, lines: string[]) {
  writeFileSync(join(bin, name), ['#!/bin/sh', `printf '%s\\n' "${name} $*" >> ${JSON.stringify(calls)}`, ...lines, ''].join('\n'));
  chmodSync(join(bin, name), 0o755);
}

/**
 * Stand-ins: npm's `view` answers `view` (404 when undefined) and `pack`
 * runs the real npm, so the file list is what it would publish; pnpm's
 * `--version` prints `pnpmVersion` and `publish` exits with `publish`.
 */
function tools({ pnpmVersion = '12.24.0', view, publish = 0 }: { pnpmVersion?: string; view?: string; publish?: number } = {}) {
  const realNpm = spawnSync('sh', ['-c', 'command -v npm'], { encoding: 'utf8' }).stdout.trim();
  stand('npm', [
    'case "$1" in',
    view === undefined ? "  view) echo 'npm error code E404' >&2; exit 1 ;;" : `  view) echo ${view} ;;`,
    `  pack) exec ${JSON.stringify(realNpm)} "$@" ;;`,
    'esac',
  ]);
  stand('pnpm', ['case "$1" in', `  --version) echo ${pnpmVersion} ;;`, `  publish) exit ${publish} ;;`, 'esac']);
}

function run(args: string[] = []) {
  return spawnSync(process.execPath, [script, ...args], {
    encoding: 'utf8',
    env: { ...process.env, PATH: `${bin}${delimiter}${process.env.PATH}` },
  });
}

const published = () =>
  readFileSync(calls, 'utf8')
    .split('\n')
    .filter((line) => line.startsWith('pnpm publish '));

beforeEach(() => {
  bin = mkdtempSync(join(tmpdir(), 'celesta-fake-npm-'));
  calls = join(bin, 'calls');
  writeFileSync(calls, '');
});

afterEach(() => {
  rmSync(bin, { recursive: true, force: true });
});

describe.skipIf(process.platform === 'win32')('publish-npm.mts', () => {
  it('dry-runs the publish with pnpm to latest without provenance, each package after those it depends on', () => {
    tools();
    const result = run(['--dry-run']);
    expect(result.status, result.stderr).toBe(0);
    const calls = published();
    expect(calls).toHaveLength(npmFolders.length);
    // stagePackage names a staged package after its folder, or its plugin's.
    const staged = npmFolders.map((folder) => folder.replace(/\/js$/, '').split('/').pop());
    calls.forEach((call, index) => {
      expect(call).toMatch(new RegExp(`^pnpm publish \\S+/${staged[index]} --tag latest --access public --no-git-checks --dry-run$`));
    });
  }, 120_000);

  it('publishes with provenance, which fails rather than leaving it out', () => {
    tools();
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(published()[0]).toMatch(/ --tag latest --access public --no-git-checks --provenance$/);
  }, 120_000);

  it('skips a version the registry already has', () => {
    const { version } = JSON.parse(readFileSync(resolve(dirname(script), '..', '..', 'packages', 'plugin-kit', 'package.json'), 'utf8'));
    tools({ view: version });
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain(`@celesta.studio/plugin-kit@${version}: already published`);
    expect(published()).toEqual([]);
  }, 60_000);

  it('refuses a pnpm too old for trusted publishing, even for a dry run', () => {
    tools({ pnpmVersion: '10.20.0' });
    const result = run(['--dry-run']);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('pnpm 10.20.0 cannot publish through trusted publishing; it needs 12.12.1 or later');
  });

  it('says what to check when the publish fails', () => {
    tools({ publish: 1 });
    const result = run();
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/pnpm publish @celesta\.studio\/math@\S+ failed.*trusted publisher.*package\.yml.*--loglevel=debug.*docs\/handoff\/2026-12-09-plugin-kit-npm\.md/s);
  }, 60_000);
});
