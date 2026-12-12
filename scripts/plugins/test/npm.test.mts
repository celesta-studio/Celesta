import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, describe, expect, it } from 'vitest';

import {
  checkPublishable,
  distTag,
  isPublished,
  latestVersion,
  missingEntryPoints,
  packedFiles,
  pnpmSupportsTrustedPublishing,
  stagePackage,
} from '../npm.mts';
import { NPM_PACKAGES, workspaceVersion } from '../version.mts';

const repository = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');
const celestaVersion = workspaceVersion(readFileSync(join(repository, 'Cargo.toml'), 'utf8'));

const scratch: string[] = [];
afterEach(() => {
  for (const dir of scratch.splice(0)) rmSync(dir, { recursive: true, force: true });
});

const manifest = (fields: object = {}) => ({
  name: '@celesta.studio/plugin-kit',
  version: '0.11.0',
  license: 'MIT OR Apache-2.0',
  repository: { type: 'git', url: 'git+https://github.com/celesta-studio/Celesta.git', directory: 'packages/plugin-kit' },
  files: ['dist/**/*.js', 'dist/**/*.d.ts'],
  ...fields,
});

describe('distTag', () => {
  it('tags a release latest and a pre-release next', () => {
    expect(distTag('0.11.0')).toBe('latest');
    expect(distTag('0.11.0', '0.10.2')).toBe('latest');
    expect(distTag('0.11.0-alpha.1')).toBe('next');
    expect(distTag('0.11.0-alpha.1', '0.12.0')).toBe('next');
  });

  it('keeps latest on a newer release when an older line gets a fix', () => {
    expect(distTag('0.10.3', '0.11.0')).toBe('release-0.10');
    expect(distTag('0.11.0', '0.11.0')).toBe('latest');
  });
});

describe('latestVersion', () => {
  it("reads the registry's latest dist-tag", async () => {
    expect(await latestVersion('@celesta.studio/plugin-kit', async () => '0.11.0\n')).toBe('0.11.0');
  });

  it('is undefined for a package the registry does not have yet', async () => {
    const missing = async () => {
      throw Object.assign(new Error('npm error code E404'), { stderr: 'npm error code E404' });
    };
    expect(await latestVersion('@celesta.studio/plugin-kit', missing)).toBeUndefined();
  });
});

describe('missingEntryPoints', () => {
  const entries = { main: './dist/index.js', types: './dist/index.d.ts', exports: { '.': { types: './dist/index.d.ts', default: './dist/index.js' }, './package.json': './package.json' } };

  it('is empty when main, types and every export are packed', () => {
    expect(missingEntryPoints(entries, ['dist/index.d.ts', 'dist/index.js', 'package.json'])).toEqual([]);
  });

  it('names each entry point the package would not hold', () => {
    expect(missingEntryPoints(entries, ['dist/other.js', 'package.json'])).toEqual(['dist/index.d.ts', 'dist/index.js']);
  });

  it("names a command's program the package would not hold", () => {
    const command = { bin: { 'celesta-plugin-build': './dist/cli.js' }, exports: { './package.json': './package.json' } };
    expect(missingEntryPoints(command, ['dist/cli.js', 'package.json'])).toEqual([]);
    expect(missingEntryPoints(command, ['package.json'])).toEqual(['dist/cli.js']);
  });
});

