import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
  missingReferences,
  packedFiles,
  pnpmSupportsTrustedPublishing,
  publishedManifest,
  publishedRange,
  stagePackage,
} from '../npm.mts';
import { npmPackages, workspaceVersion } from '../version.mts';

const repository = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');
const npmFolders = npmPackages(repository);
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

  it('accepts a plugin package, and refuses a package in another scope', () => {
    const code = (name: string) =>
      manifest({ name, repository: { type: 'git', url: 'git+https://github.com/celesta-studio/Celesta.git', directory: 'plugins/code/js' } });
    expect(() => checkPublishable(code('@celesta-plugin/code'), 'plugins/code/js', '0.11.0')).not.toThrow();
    expect(() => checkPublishable(code('@someone/code'), 'plugins/code/js', '0.11.0')).toThrow(
      'plugins/code/js/package.json: name must be in the @celesta.studio or @celesta-plugin scope',
    );
  });

  it('refuses a package without a license or a files list', () => {
    expect(() => checkPublishable(manifest({ license: undefined }), 'packages/plugin-kit', '0.11.0')).toThrow('license');
    expect(() => checkPublishable(manifest({ files: undefined }), 'packages/plugin-kit', '0.11.0')).toThrow('files');
  });

  it.each(npmFolders)('accepts the repository package %s', (folder) => {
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

describe('publishedRange', () => {
  it("gives a workspace dependency as the range pnpm would publish", () => {
    expect(publishedRange('workspace:*', '0.11.0')).toBe('0.11.0');
    expect(publishedRange('workspace:^', '0.11.0')).toBe('^0.11.0');
    expect(publishedRange('workspace:~', '0.11.0-alpha.1')).toBe('~0.11.0-alpha.1');
    expect(publishedRange('workspace:>=0.10.0', '0.11.0')).toBe('>=0.10.0');
    expect(publishedRange('^19.3.0', '0.11.0')).toBe('^19.3.0');
  });
});

describe('publishedManifest', () => {
  const layout = {
    name: '@celesta.studio/layout',
    version: '0.11.0',
    dependencies: { '@celesta.studio/math': 'workspace:*', fflate: '^0.8.4' },
    peerDependencies: { '@celesta.studio/react': 'workspace:^', react: '^19.3.0' },
    devDependencies: { '@celesta.studio/cli': 'workspace:*', vitest: '^5.0.3' },
  };
  const published = new Map([
    ['@celesta.studio/math', '0.11.0'],
    ['@celesta.studio/react', '0.11.0'],
  ]);

  it('gives each workspace dependency as a version and leaves the devDependencies out', () => {
    expect(publishedManifest(layout, published, 'packages/layout/package.json')).toEqual({
      name: '@celesta.studio/layout',
      version: '0.11.0',
      dependencies: { '@celesta.studio/math': '0.11.0', fflate: '^0.8.4' },
      peerDependencies: { '@celesta.studio/react': '^0.11.0', react: '^19.3.0' },
    });
  });

  it('refuses a workspace dependency on a package not published before it', () => {
    const lottie = { ...layout, dependencies: { '@celesta.studio/lottie': 'workspace:*' } };
    expect(() => publishedManifest(lottie, published, 'packages/layout/package.json')).toThrow(
      'packages/layout/package.json: its dependencies has @celesta.studio/lottie, which is not published to npm: it is private',
    );
    expect(() => publishedManifest(layout, new Map(), 'packages/layout/package.json')).toThrow(
      'its dependencies has @celesta.studio/math',
    );
  });
});

describe('missingReferences', () => {
  it("names a declaration a packed one references that the package would not hold", () => {
    const stage = mkdtempSync(join(tmpdir(), 'celesta-npm-references-'));
    scratch.push(stage);
    mkdirSync(join(stage, 'dist'));
    writeFileSync(join(stage, 'dist', 'index.d.ts'), '/// <reference path="../wgsl.d.ts" preserve="true" />\nexport {};\n');
    expect(missingReferences(stage, ['dist/index.d.ts', 'dist/index.js'])).toEqual(['wgsl.d.ts']);
    writeFileSync(join(stage, 'wgsl.d.ts'), "declare module '*.wgsl' {}\n");
    expect(missingReferences(stage, ['dist/index.d.ts', 'dist/index.js', 'wgsl.d.ts'])).toEqual([]);
  });
});

describe('stagePackage', () => {
  it('names the folder after the package, so packages/x and plugins/x/js are kept apart', () => {
    const root = mkdtempSync(join(tmpdir(), 'celesta-npm-root-'));
    const into = mkdtempSync(join(tmpdir(), 'celesta-npm-stage-'));
    scratch.push(root, into);
    for (const file of ['LICENSE-MIT', 'LICENSE-APACHE']) writeFileSync(join(root, file), file);
    const write = (folder: string, name: string, file: string) => {
      mkdirSync(join(root, folder), { recursive: true });
      writeFileSync(join(root, folder, 'package.json'), JSON.stringify({ name, version: '1.0.0' }));
      writeFileSync(join(root, folder, file), name);
    };
    write('packages/score', '@celesta.studio/score', 'a.js');
    write('plugins/score/js', '@celesta-plugin/score', 'b.js');
    const studio = stagePackage(root, 'packages/score', into, new Map());
    const plugin = stagePackage(root, 'plugins/score/js', into, new Map());
    expect(studio).toBe(join(into, '@celesta.studio', 'score'));
    expect(plugin).toBe(join(into, '@celesta-plugin', 'score'));
    expect(readFileSync(join(studio, 'a.js'), 'utf8')).toBe('@celesta.studio/score');
    expect(readFileSync(join(plugin, 'b.js'), 'utf8')).toBe('@celesta-plugin/score');
    expect(existsSync(join(studio, 'b.js'))).toBe(false);
    expect(existsSync(join(plugin, 'a.js'))).toBe(false);
    expect(() => stagePackage(root, 'packages/score', into, new Map())).toThrow('packages/score/package.json: @celesta.studio/score is staged already');
  });
});

// The packages as built by `pnpm $(node scripts/plugins/npm-packages.mts --filters) run build`.
describe('stagePackage with the repository\'s packages', () => {
  // Each package's version, as the publish has it once the packages before it are published.
  const versions = new Map(
    npmFolders.map((folder): [string, string] => {
      const { name, version } = JSON.parse(readFileSync(join(repository, folder, 'package.json'), 'utf8'));
      return [name, version];
    }),
  );
  // What a package packs besides its built code, its README, its package.json and both licenses.
  const declarations: Record<string, string[]> = {
    'packages/react': ['subtitle-files.d.ts'],
    'packages/shader': ['wgsl.d.ts'],
  };

  it.each(npmFolders)('packs %s with its built code, README and both licenses, and nothing else', (folder) => {
    const into = mkdtempSync(join(tmpdir(), 'celesta-npm-stage-'));
    scratch.push(into);
    const stage = stagePackage(repository, folder, into, versions);
    const files = packedFiles(stage);
    const own = ['LICENSE-APACHE', 'LICENSE-MIT', 'README.md', 'package.json'];
    expect(files).toEqual(expect.arrayContaining(own));
    expect(files.filter((file) => !own.includes(file) && !/^dist\/.+\.(js|d\.ts)$/.test(file))).toEqual(declarations[folder] ?? []);
    expect(files.some((file) => file.endsWith('.js'))).toBe(true);
    const staged = readFileSync(join(stage, 'package.json'), 'utf8');
    expect(missingEntryPoints(JSON.parse(staged), files)).toEqual([]);
    expect(missingReferences(stage, files)).toEqual([]);
    expect(staged).not.toContain('workspace:');
  }, 60_000);
});
