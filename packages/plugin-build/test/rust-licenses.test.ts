import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { CargoGraph } from '../src/rust-licenses.ts';
import { licenseTexts, shippedPackages, writeRustLicenses } from '../src/rust-licenses.ts';

let folder: string;

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'celesta-rust-licenses-'));
});

afterEach(() => {
  rmSync(folder, { recursive: true, force: true });
});

function crate(name: string, files: Record<string, string>): CargoGraph['packages'][number] {
  const directory = join(folder, name);
  mkdirSync(directory, { recursive: true });
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(join(directory, path, '..'), { recursive: true });
    writeFileSync(join(directory, path), text);
  }
  writeFileSync(join(directory, 'Cargo.toml'), '');
  return { id: `${name} 1.0.0`, name, version: '1.0.0', manifest_path: join(directory, 'Cargo.toml'), license: 'MIT', repository: null };
}

describe('shippedPackages', () => {
  const graph = (packages: string[], deps: Record<string, [string, string | null][]>): CargoGraph => ({
    packages: packages.map((name) => ({ id: `${name} 1.0.0`, name, version: '1.0.0', manifest_path: `/${name}/Cargo.toml` })),
    workspace_members: ['plugin 1.0.0', 'other 1.0.0'],
    resolve: {
      nodes: packages.map((name) => ({
        id: `${name} 1.0.0`,
        deps: (deps[name] ?? []).map(([pkg, kind]) => ({ pkg: `${pkg} 1.0.0`, dep_kinds: [{ kind }] })),
      })),
    },
  });

  it("follows the program's normal and build dependencies, not its test ones, nor the other members'", () => {
    const shipped = shippedPackages(
      graph(['plugin', 'other', 'serde', 'cc', 'tempfile', 'rand', 'only-other'], {
        plugin: [
          ['serde', null],
          ['cc', 'build'],
          ['tempfile', 'dev'],
        ],
        serde: [['rand', null]],
        other: [['only-other', null]],
      }),
      'plugin',
    );
    expect(shipped.map(({ name }) => name)).toEqual(['cc', 'rand', 'serde']);
  });

  it('refuses a package that is no workspace member', () => {
    expect(() => shippedPackages(graph(['plugin', 'serde'], {}), 'serde')).toThrow('cargo metadata has no workspace member serde');
  });
});

describe('licenseTexts', () => {
  it('finds license and notice files, the license_file, and vendored ones one folder down', () => {
    const { manifest_path } = crate('demo', {
      'LICENSE-MIT': 'mit',
      'COPYING': 'copying',
      'docs/TERMS.txt': 'terms',
      'vendor/NOTICE': 'notice',
      'src/license.rs': 'code',
      'README.md': 'readme',
    });
    const texts = licenseTexts(join(manifest_path, '..'), 'docs/TERMS.txt');
    expect([...texts.keys()].sort()).toEqual(['COPYING', 'LICENSE-MIT', 'TERMS.txt', 'vendor-NOTICE']);
  });
});

describe('writeRustLicenses', () => {
  it('copies each crate\'s texts and lists every crate, those without texts too', () => {
    const packages = [crate('alpha', { LICENSE: 'alpha license' }), crate('beta', {})];
    const licenses = join(folder, 'out', 'licenses');
    expect(writeRustLicenses(packages, licenses)).toEqual(['beta 1.0.0']);
    expect(readdirSync(join(licenses, 'rust'))).toEqual(['alpha-1.0.0']);
    expect(readFileSync(join(licenses, 'rust', 'alpha-1.0.0', 'LICENSE'), 'utf8')).toBe('alpha license');
    expect(JSON.parse(readFileSync(join(licenses, 'rust-packages.json'), 'utf8'))).toEqual([
      { name: 'alpha', version: '1.0.0', license: 'MIT', repository: null },
      { name: 'beta', version: '1.0.0', license: 'MIT', repository: null },
    ]);
  });
});
