import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, describe, expect, it } from 'vitest';

import {
  bumpCargoToml,
  bumpPluginJson,
  followerIds,
  FOLLOWS_CELESTA,
  npmPackages,
  workspaceFolders,
  workspaceVersion,
} from '../version.mts';

const repository = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');

const rootToml = `[workspace]
resolver = "3"
members = [
  "crates/foo",
]

[workspace.package]
version = "0.9.0"
edition = "2024"
rust-version = "1.89"

[workspace.dependencies]
foo = { path = "x", version = "=0.9.0" }
baz = { path = "y", version = "=0.9.0" }
serde = { version = "1.0" }
bar = { version = "0.9.0" }
third-party = "=0.9.0"
pinned = { version = "=0.9.0", features = ["x"] }
# keep foo at version = "=0.9.0"

[profile.dev.package.signalsmith-stretch]
opt-level = 3
`;

const codecToml = `[package]
name = "celesta-codec-ffmpeg"
version = "0.9.0"
rust-version = "1.89"

[dependencies]
celesta-composition = { path = "../../crates/composition", version = "=0.9.0" }
ez-ffmpeg = "0.19"

[target.'cfg(not(target_os = "macos"))'.dependencies]
ez-ffmpeg = { version = "0.19", features = ["static"] }

[dev-dependencies]
celesta-exporter = { path = "../../crates/exporter", version = "=0.9.0" }
tempfile = "3.23.0"
`;

describe('workspaceVersion', () => {
  it("reads [workspace.package]'s version", () => {
    expect(workspaceVersion(rootToml)).toBe('0.9.0');
  });

  it('refuses a manifest without [workspace.package]', () => {
    expect(() => workspaceVersion('[package]\nversion = "0.9.0"\n')).toThrow('no [workspace.package] version');
  });
});

describe('bumpCargoToml', () => {
  it("bumps the workspace's version and its crates' pins, not third-party pins or comments", () => {
    expect(bumpCargoToml(rootToml, '0.9.0', '0.10.0', 'Cargo.toml')).toBe(
      rootToml
        .replace('version = "0.9.0"\nedition', 'version = "0.10.0"\nedition')
        .replace('version = "=0.9.0" }\nbaz', 'version = "=0.10.0" }\nbaz')
        .replace('"y", version = "=0.9.0"', '"y", version = "=0.10.0"'),
    );
  });

  it('leaves a commented-out pin on one of its crates', () => {
    const commented = codecToml.replace(
      '[dependencies]\n',
      '[dependencies]\n# foo = { path = "x", version = "=0.9.0" }\n',
    );
    expect(bumpCargoToml(commented, '0.9.0', '0.10.0', 'plugins/ffmpeg/Cargo.toml')).toContain(
      '# foo = { path = "x", version = "=0.9.0" }\n',
    );
  });

  it("bumps a package's version and its pins in [dependencies] and [dev-dependencies]", () => {
    expect(bumpCargoToml(codecToml, '0.9.0', '0.10.0', 'plugins/ffmpeg/Cargo.toml')).toBe(
      codecToml
        .replace('version = "0.9.0"\nrust-version', 'version = "0.10.0"\nrust-version')
        .replace('composition", version = "=0.9.0"', 'composition", version = "=0.10.0"')
        .replace('exporter", version = "=0.9.0"', 'exporter", version = "=0.10.0"'),
    );
  });

  it("refuses a package that does not give Celesta's version", () => {
    const stale = codecToml.replace('version = "0.9.0"', 'version = "0.8.0"');
    expect(() => bumpCargoToml(stale, '0.9.0', '0.10.0', 'plugins/ffmpeg/Cargo.toml')).toThrow(
      "plugins/ffmpeg/Cargo.toml: version 0.8.0 is not Celesta's 0.9.0",
    );
  });

  it('refuses a manifest without a package version', () => {
    expect(() => bumpCargoToml('[dependencies]\nserde = "1.0"\n', '0.9.0', '0.10.0', 'x/Cargo.toml')).toThrow(
      'x/Cargo.toml: no [package] version',
    );
  });

  it('refuses a version it cannot read rather than moving only the pins', () => {
    const singleQuoted = codecToml.replace('version = "0.9.0"', "version = '0.9.0'");
    expect(() => bumpCargoToml(singleQuoted, '0.9.0', '0.10.0', 'plugins/ffmpeg/Cargo.toml')).toThrow(
      'plugins/ffmpeg/Cargo.toml: no [package] version',
    );
    const workspace = rootToml.replace('version = "0.9.0"', "version = '0.9.0'");
    expect(() => bumpCargoToml(workspace, '0.9.0', '0.10.0', 'Cargo.toml')).toThrow(
      'Cargo.toml: no [workspace.package] version',
    );
  });
});

describe('bumpPluginJson', () => {
  const pluginJson = '{\n  "id": "ffmpeg",\n  "version": "0.9.0",\n  "roles": ["codec"]\n}\n';

  it('bumps the version and leaves every other byte', () => {
    expect(bumpPluginJson(pluginJson, '0.9.0', '0.10.0', 'plugins/ffmpeg/plugin.json')).toBe(
      '{\n  "id": "ffmpeg",\n  "version": "0.10.0",\n  "roles": ["codec"]\n}\n',
    );
  });

  it("refuses a plugin that does not give Celesta's version", () => {
    const stale = pluginJson.replace('0.9.0', '0.8.0');
    expect(() => bumpPluginJson(stale, '0.9.0', '0.10.0', 'plugins/ffmpeg/plugin.json')).toThrow(
      "plugins/ffmpeg/plugin.json: version 0.8.0 is not Celesta's 0.9.0",
    );
  });
});

