import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, describe, expect, it } from 'vitest';

import { checkPublishable, distTag, isPublished, npmSupportsTrustedPublishing, packedFiles, stagePackage } from '../npm.mts';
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
    expect(distTag('0.11.0-alpha.1')).toBe('next');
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

  it('refuses a repository that does not name its folder, which provenance checks', () => {
    expect(() =>
      checkPublishable(manifest({ repository: { type: 'git', url: 'git+https://github.com/celesta-studio/Celesta.git' } }), 'packages/plugin-kit', '0.11.0'),
    ).toThrow('packages/plugin-kit/package.json: repository must be celesta-studio/Celesta with directory packages/plugin-kit');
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
    expect(await isPublished('@celesta.studio/plugin-kit', '0.11.0', async () => '0.11.0')).toBe(true);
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

describe('npmSupportsTrustedPublishing', () => {
  it('needs npm 11.5.1 or later', () => {
    expect(npmSupportsTrustedPublishing('11.5.1')).toBe(true);
    expect(npmSupportsTrustedPublishing('12.0.0')).toBe(true);
    expect(npmSupportsTrustedPublishing('11.5.0')).toBe(false);
    expect(npmSupportsTrustedPublishing('10.9.2')).toBe(false);
  });
});

// The package as built by `pnpm run build:runtime` (repository root).
describe('stagePackage', () => {
  it.each(NPM_PACKAGES)('packs %s with its declarations, code, README and both licenses, and nothing else', (folder) => {
    const into = mkdtempSync(join(tmpdir(), 'celesta-npm-stage-'));
    scratch.push(into);
    const stage = stagePackage(repository, folder, into);
    expect(packedFiles(stage)).toEqual(['LICENSE-APACHE', 'LICENSE-MIT', 'README.md', 'dist/index.d.ts', 'dist/index.js', 'package.json']);
  }, 60_000);
});
