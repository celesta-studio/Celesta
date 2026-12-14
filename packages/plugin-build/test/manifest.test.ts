import { readFileSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

import {
  buildsOn,
  celestaRange,
  checkDependencies,
  checkLicense,
  checkPluginSource,
  pluginManifest,
  pluginVersion,
  REGISTRY_ID_PATTERN,
} from '../src/manifest.ts';
import type { PluginSource } from '../src/manifest.ts';

const sourcePath = '/repo/plugins/vrm/plugin.json';
const celestaVersion = '0.9.0';
const celesta = '>=0.9.0, <0.10.0';
const component = { name: 'Vrm', label: 'VRM avatar', src: 'model', extensions: ['vrm'], aspect: 1.7777778 };

describe('pluginManifest', () => {
  const media = { decoders: [{ id: 'ffmpeg', name: 'FFmpeg', extensions: ['mp4'] }] };

  it('copies media and speaks protocol 2', () => {
    const manifest = pluginManifest(
      { id: 'ffmpeg', version: '0.9.0', cargoPackage: 'celesta-codec-ffmpeg', roles: ['media'], media },
      { celesta: celestaRange(celestaVersion), cargoVersion: '0.9.0', executable: { 'macos-aarch64': 'bin/macos-aarch64/celesta-codec-ffmpeg' } },
      sourcePath,
    );
    expect(manifest.protocol).toBe(2);
    expect(manifest.media).toEqual(media);
    expect(manifest.roles).toEqual(['media']);
  });

  it('copies the display name', () => {
    const named = pluginManifest(
      { id: 'ffmpeg', name: 'FFmpeg', version: '0.9.0', cargoPackage: 'celesta-codec-ffmpeg', roles: ['media'], media },
      { celesta: celestaRange(celestaVersion), cargoVersion: '0.9.0' },
      sourcePath,
    );
    const unnamed = pluginManifest({ id: 'vrm', version: '0.1.0', module: 'js/index.ts' }, { celesta: celestaRange(celestaVersion) }, sourcePath);
    expect(named.name).toBe('FFmpeg');
    expect(unnamed).not.toHaveProperty('name');
  });

  it('rejects a display name that is not a string with more than blanks in it', () => {
    const source = (name: unknown) => ({ id: 'vrm', name, version: '0.1.0', module: 'js/index.ts' }) as PluginSource;
    for (const name of ['', '   ', 7]) {
      expect(() => checkPluginSource(source(name), sourcePath)).toThrow(
        `${sourcePath}: name must be a string with more than blanks in it`,
      );
    }
  });

  it('keeps protocol 1 for content', () => {
    const content = pluginManifest({ id: 'vrm', version: '0.1.0', roles: ['content'], module: 'js/index.ts' }, { celesta: celestaRange(celestaVersion) }, sourcePath);
    const rolesless = pluginManifest({ id: 'vrm', version: '0.1.0', module: 'js/index.ts' }, { celesta: celestaRange(celestaVersion) }, sourcePath);
    expect(content.protocol).toBe(1);
    expect(rolesless.protocol).toBe(1);
  });

  it('rejects content and media together', () => {
    expect(() =>
      pluginManifest({ id: 'x', version: '0.1.0', module: 'js/index.ts', roles: ['content', 'media'], media }, { celesta: celestaRange(celestaVersion) }, sourcePath),
    ).toThrow(`${sourcePath}: a plugin is either content or media`);
  });

  it('rejects the reserved id builtin', () => {
    expect(() => checkPluginSource({ id: 'builtin', version: '0.1.0', module: 'js/index.ts' }, sourcePath)).toThrow(/reserved/);
  });

  it("writes the version of a plugin with a Cargo package when it is the package's", () => {
    const manifest = pluginManifest(
      {
        id: 'vrm',
        version: '0.1.0',
        cargoPackage: 'celesta-plugin-vrm',
        module: 'js/src/index.ts',
        components: [component],
      },
      { celesta: celestaRange(celestaVersion), cargoVersion: '0.1.0', executable: { 'macos-aarch64': 'bin/macos-aarch64/celesta-plugin-vrm' } },
      sourcePath,
    );
    expect(manifest).toEqual({
      id: 'vrm',
      version: '0.1.0',
      protocol: 1,
      celesta,
      executable: { 'macos-aarch64': 'bin/macos-aarch64/celesta-plugin-vrm' },
      module: 'js/index.js',
      types: 'js/index.d.ts',
      components: [component],
    });
    expect(Object.keys(manifest)).toEqual(['id', 'version', 'protocol', 'celesta', 'executable', 'module', 'types', 'components']);
  });

  it("writes the version of a plugin without a Cargo package, and no executable it doesn't have", () => {
    const manifest = pluginManifest({ id: 'beep-voice', version: '0.1.0', module: 'js/index.ts' }, { celesta: celestaRange(celestaVersion) }, sourcePath);
    expect(manifest).toEqual({
      id: 'beep-voice',
      version: '0.1.0',
      protocol: 1,
      celesta,
      module: 'js/index.js',
      types: 'js/index.d.ts',
    });
    expect(Object.keys(manifest)).toEqual(['id', 'version', 'protocol', 'celesta', 'module', 'types']);
  });

  it('writes hooks and ambientTypes after types', () => {
    const manifest = pluginManifest(
      { id: 'palette', version: '0.1.0', module: 'js/index.ts', hooks: 'js/hooks.ts', ambientTypes: 'types/ambient.d.ts' },
      { celesta: celestaRange(celestaVersion) },
      sourcePath,
    );
    expect(manifest.hooks).toBe('js/hooks.mjs');
    expect(manifest.ambientTypes).toBe('types/ambient.d.ts');
    expect(Object.keys(manifest)).toEqual(['id', 'version', 'protocol', 'celesta', 'module', 'types', 'hooks', 'ambientTypes']);
  });

  it('names the built ambientTypes after the source file', () => {
    const manifest = pluginManifest(
      { id: 'palette', version: '0.1.0', hooks: 'js/hooks.ts', ambientTypes: 'declarations/formats.d.ts' },
      { celesta: celestaRange(celestaVersion) },
      sourcePath,
    );
    expect(manifest.ambientTypes).toBe('types/formats.d.ts');
    expect(Object.keys(manifest)).toEqual(['id', 'version', 'protocol', 'celesta', 'hooks', 'ambientTypes']);
  });

  it("refuses a version in plugin.json that differs from the Cargo package's", () => {
    expect(() =>
      pluginManifest(
        { id: 'vrm', version: '0.1.0', cargoPackage: 'celesta-plugin-vrm', module: 'js/src/index.ts' },
        { celesta: celestaRange(celestaVersion), cargoVersion: '0.2.0' },
        sourcePath,
      ),
    ).toThrow(`${sourcePath}: version 0.1.0 differs from the Cargo package celesta-plugin-vrm's 0.2.0`);
  });

  it("throws when the Cargo package's version is missing", () => {
    expect(() =>
      pluginManifest(
        { id: 'vrm', version: '0.1.0', cargoPackage: 'celesta-plugin-vrm', module: 'js/src/index.ts' },
        { celesta: celestaRange(celestaVersion) },
        sourcePath,
      ),
    ).toThrow(`${sourcePath}: Cargo gave no version for the package celesta-plugin-vrm`);
  });

  it("writes a codec plugin's roles and no module or types", () => {
    const manifest = pluginManifest(
      {
        id: 'ffmpeg',
        version: '0.9.0',
        cargoPackage: 'celesta-codec-ffmpeg',
        roles: ['codec'],
        licenses: ['../../LICENSE-MIT'],
      },
      { celesta: celestaRange(celestaVersion), cargoVersion: '0.9.0', executable: { 'macos-aarch64': 'bin/macos-aarch64/celesta-codec-ffmpeg' } },
      sourcePath,
    );
    expect(manifest).toEqual({
      id: 'ffmpeg',
      version: '0.9.0',
      protocol: 1,
      celesta,
      roles: ['codec'],
      executable: { 'macos-aarch64': 'bin/macos-aarch64/celesta-codec-ffmpeg' },
    });
    expect(Object.keys(manifest)).toEqual(['id', 'version', 'protocol', 'celesta', 'roles', 'executable']);
  });

  it.each([
    ['without', { id: 'beep-voice', module: 'js/index.ts' }, { celesta: celestaRange(celestaVersion) }],
    ['with', { id: 'vrm', cargoPackage: 'celesta-plugin-vrm', module: 'js/src/index.ts' }, { celesta: celestaRange(celestaVersion), cargoVersion: '0.1.0' }],
  ])('throws, naming plugin.json, when a plugin %s a Cargo package has no version', (_, source, built) => {
    expect(() => pluginManifest(source, built, sourcePath)).toThrow(`${sourcePath}: version is required`);
  });
});

describe('checkPluginSource', () => {
  it('os is a list of systems', () => {
    const base = { id: 'a', version: '1.0.0', cargoPackage: 'a' };
    expect(() => checkPluginSource({ ...base, os: ['macos'] }, 'p')).not.toThrow();
    for (const os of ['macos', [], ['']]) {
      expect(() => checkPluginSource({ ...base, os } as unknown as PluginSource, 'p')).toThrow(
        'p: os must be a list of operating systems, such as ["macos"]',
      );
    }
    for (const os of ['macOS', 'darwin', 'no-such-os']) {
      expect(() => checkPluginSource({ ...base, os: ['linux', os] }, 'p')).toThrow(
        `p: os ${JSON.stringify(os)} is not a supported operating system ("macos", "linux", or "windows")`,
      );
    }
    expect(buildsOn({ id: 'a', os: ['macos'] }, 'linux')).toBe(false);
    expect(buildsOn({ id: 'a', os: ['macos'] }, 'macos')).toBe(true);
    expect(buildsOn({ id: 'a' }, 'linux')).toBe(true);
    const manifest = pluginManifest({ ...base, os: ['macos'] }, { celesta: celestaRange('0.9.0'), cargoVersion: '1.0.0' }, 'p');
    expect(manifest).not.toHaveProperty('os');
  });

  it('refuses components without a module', () => {
    expect(() =>
      checkPluginSource({ id: 'x', version: '0.1.0', cargoPackage: 'p', components: [component] }, sourcePath),
    ).toThrow(`${sourcePath}: components need a module to import them from`);
  });

  it('accepts an empty components list without a module, as Celesta does', () => {
    expect(() => checkPluginSource({ id: 'x', version: '0.1.0', cargoPackage: 'p', components: [] }, sourcePath)).not.toThrow();
  });

  it.each([
    ['no id', { version: '0.1.0', module: 'js/index.ts' }],
    ['an empty id', { id: '', version: '0.1.0', module: 'js/index.ts' }],
    ['an id that is not a string', { id: 7, version: '0.1.0', module: 'js/index.ts' }],
  ])('refuses a plugin with %s, naming plugin.json', (_, source) => {
    expect(() => checkPluginSource(source as unknown as PluginSource, sourcePath)).toThrow(
      `${sourcePath}: id must be a non-empty string`,
    );
  });

  it.each(['vrm', 'ffmpeg', 'beep-voice', '7z', 'a.b_c-d'])('accepts the id %s, as Celesta does', (id) => {
    expect(() => checkPluginSource({ id, version: '0.1.0', module: 'js/index.ts' }, sourcePath)).not.toThrow();
  });

  it.each(['..', '.', 'a/b', 'a\\b', 'Upper', '-x', '_x', '.x', 'a b', 'é'])(
    'refuses the id %s, which Celesta refuses, naming plugin.json and the rule',
    (id) => {
      expect(() => checkPluginSource({ id, version: '0.1.0', module: 'js/index.ts' }, sourcePath)).toThrow(
        `${sourcePath}: id ${JSON.stringify(id)} may have only lowercase ASCII letters, digits, -, _, and ., starting with a letter or digit`,
      );
    },
  );

  it.each([
    ['an object', { name: 'Vrm' }],
    ['a string', 'Vrm'],
    ['null', null],
    ['a list holding null', [null]],
    ['a list holding a list', [[component]]],
    ['a list holding a string', ['Vrm']],
  ])('refuses components that are %s, naming plugin.json', (_, components) => {
    const source = { id: 'x', version: '0.1.0', module: 'js/index.ts', components };
    expect(() => checkPluginSource(source as unknown as PluginSource, sourcePath)).toThrow(
      `${sourcePath}: components must be a list of objects`,
    );
  });

  it('refuses a plugin with nothing to build', () => {
    expect(() => checkPluginSource({ id: 'x', version: '0.1.0' }, sourcePath)).toThrow(
      `${sourcePath}: it has neither a module, hooks, nor a cargoPackage to build`,
    );
  });

  it('accepts a plugin with hooks and nothing else', () => {
    expect(() => checkPluginSource({ id: 'x', version: '0.1.0', hooks: 'js/hooks.ts' }, sourcePath)).not.toThrow();
  });

  it("refuses ambientTypes in the plugin's own folder", () => {
    for (const ambientTypes of ['ambient.d.ts', './ambient.d.ts']) {
      expect(() => checkPluginSource({ id: 'x', version: '0.1.0', hooks: 'js/hooks.ts', ambientTypes }, sourcePath)).toThrow(
        `${sourcePath}: ambientTypes must be a .d.ts file in a folder of its own below the plugin's folder, such as types/ambient.d.ts`,
      );
    }
  });

  it('refuses ambientTypes that is not a .d.ts file', () => {
    expect(() =>
      checkPluginSource({ id: 'x', version: '0.1.0', hooks: 'js/hooks.ts', ambientTypes: 'types/ambient.ts' }, sourcePath),
    ).toThrow(`${sourcePath}: ambientTypes must be a .d.ts file in a folder of its own below the plugin's folder, such as types/ambient.d.ts`);
  });

  it('accepts every key plugin.json may have', () => {
    expect(() =>
      checkPluginSource(
        {
          id: 'x',
          name: 'X',
          version: '0.1.0',
          cargoPackage: 'p',
          module: 'js/index.ts',
          roles: ['content'],
          licenses: ['LICENSE'],
          components: [component],
          dependencies: { voicevox: '0.12' },
          hooks: 'js/hooks.ts',
          ambientTypes: 'types/ambient.d.ts',
        },
        sourcePath,
      ),
    ).not.toThrow();
  });

  it('names the field when a typed key has the wrong type', () => {
    expect(() =>
      checkPluginSource({ id: 'x', version: '0.1.0', cargoPackage: 5 } as unknown as PluginSource, sourcePath),
    ).toThrow(`${sourcePath}: cargoPackage:`);
  });

  it('takes cargoBin, the binary of cargoPackage, only with cargoPackage and as a plain name', () => {
    expect(() => checkPluginSource({ id: 'x', version: '0.1.0', cargoPackage: 'p', cargoBin: 'celesta-plugin-p' }, sourcePath)).not.toThrow();
    expect(() => checkPluginSource({ id: 'x', version: '0.1.0', module: 'js/index.ts', cargoBin: 'p' }, sourcePath)).toThrow(
      `${sourcePath}: cargoBin names a binary of cargoPackage, which it has not`,
    );
    for (const cargoBin of ['', '../p', 'bin/p', 'p.exe']) {
      expect(() => checkPluginSource({ id: 'x', version: '0.1.0', cargoPackage: 'p', cargoBin }, sourcePath)).toThrow(
        'cargoBin must be the name of a binary of cargoPackage',
      );
    }
  });

  it('refuses a key plugin.json may not have, listing the keys it may', () => {
    const source = { id: 'x', version: '0.1.0', module: 'js/index.ts', modules: 'js/index.ts', exe: 'x' };
    expect(() => checkPluginSource(source, sourcePath)).toThrow(
      `${sourcePath}: unknown keys modules, exe; plugin.json may have id, name, version, celesta, description, homepage, cargoPackage, cargoBin, module, roles, licenses, skills, license, licenseRefs, components, media`,
    );
  });
});

describe('skills', () => {
  const source = { id: 'x', version: '0.1.0', module: 'js/index.ts' };

  it('lists the built skill folders in the manifest only when there are some', () => {
    const celestaVersion = '0.9.0';
    const declared = pluginManifest({ ...source, skills: ['a/one', 'b/two'] }, { celesta: celestaRange(celestaVersion), skills: ['one', 'two'] }, sourcePath);
    expect(declared.skills).toEqual(['skills/one', 'skills/two']);
    expect(pluginManifest(source, { celesta: celestaRange(celestaVersion), skills: [] }, sourcePath)).not.toHaveProperty('skills');
    expect(pluginManifest(source, { celesta: celestaRange(celestaVersion) }, sourcePath)).not.toHaveProperty('skills');
  });

  it.each([['skills/x'], [[7]], [['']], [{}]])('refuses skills %j that is not a list of paths', (skills) => {
    expect(() => checkPluginSource({ ...source, skills } as unknown as PluginSource, sourcePath)).toThrow(
      `${sourcePath}: skills must be a list of folders`,
    );
  });
});

describe('dependencies', () => {
  const followers: ReadonlySet<string> = new Set(['voicevox', 'sharevox']);
  const source = (dependencies: unknown, id = 'sharevox') =>
    ({ id, version: '0.12.0-alpha.2', module: 'js/index.ts', dependencies }) as PluginSource;

  it('copies them into the manifest', () => {
    const manifest = pluginManifest(source({ voicevox: '0.12', 'publisher.tool': '>=1.2.0, <2' }), { celesta: celestaRange(celestaVersion) }, sourcePath, followers);
    expect(manifest.dependencies).toEqual({ voicevox: '0.12', 'publisher.tool': '>=1.2.0, <2' });
  });

  it('leaves out an empty object, and none', () => {
    expect(pluginManifest(source({}), { celesta: celestaRange(celestaVersion) }, sourcePath, followers)).not.toHaveProperty('dependencies');
    expect(pluginManifest(source(undefined), { celesta: celestaRange(celestaVersion) }, sourcePath, followers)).not.toHaveProperty('dependencies');
  });

  it('writes the celesta range for "workspace" between plugins that follow Celesta\'s version', () => {
    const manifest = pluginManifest(source({ voicevox: 'workspace' }), { celesta: celestaRange('0.12.0-alpha.2') }, sourcePath, followers);
    expect(manifest.dependencies).toEqual({ voicevox: '>=0.12.0-alpha.2, <0.13.0' });
    expect(manifest.dependencies?.voicevox).toBe(manifest.celesta);

    const overridden = pluginManifest(
      source({ voicevox: 'workspace' }),
      { celesta: '>=0.12.0-alpha.2', workspaceRange: celestaRange('0.12.0-alpha.2') },
      sourcePath,
      followers,
    );
    expect(overridden.celesta).toBe('>=0.12.0-alpha.2');
    expect(overridden.dependencies).toEqual({ voicevox: '>=0.12.0-alpha.2, <0.13.0' });
  });

  it.each(['0.2', '^0.2.1', '>=0.2.1, <0.4', '=1.2.3-alpha.1', '~1', '*', '0.2.*'])('accepts the requirement %j', (requirement) => {
    expect(() => checkDependencies(source({ voicevox: requirement }), sourcePath, followers)).not.toThrow();
  });

  it.each<[string, Record<string, unknown>, string]>([
    [
      'a runtime package',
      { '@celesta.studio/react': '0.12' },
      "dependencies has @celesta.studio/react: runtime packages ship with Celesta; the manifest's celesta range covers them",
    ],
    [
      'a key that is not an id',
      { Voicevox: '0.12' },
      'dependencies has "Voicevox", which is not a plugin id: lowercase ASCII letters, digits, -, and _, starting with a letter or digit, in one part or two joined by .',
    ],
    [
      'an id with two dots, which the registry refuses',
      { 'a.b.c': '0.12' },
      'dependencies has "a.b.c", which is not a plugin id: lowercase ASCII letters, digits, -, and _, starting with a letter or digit, in one part or two joined by .',
    ],
    ['builtin', { builtin: '0.12' }, 'dependencies has builtin, the components Celesta has built in, which need no dependency'],
    ['the plugin itself', { sharevox: '0.12' }, 'dependencies has sharevox, the plugin itself'],
    ...['1 || 2', '1.0.0 - 2.0.0', '^1.0.0+build.5', '>=1 <2', 'latest', ''].map((requirement): [string, Record<string, unknown>, string] => [
      `the requirement ${JSON.stringify(requirement)}`,
      { voicevox: requirement },
      `dependencies.voicevox is ${JSON.stringify(requirement)}, which is not a Cargo version requirement such as "0.2" or ">=0.2.1, <0.4" (no ||, hyphen ranges, or build metadata)`,
    ]),
    [
      'a requirement that is not a string',
      { voicevox: 12 },
      'dependencies.voicevox is 12, which is not a Cargo version requirement such as "0.2" or ">=0.2.1, <0.4" (no ||, hyphen ranges, or build metadata)',
    ],
    [
      '"workspace" for a plugin that does not follow Celesta\'s version',
      { 'publisher.tool': 'workspace' },
      'dependencies.publisher.tool is "workspace", which only a plugin that follows Celesta\'s version gives, for another such plugin',
    ],
  ])('refuses %s, naming the key', (_, dependencies, message) => {
    expect(() => checkDependencies(source(dependencies), sourcePath, followers)).toThrow(`${sourcePath}: ${message}`);
    expect(() => pluginManifest(source(dependencies), { celesta: celestaRange(celestaVersion) }, sourcePath, followers)).toThrow(`${sourcePath}: ${message}`);
  });

  it('refuses "workspace" from a plugin that does not follow Celesta\'s version', () => {
    expect(() => checkDependencies(source({ voicevox: 'workspace' }, 'third-party'), sourcePath, followers)).toThrow(
      `${sourcePath}: dependencies.voicevox is "workspace", which only a plugin that follows Celesta's version gives, for another such plugin`,
    );
  });

  it('refuses dependencies in a media plugin, which cannot import a module', () => {
    const media = { ...source({ voicevox: '0.12' }, 'acme.codec'), roles: ['media'] };
    expect(() => checkDependencies(media, sourcePath, followers)).toThrow(
      `${sourcePath}: acme.codec is a media plugin; media plugins cannot have dependencies`,
    );
    expect(() => checkDependencies({ ...media, dependencies: {} }, sourcePath, followers)).not.toThrow();
  });

  it.each([['a list', ['voicevox']], ['a string', 'voicevox'], ['null', null]])('refuses dependencies that are %s', (_, dependencies) => {
    expect(() => checkDependencies(source(dependencies), sourcePath, followers)).toThrow(
      `${sourcePath}: dependencies must be an object of plugin ids to version requirements`,
    );
  });
});

describe('pluginVersion', () => {
  it('checks the version alone, before anything is built', () => {
    expect(pluginVersion({ version: '0.1.0', cargoPackage: 'celesta-plugin-vrm' }, '0.1.0', sourcePath)).toBe('0.1.0');
    expect(() => pluginVersion({ version: '0.1.0', cargoPackage: 'celesta-plugin-vrm' }, '0.1.1', sourcePath)).toThrow(
      /0\.1\.0 differs .* 0\.1\.1/,
    );
  });

  it.each([
    ['a number', 1],
    ['an empty string', ''],
  ])('refuses a version that is %s in a plugin without a Cargo package', (_, version) => {
    expect(() => pluginVersion({ version: version as string }, undefined, sourcePath)).toThrow(
      `${sourcePath}: version must be a non-empty string`,
    );
  });

  it.each(['../evil', '1.0', 'v1.0.0', '1.0.0/x', '1.0.0-01'])('refuses %j, which is not a semver version', (version) => {
    expect(() => pluginVersion({ version }, undefined, sourcePath)).toThrow(
      `${sourcePath}: version ${JSON.stringify(version)} is not a semver version`,
    );
  });
});

describe('celestaRange', () => {
  it.each([
    ['0.9.0', '>=0.9.0, <0.10.0'],
    ['0.9.3', '>=0.9.3, <0.10.0'],
    ['0.10.0-beta.1', '>=0.10.0-beta.1, <0.11.0'],
    ['1.2.3', '>=1.2.3, <2.0.0'],
    ['0.9.0+build.5', '>=0.9.0, <0.10.0'],
    ['0.0.3', '>=0.0.3, <0.0.4'],
    ['0.10.0-rc.0', '>=0.10.0-rc.0, <0.11.0'],
  ])('ranges Celesta %s as Celesta suggests: %s', (version, range) => {
    expect(celestaRange(version)).toBe(range);
  });

  it.each(['0.9', 'v0.9.0', '0.09.0', '', '0.9.0-01', '0.9.0-alpha..1', '0.9.0-', '0.9.0+', '0.9.0+a..b'])('refuses %j, which is not a semver version', (version) => {
    expect(() => celestaRange(version)).toThrow(`Celesta's version ${JSON.stringify(version)} is not a semver version`);
  });
});

describe('license', () => {
  const refs = { 'LicenseRef-Acme-Commercial': { name: 'Acme Commercial License', url: 'https://acme.example/license' } };
  const check = (license: unknown, licenseRefs?: unknown) => () =>
    checkLicense({ license, licenseRefs } as Pick<PluginSource, 'license' | 'licenseRefs'>, sourcePath);

  it('copies the license and what its LicenseRefs name into the manifest', () => {
    const source: PluginSource = { id: 'vrm', version: '0.1.0', module: 'js/index.ts' };
    const license = 'GPL-3.0-only OR LicenseRef-Acme-Commercial';
    const declared = pluginManifest({ ...source, license, licenseRefs: refs }, { celesta: celestaRange(celestaVersion) }, sourcePath);
    expect(declared.license).toBe(license);
    expect(declared.licenseRefs).toEqual(refs);

    const plain = pluginManifest({ ...source, license: 'MIT OR Apache-2.0', licenseRefs: {} }, { celesta: celestaRange(celestaVersion) }, sourcePath);
    expect(plain.license).toBe('MIT OR Apache-2.0');
    expect(plain).not.toHaveProperty('licenseRefs');

    const undeclared = pluginManifest(source, { celesta: celestaRange(celestaVersion) }, sourcePath);
    expect(undeclared).not.toHaveProperty('license');
    expect(undeclared).not.toHaveProperty('licenseRefs');
  });

  it.each(['MIT', 'MIT OR Apache-2.0', '(MIT OR Apache-2.0) AND LGPL-2.1-or-later', 'GPL-2.0-or-later WITH Classpath-exception-2.0'])(
    'accepts %j',
    (license) => {
      expect(check(license)).not.toThrow();
    },
  );

  it.each(['', ' MIT', 'MIT ', 'MIT  OR Apache-2.0', 'MIT/Apache-2.0', 'MIT\nOR ISC', 'MIT OR', '((MIT', 'Not-A-License', 7, null, ['MIT']])(
    'refuses the license %j',
    (license) => {
      expect(check(license)).toThrow(`${sourcePath}: license must be an SPDX license expression`);
    },
  );

  it('reports the SPDX parser reason for syntactically invalid expressions', () => {
    expect(check('MIT OR')).toThrow(`${sourcePath}: license must be an SPDX license expression (unexpected end of expression)`);
    expect(check('Not-A-License')).toThrow(`${sourcePath}: license must be an SPDX license expression (Unexpected`);
  });

  it('wants an entry for each LicenseRef the license names, and no other', () => {
    expect(check('GPL-3.0-only OR LicenseRef-Acme-Commercial', refs)).not.toThrow();
    expect(check('(LicenseRef-Acme-Commercial)', refs)).not.toThrow();
    expect(check('GPL-3.0-only OR LicenseRef-Acme-Commercial')).toThrow(
      `${sourcePath}: licenseRefs has no entry for LicenseRef-Acme-Commercial, which license names`,
    );
    expect(check('MIT', refs)).toThrow(`${sourcePath}: licenseRefs has LicenseRef-Acme-Commercial, which license does not name`);
    expect(check(undefined, refs)).toThrow(`${sourcePath}: licenseRefs needs a license that names them`);
  });

  it('checks each licenseRefs entry', () => {
    const license = 'LicenseRef-A';
    expect(check(license, [])).toThrow(`${sourcePath}: licenseRefs must be an object`);
    expect(check(license, { Acme: { name: 'Acme' }, 'LicenseRef-A': { name: 'A' } })).toThrow(
      `${sourcePath}: licenseRefs key "Acme" is not LicenseRef-`,
    );
    expect(check(license, { 'LicenseRef-A': 'A' })).toThrow(`${sourcePath}: licenseRefs.LicenseRef-A must be an object with a name`);
    expect(check(license, { 'LicenseRef-A': { name: 'A', file: 'LICENSE' } })).toThrow(
      `${sourcePath}: licenseRefs.LicenseRef-A has the unknown key file`,
    );
    for (const name of [undefined, '', '  ', 7]) {
      expect(check(license, { 'LicenseRef-A': { name } })).toThrow(
        `${sourcePath}: licenseRefs.LicenseRef-A.name must be a string with more than blanks in it`,
      );
    }
    for (const url of ['http://acme.example', 'acme.example', 7]) {
      expect(check(license, { 'LicenseRef-A': { name: 'A', url } })).toThrow(
        `${sourcePath}: licenseRefs.LicenseRef-A.url must start with https://`,
      );
    }
  });
});

describe('the keys a plugin built with the npm package gives', () => {
  const source = { id: 'acme.demo', version: '0.2.0', module: 'js/index.ts' };

  it('copies description and homepage into the manifest, last', () => {
    const manifest = pluginManifest(
      { ...source, celesta: '>=0.11.0, <0.12.0', description: 'Draws demos.', homepage: 'https://acme.example/demo' },
      { celesta: '>=0.11.0, <0.12.0' },
      sourcePath,
    );
    expect(Object.keys(manifest)).toEqual(['id', 'version', 'protocol', 'celesta', 'module', 'types', 'description', 'homepage']);
    expect(manifest).toEqual(expect.objectContaining({ description: 'Draws demos.', homepage: 'https://acme.example/demo' }));
  });

  it("writes the range the build gives, not plugin.json's", () => {
    expect(pluginManifest({ ...source, celesta: '0.11' }, { celesta: '>=0.11.0, <0.12.0' }, sourcePath).celesta).toBe('>=0.11.0, <0.12.0');
  });

  it.each([
    [{ celesta: 7 }, 'celesta is 7, which is not a Cargo version requirement'],
    [{ celesta: '>=0.11.0 || <0.13.0' }, 'celesta is ">=0.11.0 || <0.13.0", which is not a Cargo version requirement'],
    [{ celesta: '>=0.11.0+build' }, 'celesta is ">=0.11.0+build", which is not a Cargo version requirement'],
    [{ description: ' ' }, 'description must be a string with more than blanks in it'],
    [{ homepage: 'http://acme.example' }, 'homepage must be a URL that starts with https://'],
    [{ homepage: 'https://' }, 'homepage must be a URL that starts with https://'],
  ])('refuses %j', (fields, error) => {
    expect(() => checkPluginSource({ ...source, ...fields } as unknown as PluginSource, sourcePath)).toThrow(`${sourcePath}: ${error}`);
  });

  it.each(['>=0.11.0, <0.12.0', '0.11', '~0.11.2', '*', '>=0.12.0-alpha.2, <0.13.0'])('takes celesta %j', (celesta) => {
    expect(() => checkPluginSource({ ...source, celesta }, sourcePath)).not.toThrow();
  });
});

describe("the registry's patterns", () => {
  // The package carries no schema file, so it keeps a copy of the two
  // patterns it checks with; this is where the copy is kept equal.
  it('are those of crates/registry-format/schema/v1/index.schema.json', () => {
    const schema = JSON.parse(readFileSync(new URL('../../../crates/registry-format/schema/v1/index.schema.json', import.meta.url), 'utf8'));
    expect(REGISTRY_ID_PATTERN).toBe(schema.$defs.id.pattern);
  });
});
