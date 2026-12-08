// publish-npm.mts against a stand-in `npm` on PATH that records how it was
// called. The packages are the repository's, as `pnpm run build:runtime`
// (repository root) built them. The stand-in is a shell script, so these run
// outside Windows only.
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

const script = resolve(dirname(fileURLToPath(import.meta.url)), '..', 'publish-npm.mts');

let bin: string;
let calls: string;

/** A stand-in npm: `--version` prints `version`; `view` answers `view` (404 when undefined); `publish` exits with `publish`. */
function npm({ version = '11.20.0', view, publish = 0 }: { version?: string; view?: string; publish?: number } = {}) {
  const realNpm = spawnSync('sh', ['-c', 'command -v npm'], { encoding: 'utf8' }).stdout.trim();
  writeFileSync(
    join(bin, 'npm'),
    [
      '#!/bin/sh',
      `printf '%s\\n' "$*" >> ${JSON.stringify(calls)}`,
      'case "$1" in',
      `  --version) echo ${version} ;;`,
      view === undefined ? "  view) echo 'npm error code E404' >&2; exit 1 ;;" : `  view) echo ${view} ;;`,
      // Packing runs the real npm, so the file list is what it would publish.
      `  pack) exec ${JSON.stringify(realNpm)} "$@" ;;`,
      `  publish) exit ${publish} ;;`,
      'esac',
      '',
    ].join('\n'),
  );
  chmodSync(join(bin, 'npm'), 0o755);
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
    .filter((line) => line.startsWith('publish '));

beforeEach(() => {
  bin = mkdtempSync(join(tmpdir(), 'celesta-fake-npm-'));
  calls = join(bin, 'calls');
  writeFileSync(calls, '');
});

afterEach(() => {
  rmSync(bin, { recursive: true, force: true });
});

describe.skipIf(process.platform === 'win32')('publish-npm.mts', () => {
  it('dry-runs the publish to latest without provenance', () => {
    npm();
    const result = run(['--dry-run']);
    expect(result.status, result.stderr).toBe(0);
    const [call] = published();
    expect(call).toMatch(/ --tag latest --dry-run$/);
    expect(call).not.toContain('--provenance');
  }, 60_000);

  it('publishes with provenance, which fails rather than leaving it out', () => {
    npm();
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(published()[0]).toMatch(/ --tag latest --provenance$/);
  }, 60_000);

  it('skips a version the registry already has', () => {
    const { version } = JSON.parse(readFileSync(resolve(dirname(script), '..', '..', 'packages', 'plugin-kit', 'package.json'), 'utf8'));
    npm({ view: version });
    const result = run();
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain(`@celesta.studio/plugin-kit@${version}: already published`);
    expect(published()).toEqual([]);
  }, 60_000);

  it('refuses an npm too old for trusted publishing, even for a dry run', () => {
    npm({ version: '10.9.2' });
    const result = run(['--dry-run']);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('npm 10.9.2 cannot publish through trusted publishing; it needs 11.5.1 or later');
  });

  it('says what to check when the publish fails', () => {
    npm({ publish: 1 });
    const result = run();
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/npm publish @celesta\.studio\/plugin-kit@\S+ failed.*trusted publisher.*package\.yml.*docs\/handoff\/2026-12-09-plugin-kit-npm\.md/s);
  }, 60_000);
});