describe('checkPublishable', () => {
  it('accepts a package that follows Celesta and says where it comes from', () => {
    expect(() => checkPublishable(manifest(), 'packages/plugin-kit', '0.11.0')).not.toThrow();
  });

  it("refuses a private package", () => {
    expect(() => checkPublishable(manifest({ private: true }), 'packages/plugin-kit', '0.11.0')).toThrow(
      'packages/plugin-kit/package.json: it is private',
    );
  });

  it("refuses a version other than Celesta's", () => {
    expect(() => checkPublishable(manifest({ version: '0.10.0' }), 'packages/plugin-kit', '0.11.0')).toThrow(
      "packages/plugin-kit/package.json: version 0.10.0 is not Celesta's 0.11.0; run node scripts/plugins/bump-version.mts",
    );
  });

  it('refuses a repository that is not this one, or does not name the folder', () => {
    const message = 'packages/plugin-kit/package.json: repository must be celesta-studio/Celesta with directory packages/plugin-kit';
    const repository = (url: string, directory?: string) => manifest({ repository: { type: 'git', url, ...(directory ? { directory } : {}) } });
    for (const wrong of [
      repository('git+https://github.com/celesta-studio/Celesta.git'),
      repository('git+https://notgithub.com/celesta-studio/Celesta.git', 'packages/plugin-kit'),
      repository('git+https://github.com/someone-else/Celesta.git', 'packages/plugin-kit'),
      repository('git+https://github.com/celesta-studio/Celesta.git', 'packages/other'),
    ]) {
      expect(() => checkPublishable(wrong, 'packages/plugin-kit', '0.11.0')).toThrow(message);
    }
  });

  it('refuses a package without a license or a files list', () => {
    expect(() => checkPublishable(manifest({ license: undefined }), 'packages/plugin-kit', '0.11.0')).toThrow('license');
    expect(() => checkPublishable(manifest({ files: undefined }), 'packages/plugin-kit', '0.11.0')).toThrow('files');
  });

  it.each(NPM_PACKAGES)('accepts the repository package %s', (folder) => {
    const own = JSON.parse(readFileSync(join(repository, folder, 'package.json'), 'utf8'));
    expect(() => checkPublishable(own, folder, celestaVersion)).not.toThrow();
  });
});

describe('isPublished', () => {
  it('is true when the registry has the version', async () => {
    expect(await isPublished('@celesta.studio/plugin-kit', '0.11.0', async () => '0.11.0\n')).toBe(true);
  });

  it('is false when the registry has no such package or version', async () => {
    const missing = async () => {
      throw Object.assign(new Error('npm error code E404'), { stderr: 'npm error code E404\nnpm error 404 Not Found' });
    };
    expect(await isPublished('@celesta.studio/plugin-kit', '0.11.0', missing)).toBe(false);
    expect(await isPublished('@celesta.studio/plugin-kit', '0.11.0', async () => '')).toBe(false);
  });

  it('fails on any other error, so a network failure does not publish twice', async () => {
    const offline = async () => {
      throw Object.assign(new Error('npm error code ECONNRESET'), { stderr: 'npm error code ECONNRESET' });
    };
    await expect(isPublished('@celesta.studio/plugin-kit', '0.11.0', offline)).rejects.toThrow('ECONNRESET');
  });
});

describe('pnpmSupportsTrustedPublishing', () => {
  it('needs pnpm 12.12.1 or later', () => {
    expect(pnpmSupportsTrustedPublishing('12.12.1')).toBe(true);
    expect(pnpmSupportsTrustedPublishing('12.24.0\n')).toBe(true);
    expect(pnpmSupportsTrustedPublishing('13.0.0')).toBe(true);
    expect(pnpmSupportsTrustedPublishing('12.12.0')).toBe(false);
    expect(pnpmSupportsTrustedPublishing('10.20.0')).toBe(false);
  });
});

// The package as built by `pnpm run build:runtime` (repository root).
describe('stagePackage', () => {
  // What each package packs besides its README, its package.json and both licenses.
  const built: Record<string, string[]> = {
    'packages/plugin-kit': ['dist/index.d.ts', 'dist/index.js'],
    'packages/plugin-build': [
      'dist/build.js',
      'dist/cargo-config.js',
      'dist/cargo.js',
      'dist/cli.js',
      'dist/licenses.js',
      'dist/manifest.js',
      'dist/platform.js',
      'dist/range.js',
      'dist/rust-licenses.js',
      'dist/skills.js',
      'dist/zip.js',
    ],
  };

  it('knows what every published package packs', () => {
    expect(Object.keys(built).sort()).toEqual([...NPM_PACKAGES].sort());
  });

  it.each(NPM_PACKAGES)('packs %s with its code, README and both licenses, and nothing else', (folder) => {
    const into = mkdtempSync(join(tmpdir(), 'celesta-npm-stage-'));
    scratch.push(into);
    const stage = stagePackage(repository, folder, into);
    const files = packedFiles(stage);
    expect(files).toEqual(['LICENSE-APACHE', 'LICENSE-MIT', 'README.md', ...(built[folder] ?? []), 'package.json'].sort());
    expect(missingEntryPoints(JSON.parse(readFileSync(join(stage, 'package.json'), 'utf8')), files)).toEqual([]);
  }, 60_000);
});
