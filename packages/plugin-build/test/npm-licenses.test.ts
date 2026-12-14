import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { bundledPackages, npmLicenseFolder, npmLicenseTexts, writeNpmLicenses } from '../src/npm-licenses.ts';

let root: string;

function pkg(directory: string, manifest: Record<string, unknown>, files: Record<string, string> = {}): void {
  mkdirSync(join(root, directory), { recursive: true });
  writeFileSync(join(root, directory, 'package.json'), JSON.stringify(manifest));
  for (const [name, text] of Object.entries(files)) writeFileSync(join(root, directory, name), text);
}

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'celesta-npm-licenses-'));
  pkg('node_modules/.pnpm/undici@8.14.1/node_modules/undici', {
    name: 'undici',
    version: '8.14.1',
    license: 'MIT',
    repository: { type: 'git', url: 'git+https://github.com/nodejs/undici.git' },
  });
  pkg('node_modules/@scope/thing', { name: '@scope/thing', version: '1.0.0', license: 'ISC', repository: 'github:scope/thing' });
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('bundledPackages', () => {
  it('lists each package the bundle took code from once, from the paths esbuild read, sorted by name', () => {
    const packages = bundledPackages(
      [
        'js/index.ts',
        'node_modules/.pnpm/undici@8.14.1/node_modules/undici/index.js',
        'node_modules/.pnpm/undici@8.14.1/node_modules/undici/lib/core/util.js',
        'node_modules/@scope/thing/dist/index.mjs',
      ],
      root,
    );
    expect(packages.map(({ name, version, license, repository }) => ({ name, version, license, repository }))).toEqual([
      { name: '@scope/thing', version: '1.0.0', license: 'ISC', repository: 'github:scope/thing' },
      { name: 'undici', version: '8.14.1', license: 'MIT', repository: 'git+https://github.com/nodejs/undici.git' },
    ]);
    expect(packages[1]!.directory).toBe(join(root, 'node_modules/.pnpm/undici@8.14.1/node_modules/undici'));
  });

  it('lists a version once though two folders hold it, and two versions of a package apart', () => {
    pkg('node_modules/.pnpm/undici@8.14.1_peer@1/node_modules/undici', { name: 'undici', version: '8.14.1' });
    pkg('node_modules/a/node_modules/undici', { name: 'undici', version: '7.0.0' });
    const packages = bundledPackages(
      [
        'node_modules/.pnpm/undici@8.14.1/node_modules/undici/index.js',
        'node_modules/.pnpm/undici@8.14.1_peer@1/node_modules/undici/index.js',
        'node_modules\\a\\node_modules\\undici\\index.js',
      ],
      root,
    );
    expect(packages.map(({ name, version }) => `${name}@${version}`)).toEqual(['undici@7.0.0', 'undici@8.14.1']);
  });

  it("lists nothing for the plugin's own files, workspace links, or another namespace's paths", () => {
    expect(bundledPackages(['js/index.ts', '../packages/kit/src/index.ts', '(disabled):node_modules/undici/index.js', 'my_node_modules/x.js'], root)).toEqual([]);
  });

  it('refuses a name or version that would put its licenses outside licenses/npm/', () => {
    pkg('node_modules/evil', { name: '../../../../outside', version: '1.0.0' });
    expect(() => bundledPackages(['node_modules/evil/index.js'], root)).toThrow('"../../../../outside" is not an npm package name');
    pkg('node_modules/evil', { name: 'evil', version: '1.0.0/../../../outside' });
    expect(() => bundledPackages(['node_modules/evil/index.js'], root)).toThrow('"1.0.0/../../../outside" is not a package version');
    for (const name of ['@scope/../x', '@scope/..', '@scope/.', '.hidden', '_private', '@scope/a/b']) {
      pkg('node_modules/evil', { name, version: '1.0.0' });
      expect(() => bundledPackages(['node_modules/evil/index.js'], root), name).toThrow('is not an npm package name');
    }
  });

  it('takes a scoped name that starts with . or _, as npm does', () => {
    pkg('node_modules/@acme/_shared', { name: '@acme/_shared', version: '1.0.0' });
    pkg('node_modules/@acme/.shared', { name: '@acme/.shared', version: '1.0.0' });
    const packages = bundledPackages(['node_modules/@acme/_shared/index.js', 'node_modules/@acme/.shared/index.js'], root);
    expect(packages.map((each) => npmLicenseFolder(each))).toEqual(['@acme__.shared-1.0.0', '@acme___shared-1.0.0']);
  });

  it('names the package.json it cannot read', () => {
    expect(() => bundledPackages(['node_modules/gone/index.js'], root)).toThrow(join(root, 'node_modules', 'gone', 'package.json'));
  });
});

describe('npmLicenseTexts', () => {
  it("finds a package's license and notice files", () => {
    pkg('node_modules/x', { name: 'x', version: '1.0.0' }, { 'LICENSE': 'mit', 'licence.txt': 'uk', 'NOTICE.md': 'notice', 'README.md': 'readme' });
    expect([...npmLicenseTexts(join(root, 'node_modules/x')).keys()]).toEqual(['LICENSE', 'NOTICE.md', 'licence.txt']);
  });
});

describe('writeNpmLicenses', () => {
  it("copies each package's texts into npm/<name>-<version>/ and lists every package, naming those without texts", () => {
    pkg('node_modules/x', { name: 'x', version: '1.0.0', license: 'MIT' }, { LICENSE: 'x mit' });
    pkg('node_modules/@scope/y', { name: '@scope/y', version: '2.0.0' });
    const licenses = join(root, 'out', 'licenses');
    const packages = bundledPackages(['node_modules/x/index.js', 'node_modules/@scope/y/index.js'], root);
    expect(writeNpmLicenses(packages, licenses)).toEqual(['@scope/y 2.0.0']);
    expect(readdirSync(join(licenses, 'npm'))).toEqual(['x-1.0.0']);
    expect(readFileSync(join(licenses, 'npm', 'x-1.0.0', 'LICENSE'), 'utf8')).toBe('x mit');
    expect(JSON.parse(readFileSync(join(licenses, 'npm-packages.json'), 'utf8'))).toEqual([
      { name: '@scope/y', version: '2.0.0', license: null, repository: null },
      { name: 'x', version: '1.0.0', license: 'MIT', repository: null },
    ]);
  });

  it('writes an empty list when the bundle took code from no package', () => {
    const licenses = join(root, 'licenses');
    expect(writeNpmLicenses([], licenses)).toEqual([]);
    expect(readdirSync(licenses)).toEqual(['npm-packages.json']);
    expect(readFileSync(join(licenses, 'npm-packages.json'), 'utf8')).toBe('[]\n');
  });

  it("puts a scoped package's texts in a folder of one name", () => {
    expect(npmLicenseFolder({ name: '@scope/y', version: '2.0.0' })).toBe('@scope__y-2.0.0');
  });
});