describe('followerIds', () => {
  it("gives the ids in the plugin.json of each plugin that follows Celesta's version", () => {
    const ids = followerIds(repository);
    expect([...ids].sort()).toEqual(
      FOLLOWS_CELESTA.map((folder) => JSON.parse(readFileSync(join(repository, folder, 'plugin.json'), 'utf8')).id).sort(),
    );
    expect(ids.has('code')).toBe(true);
    for (const folder of FOLLOWS_CELESTA) expect(ids.has(basename(folder))).toBe(true);
  });
});

describe('npmPackages', () => {
  const trees: string[] = [];
  afterEach(() => {
    for (const tree of trees.splice(0)) rmSync(tree, { recursive: true, force: true });
  });

  /** A workspace of `packages` (folder to package.json) listed by `workspace` (pnpm-workspace.yaml). */
  function tree(workspace: string, packages: Record<string, object>): string {
    const root = mkdtempSync(join(tmpdir(), 'npm-packages-'));
    trees.push(root);
    writeFileSync(join(root, 'pnpm-workspace.yaml'), workspace);
    for (const [folder, manifest] of Object.entries(packages)) {
      mkdirSync(join(root, folder), { recursive: true });
      writeFileSync(join(root, folder, 'package.json'), JSON.stringify(manifest));
    }
    return root;
  }

  const workspace = 'packages:\n  - "packages/*"\n  - plugins/*/js # modules\n\nallowBuilds:\n  esbuild: false\n';

  it('publishes each package not marked private, after the workspace packages it depends on', () => {
    const root = tree(workspace, {
      'packages/a-layout': { name: '@x/layout', dependencies: { '@x/math': 'workspace:*', fflate: '^0.8.4' } },
      'packages/b-react': { name: '@x/react', dependencies: { '@x/math': 'workspace:*' } },
      'packages/c-shapes': { name: '@x/shapes', peerDependencies: { '@x/react': 'workspace:^' } },
      'packages/z-math': { name: '@x/math' },
      'packages/cli': { name: '@x/cli', private: true, dependencies: { '@x/layout': 'workspace:*' } },
      'plugins/code/js': { name: '@y/code', peerDependencies: { '@x/react': 'workspace:^' } },
      'plugins/code/js/node_modules/dep': { name: 'dep' },
      'externals/lottie/js': { name: '@x/lottie' },
    });
    expect(workspaceFolders(root)).toEqual([
      'packages/a-layout',
      'packages/b-react',
      'packages/c-shapes',
      'packages/cli',
      'packages/z-math',
      'plugins/code/js',
    ]);
    expect(npmPackages(root)).toEqual([
      'packages/z-math',
      'packages/a-layout',
      'packages/b-react',
      'packages/c-shapes',
      'plugins/code/js',
    ]);
  });

  it('refuses packages that depend on one another', () => {
    const root = tree(workspace, {
      'packages/a': { name: '@x/a', dependencies: { '@x/b': 'workspace:*' } },
      'packages/b': { name: '@x/b', peerDependencies: { '@x/a': 'workspace:^' } },
    });
    expect(() => npmPackages(root)).toThrow('workspace packages depend on one another: @x/a -> @x/b -> @x/a');
  });

  it('reads a packages list in the column of its key', () => {
    const root = tree('packages:\n- "packages/*"\n- plugins/*/js # modules\nallowBuilds:\n  esbuild: false\n', {
      'packages/math': { name: '@x/math' },
      'plugins/code/js': { name: '@y/code' },
      'externals/lottie/js': { name: '@x/lottie' },
    });
    expect(workspaceFolders(root)).toEqual(['packages/math', 'plugins/code/js']);
  });

  it('refuses an empty packages list, which would publish nothing', () => {
    expect(() => workspaceFolders(tree('packages:\nallowBuilds:\n  esbuild: false\n', { 'packages/math': { name: '@x/math' } }))).toThrow(
      'the packages list is empty',
    );
  });

  it('refuses a packages list it cannot read', () => {
    expect(() => workspaceFolders(tree('packages:\n  - "!packages/cli"\n', {}))).toThrow('negated pattern !packages/cli');
    expect(() => workspaceFolders(tree('packages: ["packages/*"]\n', {}))).toThrow('no packages list');
    expect(() => workspaceFolders(tree('packages:\n  packages/*\n', {}))).toThrow('cannot read "packages/*"');
  });

  it("publishes the repository's packages each after those it depends on, and none under externals/", () => {
    const folders = npmPackages(repository);
    expect(folders).toContain('packages/react');
    expect(folders.filter((folder) => folder.startsWith('externals/'))).toEqual([]);
    const names = folders.map((folder) => JSON.parse(readFileSync(join(repository, folder, 'package.json'), 'utf8')));
    const workspaceDependencies = names.flatMap((manifest, index) => {
      const before = new Set(names.slice(0, index).map(({ name }) => name));
      return ['dependencies', 'peerDependencies', 'optionalDependencies'].flatMap((field) =>
        Object.entries((manifest[field] ?? {}) as Record<string, string>)
          .filter(([, spec]) => spec.startsWith('workspace:'))
          .map(([name]) => ({ dependent: manifest.name, name, before })));
    });
    for (const { dependent, name, before } of workspaceDependencies) {
      expect(before, `${dependent} needs ${name}`).toContain(name);
    }
  });
});
