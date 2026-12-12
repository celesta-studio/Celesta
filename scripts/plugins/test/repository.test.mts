import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import { cargoMetadata } from '../../../packages/plugin-build/src/cargo.ts';
import { checkLicense, checkPluginSource, type PluginSource } from '../../../packages/plugin-build/src/manifest.ts';
import { skillFolders } from '../../../packages/plugin-build/src/skills.ts';
import { FOLLOWS_CELESTA, workspaceVersion } from '../version.mts';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');

// Every repository plugin.json, as [plugin folder, plugin.json].
const sources = ['plugins', join('examples', 'plugins')].flatMap((folder) =>
  readdirSync(join(root, folder))
    .map((name) => join(root, folder, name))
    .filter((source) => existsSync(join(source, 'plugin.json')))
    .map((source): [string, PluginSource] => [source, JSON.parse(readFileSync(join(source, 'plugin.json'), 'utf8'))]),
);
const withCargoPackage = sources.filter(([, plugin]) => plugin.cargoPackage !== undefined);

/**
 * The string values of `table` in `cargoToml`, by key: `key = "value"` lines
 * only, which is how the package tables give edition, rust-version and license.
 */
function tableStrings(cargoToml: string, table: string): Map<string, string> {
  const values = new Map<string, string>();
  let current = '';
  for (const line of cargoToml.split(/\r?\n/)) {
    const header = /^\s*\[\[?\s*([^\]]*?)\s*\]\]?\s*(?:#.*)?$/.exec(line);
    if (header) {
      current = header[1];
      continue;
    }
    const value = /^\s*([A-Za-z0-9_-]+)\s*=\s*"([^"]*)"/.exec(line);
    if (current === table && value) values.set(value[1], value[2]);
  }
  return values;
}

describe("the repository's plugins", () => {
  it('include plugins with a Cargo package', () => {
    expect(withCargoPackage.map(([source]) => source)).toContain(join(root, 'plugins', 'vrm'));
  });

  it.each(sources.map(([source, plugin]) => [source.slice(root.length + 1), plugin] as const))(
    '%s has only the keys plugin.json may have',
    (source, plugin) => {
      expect(() => checkPluginSource(plugin, join(source, 'plugin.json'))).not.toThrow();
    },
  );

  // The codec is no member of the root workspace, so it cannot inherit these
  // with `workspace = true`; they are written out and must not drift.
  it.each(['edition', 'rust-version', 'license'])(
    "plugins/ffmpeg/Cargo.toml gives the root [workspace.package]'s %s",
    (key) => {
      const workspace = tableStrings(readFileSync(join(root, 'Cargo.toml'), 'utf8'), 'workspace.package');
      const codec = tableStrings(readFileSync(join(root, 'plugins', 'ffmpeg', 'Cargo.toml'), 'utf8'), 'package');
      expect(workspace.get(key), `the root Cargo.toml has no [workspace.package] ${key}`).toBeDefined();
      expect(codec.get(key)).toBe(workspace.get(key));
    },
  );

  // Each `cargo metadata` call resolves a whole workspace.
  it.each(withCargoPackage.map(([source, plugin]) => [source.slice(root.length + 1), plugin] as const))(
    "%s gives its Cargo package's version",
    (source, plugin) => {
      const cargoToml = join(root, source, 'Cargo.toml');
      const { versions } = cargoMetadata(cargoToml, { cwd: join(root, source) });
      expect(versions.has(plugin.cargoPackage!), `${cargoToml} has no package named ${plugin.cargoPackage}`).toBe(
        true,
      );
      expect(plugin.version).toBe(versions.get(plugin.cargoPackage!));
    },
    60_000,
  );

  it.each(FOLLOWS_CELESTA)("%s gives Celesta's version", (folder) => {
    const plugin: PluginSource = JSON.parse(readFileSync(join(root, folder, 'plugin.json'), 'utf8'));
    expect(plugin.version).toBe(workspaceVersion(readFileSync(join(root, 'Cargo.toml'), 'utf8')));
  });
});

// The first-party plugins that document a content API for agents; the media
// plugins (ffmpeg, avfoundation, mediafoundation) have nothing to document.
const CONTENT_PLUGINS = ['voicevox', 'aivis-speech', 'sharevox', 'coeiroink', 'code', 'score', 'lottie', 'vrm'];

describe('the first-party content plugins', () => {
  it.each(CONTENT_PLUGINS)('%s ships a skill', (id) => {
    const source = join(root, 'plugins', id);
    const plugin: PluginSource = JSON.parse(readFileSync(join(source, 'plugin.json'), 'utf8'));
    expect(plugin.skills).toEqual([`skills/celesta-${id}`]);
    expect(skillFolders(source, plugin, join(source, 'plugin.json'))).toEqual([
      { from: join(source, 'skills', `celesta-${id}`), name: `celesta-${id}` },
    ]);
  });
});

describe("the repository's plugins' licenses", () => {
  // The build does not parse expressions (it runs without installed
  // packages), so this is where this repository's own are parsed: the
  // registry would refuse an invalid one only when the plugin is published.
  it("parses every plugin's license as an SPDX license expression", () => {
    const require = createRequire(import.meta.url);
    type Node = { license: string; exception?: string } | { left: Node; right: Node };
    const parse = require('spdx-expression-parse') as (expression: string) => Node;
    const identifiers = (node: Node): string[] =>
      'license' in node ? [node.license, ...(node.exception === undefined ? [] : [node.exception])] : [...identifiers(node.left), ...identifiers(node.right)];
    // The parser takes deprecated identifiers (GPL-2.0), which the registry refuses.
    const deprecated = require('spdx-license-ids/deprecated.json') as string[];
    const plugins = join(root, 'plugins');
    const sources = readdirSync(plugins, { withFileTypes: true })
      .filter((entry) => entry.isDirectory())
      .map((entry) => join(plugins, entry.name, 'plugin.json'))
      .flatMap((path) => {
        try {
          return [{ path, source: JSON.parse(readFileSync(path, 'utf8')) as PluginSource }];
        } catch {
          return []; // target/ and other folders that are not plugins
        }
      });
    expect(sources.length).toBeGreaterThanOrEqual(5);
    for (const { path, source } of sources) {
      expect(source.license, `${path} declares no license`).toBeTypeOf('string');
      expect(() => checkLicense(source, path)).not.toThrow();
      expect(() => parse(source.license!), `${path}: ${source.license}`).not.toThrow();
      // The registry wants upper-case operators, which the parser does not check.
      // The registry's form: each part between spaces, without its parentheses, is
      // AND, OR, or WITH, or an identifier the parser read (it reads an operator
      // in any case, with or without a space after it), and none is deprecated.
      const read = identifiers(parse(source.license!));
      for (const part of source.license!.split(' ')) {
        const bare = part.replace(/^\(+/, '').replace(/\)+$/, '').replace(/\+$/, '');
        if (!['AND', 'OR', 'WITH'].includes(bare)) expect(read, `${path}: ${part}`).toContain(bare);
        expect(deprecated, `${path}: ${part} is deprecated`).not.toContain(bare);
      }
    }
  });
});
