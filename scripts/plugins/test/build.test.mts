import { spawnSync } from 'node:child_process';
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { celestaRange } from '../../../packages/plugin-build/src/manifest.ts';
import { workspaceVersion } from '../version.mts';

const script = resolve(dirname(fileURLToPath(import.meta.url)), '..', 'build.mts');
// The Celesta the script belongs to, whose version the manifests' ranges follow.
const repository = resolve(dirname(script), '..', '..');
const version = workspaceVersion(readFileSync(join(repository, 'Cargo.toml'), 'utf8'));
const range = celestaRange(version);

// A plugin with a process, a module and a license file, in a temporary
// folder. `CARGO` is Node, run in the plugin's folder, so `cargo metadata ...`
// and `cargo build ...` run the `metadata` and `build` files there: the first
// prints what Cargo would, the second writes the binary where Cargo would
// and leaves a mark that it ran. rustc is the real one, always given a
// --target, so the platform is the same on every host.
let tree: string;
let plugin: string;
let out: string;

const LINUX = 'x86_64-unknown-linux-gnu';
const MACOS = 'aarch64-apple-darwin';

function metadata(version: string, name = 'demo-plugin') {
  writeFileSync(
    join(plugin, 'metadata'),
    `console.log(JSON.stringify(${JSON.stringify({
      workspace_root: tree,
      target_directory: join(tree, 'target'),
      packages: [{ name, version, manifest_path: join(plugin, 'Cargo.toml'), dependencies: [] }],
    })}));\n`,
  );
}

function cargoBuild(body: string) {
  const mark = `require('node:fs').writeFileSync(${JSON.stringify(join(tree, 'ran-build'))}, '');\n`;
  writeFileSync(join(plugin, 'build'), `${mark}${body}`);
}

beforeEach(() => {
  tree = realpathSync(mkdtempSync(join(tmpdir(), 'celesta-build-')));
  plugin = join(tree, 'demo');
  out = join(tree, 'dist', 'demo');
  mkdirSync(plugin);
  writeFileSync(join(tree, 'package.json'), '{ "type": "commonjs" }\n');
  writeFileSync(
    join(plugin, 'plugin.json'),
    JSON.stringify({
      id: 'demo',
      version: '0.1.0',
      cargoPackage: 'demo-plugin',
      module: 'js/index.ts',
      licenses: ['LICENSE-A'],
    }),
  );
  writeFileSync(join(plugin, 'Cargo.toml'), '[package]\nname = "demo-plugin"\nversion = "0.1.0"\n');
  writeFileSync(join(plugin, 'LICENSE-A'), 'license A\n');
  metadata('0.1.0');
  cargoBuild(
    "const { mkdirSync, writeFileSync } = require('node:fs');\n" +
      "const { join } = require('node:path');\n" +
      'const at = (flag) => process.argv[process.argv.indexOf(flag) + 1];\n' +
      `const folder = join(${JSON.stringify(join(tree, 'target'))}, at('--target'), 'release');\n` +
      'mkdirSync(folder, { recursive: true });\n' +
      "writeFileSync(join(folder, at('--bin')), at('--target'));\n",
  );
  // --skip-js keeps the module an earlier run built for this range.
  mkdirSync(join(out, 'js'), { recursive: true });
  writeFileSync(join(out, 'js', 'index.js'), 'export {};\n');
  writeFileSync(join(out, 'js', 'index.d.ts'), 'export {};\n');
  writeFileSync(join(out, 'celesta-plugin.json'), JSON.stringify({ celesta: range }));
});

afterEach(() => {
  rmSync(tree, { recursive: true, force: true });
});

function build(target: string, extra: string[] = []) {
  return spawnSync(process.execPath, [script, 'demo', '--out', 'dist', '--skip-js', '--target', target, ...extra], {
    cwd: tree,
    encoding: 'utf8',
    env: { ...process.env, CARGO: process.execPath },
  });
}

const manifest = () => JSON.parse(readFileSync(join(out, 'celesta-plugin.json'), 'utf8'));

describe('build.mts', () => {
  it.each(['--help', '-h'])('prints usage without building for %s', (flag) => {
    const { status, stdout, stderr } = spawnSync(process.execPath, [script, flag], { cwd: tree, encoding: 'utf8' });
    expect(status, stderr).toBe(0);
    expect(stderr).toBe('');
    expect(stdout).toContain('Usage: node scripts/plugins/build.mts');
    for (const option of ['--out', '--target', '--skip-js', '--distribution']) expect(stdout).toContain(option);
    for (const key of ['PKG_CONFIG_PATH', 'VCPKG_ROOT', 'VCPKGRS_TRIPLET']) {
      expect(stdout).toMatch(new RegExp(`\\b${key}\\b`));
      expect(stdout).toContain(`FFMPEG_X264_${key}`);
    }
    expect(stdout).toContain('node scripts/plugins/build.mts plugins/ffmpeg\n');
    expect(stdout).toContain('node scripts/plugins/build.mts plugins/ffmpeg-x264');
    expect(existsSync(join(tree, 'ran-build'))).toBe(false);
  });

  it.each([
    { args: ['--bogus'], error: "Unknown option '--bogus'" },
    { args: ['demo', '--out'], error: '--out' },
    { args: [], error: 'expected at least one plugin directory' },
  ])('reports malformed arguments without a stack trace: $args', ({ args, error }) => {
    const { status, stdout, stderr } = spawnSync(process.execPath, [script, ...args], { cwd: tree, encoding: 'utf8' });
    expect(status).toBe(2);
    expect(stdout).toBe('');
    const [diagnostic, hint, ...rest] = stderr.trim().split(/\r?\n/);
    expect(diagnostic).toContain(error);
    expect(hint).toBe('Run node scripts/plugins/build.mts --help for usage.');
    expect(rest).toEqual([]);
    expect(existsSync(join(tree, 'ran-build'))).toBe(false);
  });

  it.each([false, true])('refuses cross-compiled distributions before building (target from environment: %s)', (fromEnvironment) => {
    const source = JSON.parse(readFileSync(join(plugin, 'plugin.json'), 'utf8'));
    source.cargoPackage = 'celesta-codec-ffmpeg';
    delete source.module;
    writeFileSync(join(plugin, 'plugin.json'), JSON.stringify(source));
    metadata('0.1.0', 'celesta-codec-ffmpeg');
    const target = process.platform === 'darwin' ? LINUX : MACOS;
    const result = fromEnvironment
      ? spawnSync(process.execPath, [script, 'demo', '--out', 'dist', '--distribution'], {
          cwd: tree, encoding: 'utf8',
          env: { ...process.env, CARGO: process.execPath, CARGO_BUILD_TARGET: target },
        })
      : build(target, ['--distribution']);
    expect(result.status, result.stderr).toBe(1);
    expect(result.stderr).toContain('distribution validation must run on the target OS and architecture');
    expect(existsSync(join(tree, 'ran-build'))).toBe(false);
  });

  it('writes the manifest, the executable and the license files', () => {
    const result = build(LINUX);
    expect(result.status, result.stderr).toBe(0);
    const expected = {
      id: 'demo',
      version: '0.1.0',
      protocol: 1,
      celesta: range,
      executable: { 'linux-x86_64': 'bin/linux-x86_64/demo-plugin' },
      module: 'js/index.js',
      types: 'js/index.d.ts',
    };
    expect(readFileSync(join(out, 'celesta-plugin.json'), 'utf8')).toBe(`${JSON.stringify(expected, null, 2)}\n`);
    expect(readFileSync(join(out, 'bin', 'linux-x86_64', 'demo-plugin'), 'utf8')).toBe(LINUX);
    expect(readdirSync(join(out, 'licenses'))).toEqual(['LICENSE-A']);
  });

  it('respects an explicit celesta range in plugin.json and --celesta override', () => {
    const source = JSON.parse(readFileSync(join(plugin, 'plugin.json'), 'utf8'));
    delete source.module;
    // Both ranges hold this Celesta, a pre-release too, and differ from `range`.
    writeFileSync(join(plugin, 'plugin.json'), JSON.stringify({ ...source, celesta: `>=${version}` }));
    const fromSource = build(LINUX);
    expect(fromSource.status, fromSource.stderr).toBe(0);
    expect(manifest().celesta).toBe(`>=${version}`);

    const overridden = build(LINUX, ['--celesta', `=${version}`]);
    expect(overridden.status, overridden.stderr).toBe(0);
    expect(manifest().celesta).toBe(`=${version}`);
  });

  it('copies_skills_into_the_plugin_folder', () => {
    const writeSkill = (folder: string) => {
      mkdirSync(join(plugin, folder, 'references'), { recursive: true });
      writeFileSync(join(plugin, folder, 'SKILL.md'), '---\nname: demo-skill\ndescription: Does demo things.\n---\nBody\n');
      writeFileSync(join(plugin, folder, 'references', 'notes.md'), 'notes\n');
      writeFileSync(join(plugin, folder, '.DS_Store'), 'junk');
      writeFileSync(join(plugin, folder, 'references', 'Thumbs.db'), 'junk');
    };
    writeSkill('agent/demo-skill');
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', cargoPackage: 'demo-plugin', skills: ['agent/demo-skill'] }),
    );
    const result = build(LINUX);
    expect(result.status, result.stderr).toBe(0);
    const copied = join(out, 'skills', 'demo-skill');
    expect(readdirSync(copied).sort()).toEqual(['SKILL.md', 'references']);
    expect(readdirSync(join(copied, 'references'))).toEqual(['notes.md']);
    expect(readFileSync(join(copied, 'references', 'notes.md'), 'utf8')).toBe('notes\n');
    expect(manifest().skills).toEqual(['skills/demo-skill']);

    // A skill dropped from plugin.json does not linger, nor does a manifest entry.
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', cargoPackage: 'demo-plugin' }),
    );
    expect(build(LINUX).status).toBe(0);
    expect(existsSync(join(out, 'skills'))).toBe(false);
    expect(manifest()).not.toHaveProperty('skills');
  });

  it("refuses an output folder that is the plugin's own folder", () => {
    // --out . puts the plugin directory at ./demo, the plugin's own folder.
    const result = spawnSync(process.execPath, [script, 'demo', '--out', '.', '--skip-js', '--target', LINUX], {
      cwd: tree,
      encoding: 'utf8',
      env: { ...process.env, CARGO: process.execPath },
    });
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`the output ${plugin} is, or holds, the plugin's folder`);
    expect(existsSync(join(tree, 'ran-build'))).toBe(false);
  });

  it('refuses an output folder that overlaps a skill folder, and leaves the skill there', () => {
    // --out demo/out puts the plugin directory at demo/out/demo, whose skills/ holds the skill.
    const skill = join(plugin, 'out', 'demo', 'skills', 'demo-skill');
    mkdirSync(skill, { recursive: true });
    writeFileSync(join(skill, 'SKILL.md'), '---\nname: demo-skill\ndescription: Does demo things.\n---\nBody\n');
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', cargoPackage: 'demo-plugin', skills: ['out/demo/skills/demo-skill'] }),
    );
    const result = spawnSync(process.execPath, [script, 'demo', '--out', join('demo', 'out'), '--skip-js', '--target', LINUX], {
      cwd: tree,
      encoding: 'utf8',
      env: { ...process.env, CARGO: process.execPath },
    });
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`the output ${join(plugin, 'out', 'demo', 'skills')} overlaps the skill ${skill}`);
    expect(readFileSync(join(skill, 'SKILL.md'), 'utf8')).toContain('name: demo-skill');
    expect(existsSync(join(tree, 'ran-build'))).toBe(false);
  });

  it('refuses a skill that is no good before Cargo builds', () => {
    mkdirSync(join(plugin, 'agent', 'bad'), { recursive: true });
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', cargoPackage: 'demo-plugin', skills: ['agent/bad'] }),
    );
    const result = build(LINUX);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('has no SKILL.md');
    expect(existsSync(join(tree, 'ran-build'))).toBe(false);
  });

  it('skips a plugin built for another system', () => {
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', cargoPackage: 'no-such-package', os: ['macos'] }),
    );
    rmSync(out, { recursive: true, force: true });
    const result = build(LINUX);
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain('skipped, it is built for macos only');
    expect(existsSync(join(tree, 'ran-build'))).toBe(false);
    expect(existsSync(out)).toBe(false);
  });

  it('builds a plugin for a system it lists', () => {
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', cargoPackage: 'demo-plugin', os: ['macos', 'linux'] }),
    );
    const result = build(LINUX);
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).not.toContain('skipped');
    expect(readFileSync(join(out, 'bin', 'linux-x86_64', 'demo-plugin'), 'utf8')).toBe(LINUX);
  });

  it("keeps the first platform's executable on a run for another target", () => {
    expect(build(LINUX).status).toBe(0);
    const result = build(MACOS);
    expect(result.status, result.stderr).toBe(0);
    expect(manifest().executable).toEqual({
      'linux-x86_64': 'bin/linux-x86_64/demo-plugin',
      'macos-aarch64': 'bin/macos-aarch64/demo-plugin',
    });
  });

  it('drops an earlier executable whose file is gone', () => {
    mkdirSync(join(out, 'bin', 'macos-aarch64'), { recursive: true });
    writeFileSync(join(out, 'bin', 'macos-aarch64', 'demo-plugin'), '');
    writeFileSync(
      join(out, 'celesta-plugin.json'),
      JSON.stringify({
        celesta: range,
        executable: {
          'macos-aarch64': 'bin/macos-aarch64/demo-plugin',
          'windows-x86_64': 'bin/windows-x86_64/demo-plugin.exe',
        },
      }),
    );
    const result = build(LINUX);
    expect(result.status, result.stderr).toBe(0);
    expect(manifest().executable).toEqual({
      'macos-aarch64': 'bin/macos-aarch64/demo-plugin',
      'linux-x86_64': 'bin/linux-x86_64/demo-plugin',
    });
  });

  it('drops the executables an earlier run built for another Celesta range', () => {
    // A plugin with a process alone, so the run needs no module.
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', cargoPackage: 'demo-plugin', licenses: ['LICENSE-A'] }),
    );
    mkdirSync(join(out, 'bin', 'macos-aarch64'), { recursive: true });
    writeFileSync(join(out, 'bin', 'macos-aarch64', 'demo-plugin'), '');
    writeFileSync(
      join(out, 'celesta-plugin.json'),
      JSON.stringify({ celesta: '>=0.1.0, <0.2.0', executable: { 'macos-aarch64': 'bin/macos-aarch64/demo-plugin' } }),
    );
    const result = build(LINUX);
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain('dropping the executables built for Celesta >=0.1.0, <0.2.0');
    expect(manifest().celesta).toBe(range);
    expect(manifest().executable).toEqual({ 'linux-x86_64': 'bin/linux-x86_64/demo-plugin' });
  });

  it.each([
    ['another range', { celesta: '>=0.1.0, <0.2.0' }, '>=0.1.0, <0.2.0'],
    ['no range', {}, '(no range)'],
  ])('with --skip-js, refuses a module an earlier run built for %s, before Cargo builds', (_, previous, named) => {
    writeFileSync(join(out, 'celesta-plugin.json'), JSON.stringify(previous));
    const result = build(LINUX);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`${join(out, 'js')} was built for Celesta ${named}, not ${range}`);
    expect(existsSync(join(tree, 'ran-build'))).toBe(false);
  });

  it('replaces licenses/ with the files plugin.json lists', () => {
    mkdirSync(join(out, 'licenses'), { recursive: true });
    writeFileSync(join(out, 'licenses', 'STALE'), '');
    expect(build(LINUX).status).toBe(0);
    expect(readdirSync(join(out, 'licenses'))).toEqual(['LICENSE-A']);
  });

  it("refuses a version that differs from the Cargo package's before Cargo builds", () => {
    metadata('0.2.0');
    const result = build(LINUX);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("version 0.1.0 differs from the Cargo package demo-plugin's 0.2.0");
    expect(existsSync(join(tree, 'ran-build'))).toBe(false);
  });

  it.each(['index.js', 'index.d.ts'])(
    'with --skip-js, refuses a module whose %s was not built, before Cargo builds',
    (file) => {
      rmSync(join(out, 'js', file));
      const result = build(LINUX);
      expect(result.status).toBe(1);
      expect(result.stderr).toContain(`${join(out, 'js', file)} is missing`);
      expect(existsSync(join(tree, 'ran-build'))).toBe(false);
    },
  );

  it('names the plugin.json it cannot parse', () => {
    writeFileSync(join(plugin, 'plugin.json'), '{ "id": ');
    const result = build(LINUX);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(join(plugin, 'plugin.json'));
  });

  it('names the exit code Cargo failed with', () => {
    cargoBuild('process.exit(3);\n');
    const result = build(LINUX);
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/build\.mts: .* build --release .* failed \(exit code 3\)/);
  });

  it.skipIf(process.platform === 'win32')('names the signal Cargo died by', () => {
    cargoBuild("process.kill(process.pid, 'SIGKILL');\n");
    const result = build(LINUX);
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/build\.mts: .* build --release .* failed \(signal SIGKILL\)/);
  });
});

// Real builds of modules, which need the runtime built first (pnpm install &&
// pnpm run build:runtime at the repository root): `tsc` and `esbuild` come
// from it, and the declarations are checked against its project types.
describe('build.mts with a module that depends on another plugin', () => {
  const ENTRY = "import { greeting } from '@celesta-plugin/dep';\nexport const loud: string = greeting.toUpperCase();\n";

  // demo imports dep's module; the run builds demo alone.
  beforeEach(() => {
    rmSync(join(tree, 'dist'), { recursive: true, force: true });
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', module: 'index.ts', dependencies: { dep: '0.1' } }),
    );
    writeFileSync(join(plugin, 'index.ts'), ENTRY);
  });

  function sibling(module = "export const greeting: string = 'hello';\n") {
    mkdirSync(join(tree, 'dep'), { recursive: true });
    writeFileSync(join(tree, 'dep', 'plugin.json'), JSON.stringify({ id: 'dep', version: '0.1.0', module: 'index.ts' }));
    writeFileSync(join(tree, 'dep', 'index.ts'), module);
  }

  function buildModule(pluginPath = '') {
    return spawnSync(process.execPath, [script, 'demo', '--out', 'dist'], {
      cwd: tree,
      encoding: 'utf8',
      env: { ...process.env, CELESTA_PLUGIN_PATH: pluginPath },
    });
  }

  it("leaves the dependency's module out of the bundle, and writes the dependency", () => {
    sibling();
    const result = buildModule();
    expect(result.status, result.stderr).toBe(0);
    const bundle = readFileSync(join(out, 'js', 'index.js'), 'utf8');
    expect(bundle).toMatch(/from ["']@celesta-plugin\/dep["']/);
    expect(bundle).not.toContain('hello');
    expect(readFileSync(join(out, 'js', 'index.d.ts'), 'utf8')).toContain('export declare const loud: string;');
    expect(manifest().dependencies).toEqual({ dep: '0.1' });
    expect(existsSync(join(out, '.dependencies'))).toBe(false);
  }, 60_000);

  it("leaves out the module of a repository plugin whose package is named after it", () => {
    // `@celesta-plugin/code` is plugins/code/js's package name, so it is among
    // the repository's plugin module packages; it still stays an import.
    mkdirSync(join(tree, 'code'), { recursive: true });
    writeFileSync(join(tree, 'code', 'plugin.json'), JSON.stringify({ id: 'code', version: '0.1.0', module: 'index.ts' }));
    writeFileSync(join(tree, 'code', 'index.ts'), "export const greeting: string = 'hello';\n");
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', module: 'index.ts', dependencies: { code: '0.1' } }),
    );
    writeFileSync(join(plugin, 'index.ts'), ENTRY.replace('@celesta-plugin/dep', '@celesta-plugin/code'));
    try {
      const result = buildModule();
      expect(result.status, result.stderr).toBe(0);
      const bundle = readFileSync(join(out, 'js', 'index.js'), 'utf8');
      expect(bundle).toMatch(/from ["']@celesta-plugin\/code["']/);
      expect(bundle).not.toContain('hello');
    } finally {
      rmSync(join(tree, 'code'), { recursive: true, force: true });
    }
  }, 60_000);

  it("type-checks against a sibling plugin folder's declarations", () => {
    sibling('export const greeting: number = 7;\n');
    const result = buildModule();
    expect(result.status).toBe(1);
    expect(result.stdout).toMatch(/index\.ts.*Property 'toUpperCase' does not exist on type 'number'/);
  }, 60_000);

  it("type-checks against the declarations of a plugin directory on CELESTA_PLUGIN_PATH", () => {
    const installed = join(tree, 'installed');
    mkdirSync(join(installed, 'dep', 'js'), { recursive: true });
    writeFileSync(
      join(installed, 'dep', 'celesta-plugin.json'),
      JSON.stringify({ id: 'dep', version: '0.1.0', protocol: 1, celesta: range, module: 'js/index.js', types: 'js/index.d.ts' }),
    );
    writeFileSync(join(installed, 'dep', 'js', 'index.d.ts'), 'export declare const greeting: string;\n');
    const result = buildModule(installed);
    expect(result.status, result.stderr).toBe(0);
    expect(manifest().dependencies).toEqual({ dep: '0.1' });

    writeFileSync(join(installed, 'dep', 'js', 'index.d.ts'), 'export declare const greeting: number;\n');
    const mismatched = buildModule(installed);
    expect(mismatched.status).toBe(1);
    expect(mismatched.stdout).toMatch(/Property 'toUpperCase' does not exist on type 'number'/);
  }, 60_000);

  it("emits a sibling dependency's own dependencies first", () => {
    sibling("import { name } from '@celesta-plugin/base';\nexport const greeting: string = `hello ${name}`;\n");
    writeFileSync(
      join(tree, 'dep', 'plugin.json'),
      JSON.stringify({ id: 'dep', version: '0.1.0', module: 'index.ts', dependencies: { base: '1' } }),
    );
    mkdirSync(join(tree, 'base'));
    writeFileSync(join(tree, 'base', 'plugin.json'), JSON.stringify({ id: 'base', version: '1.0.0', module: 'index.ts' }));
    writeFileSync(join(tree, 'base', 'index.ts'), "export const name: string = 'base';\n");
    const result = buildModule();
    expect(result.status, result.stderr).toBe(0);
  }, 60_000);

  it('refuses a dependency it finds in neither place, naming both, before building', () => {
    const installed = join(tree, 'installed');
    mkdirSync(installed);
    const result = buildModule(installed);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(
      `${join(plugin, 'plugin.json')}: the dependency dep is neither a plugin folder at ${join(tree, 'dep')} ` +
        `nor a plugin directory in a folder on CELESTA_PLUGIN_PATH (${installed})`,
    );
    expect(existsSync(join(out, 'js'))).toBe(false);
  });

  it('refuses a media plugin as a dependency', () => {
    sibling();
    writeFileSync(
      join(tree, 'dep', 'plugin.json'),
      JSON.stringify({ id: 'dep', version: '0.1.0', cargoPackage: 'dep', roles: ['media'] }),
    );
    const result = buildModule();
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`${join(plugin, 'plugin.json')}: the dependency dep is a media plugin, which no plugin can depend on`);
  });

  it('refuses a "workspace" requirement from a plugin that does not follow Celesta\'s version, before building', () => {
    sibling();
    writeFileSync(
      join(plugin, 'plugin.json'),
      JSON.stringify({ id: 'demo', version: '0.1.0', module: 'index.ts', dependencies: { dep: 'workspace' } }),
    );
    const result = buildModule();
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('dependencies.dep is "workspace"');
    expect(existsSync(join(out, 'js'))).toBe(false);
  });
});

// Real builds of hooks modules and ambient declarations, which need the
// runtime built first, as above: the hooks are checked against the project
// types' `@celesta.studio/plugin-kit`.
describe('build.mts with hooks and ambient declarations', () => {
  const HOOKS =
    "import { definePlugin } from '@celesta.studio/plugin-kit';\n" +
    "import { extension } from './extension';\n" +
    'export default definePlugin({\n' +
    '  bundler: (options) => ({ ...options, loader: { ...options.loader, [extension]: "text" } }),\n' +
    '});\n';

  beforeEach(() => {
    rmSync(join(tree, 'dist'), { recursive: true, force: true });
    rmSync(join(plugin, 'Cargo.toml'));
    writeSource({ id: 'demo', version: '0.1.0', hooks: 'js/hooks.ts', ambientTypes: 'types/ambient.d.ts' });
    mkdirSync(join(plugin, 'js'));
    writeFileSync(join(plugin, 'js', 'hooks.ts'), HOOKS);
    writeFileSync(join(plugin, 'js', 'extension.ts'), "export const extension: string = '.palette';\n");
    mkdirSync(join(plugin, 'types'));
    writeFileSync(
      join(plugin, 'types', 'ambient.d.ts'),
      '/// <reference path="./colors.d.ts" />\n' +
        "declare module '*.palette' {\n  const colors: PaletteColors;\n  export default colors;\n}\n",
    );
    writeFileSync(join(plugin, 'types', 'colors.d.ts'), 'type PaletteColors = Readonly<Record<string, string>>;\n');
    writeFileSync(join(plugin, 'types', 'README.md'), 'not a declaration\n');
  });

  function writeSource(source: object) {
    writeFileSync(join(plugin, 'plugin.json'), JSON.stringify(source));
  }

  function buildHooks(extra: string[] = [], outFolder = 'dist') {
    return spawnSync(process.execPath, [script, 'demo', '--out', outFolder, ...extra], { cwd: tree, encoding: 'utf8' });
  }

  it('builds hooks into js/hooks.mjs that Node imports', async () => {
    const result = buildHooks();
    expect(result.status, result.stderr + result.stdout).toBe(0);
    const mod = await import(pathToFileURL(join(out, 'js', 'hooks.mjs')).href);
    expect(typeof mod.default.bundler).toBe('function');
    expect(mod.default.bundler({ loader: {} }).loader).toEqual({ '.palette': 'text' });
    expect(manifest().hooks).toBe('js/hooks.mjs');
    expect(manifest().module).toBeUndefined();
  }, 60_000);

  it("bundles the hooks module's own imports", () => {
    const result = buildHooks();
    expect(result.status, result.stderr + result.stdout).toBe(0);
    const bundle = readFileSync(join(out, 'js', 'hooks.mjs'), 'utf8');
    expect(bundle).toContain('.palette');
    expect(bundle).not.toMatch(/\bfrom\s*["'](?!node:)/);
    expect(bundle).not.toMatch(/\bimport\s*\(\s*["'](?!node:)/);
  }, 60_000);

  it('builds hooks whose CommonJS dependency requires a Node module', () => {
    // A CommonJS package in the plugin's own node_modules, bundled in.
    const legacy = join(plugin, 'node_modules', 'legacy');
    mkdirSync(legacy, { recursive: true });
    writeFileSync(join(legacy, 'package.json'), JSON.stringify({ name: 'legacy', main: 'index.js', types: 'index.d.ts' }));
    writeFileSync(join(legacy, 'index.js'), "module.exports = function separator() { return require('node:path').sep; };\n");
    writeFileSync(join(legacy, 'index.d.ts'), 'declare function separator(): string;\nexport = separator;\n');
    writeFileSync(
      join(plugin, 'js', 'hooks.ts'),
      "import { definePlugin } from '@celesta.studio/plugin-kit';\nimport separator from 'legacy';\n" +
        'export default definePlugin({ bundler: (options) => ({ ...options, define: { ...options.define, SEP: JSON.stringify(separator()) } }) });\n',
    );
    const result = buildHooks();
    expect(result.status, result.stderr + result.stdout).toBe(0);
    // Imported from a module of its own, where Node gives no `require`.
    const runner = join(tree, 'run-hooks.mjs');
    writeFileSync(
      runner,
      `const { default: hooks } = await import(${JSON.stringify(pathToFileURL(join(out, 'js', 'hooks.mjs')).href)});\n` +
        'process.stdout.write(hooks.bundler({ define: {} }).define.SEP);\n',
    );
    const ran = spawnSync(process.execPath, [runner], { encoding: 'utf8' });
    expect(ran.status, ran.stderr).toBe(0);
    expect(ran.stdout).toBe(JSON.stringify(sep));
  }, 60_000);

  it('builds hooks whose CommonJS dependency reads __dirname and __filename', () => {
    const legacy = join(plugin, 'node_modules', 'legacy-where');
    mkdirSync(legacy, { recursive: true });
    writeFileSync(join(legacy, 'package.json'), JSON.stringify({ name: 'legacy-where', main: 'index.js', types: 'index.d.ts' }));
    writeFileSync(
      join(legacy, 'index.js'),
      "const { basename } = require('node:path');\nmodule.exports = function where() { return basename(__dirname) + '/' + basename(__filename); };\n",
    );
    writeFileSync(join(legacy, 'index.d.ts'), 'declare function where(): string;\nexport = where;\n');
    writeFileSync(
      join(plugin, 'js', 'hooks.ts'),
      "import { definePlugin } from '@celesta.studio/plugin-kit';\nimport where from 'legacy-where';\n" +
        'export default definePlugin({ bundler: (options) => ({ ...options, define: { ...options.define, WHERE: JSON.stringify(where()) } }) });\n',
    );
    const result = buildHooks();
    expect(result.status, result.stderr + result.stdout).toBe(0);
    const runner = join(tree, 'run-where.mjs');
    writeFileSync(
      runner,
      `const { default: hooks } = await import(${JSON.stringify(pathToFileURL(join(out, 'js', 'hooks.mjs')).href)});\n` +
        'process.stdout.write(hooks.bundler({ define: {} }).define.WHERE);\n',
    );
    const ran = spawnSync(process.execPath, [runner], { encoding: 'utf8' });
    expect(ran.status, ran.stderr).toBe(0);
    // The bundled module's own folder and file: the dependency's are gone once it is bundled.
    expect(ran.stdout).toBe(JSON.stringify('js/hooks.mjs'));
  }, 60_000);

  it('keeps js/hooks.mjs when the module is built too', () => {
    writeSource({ id: 'demo', version: '0.1.0', module: 'js/index.ts', hooks: 'js/hooks.ts', ambientTypes: 'types/ambient.d.ts' });
    writeFileSync(join(plugin, 'js', 'index.ts'), 'export const answer: number = 42;\n');
    const result = buildHooks();
    expect(result.status, result.stderr + result.stdout).toBe(0);
    expect(existsSync(join(out, 'js', 'index.js'))).toBe(true);
    expect(existsSync(join(out, 'js', 'hooks.mjs'))).toBe(true);
    expect(manifest()).toMatchObject({ module: 'js/index.js', types: 'js/index.d.ts', hooks: 'js/hooks.mjs' });
  }, 60_000);

  it('fails on a type error in the hooks', () => {
    writeFileSync(join(plugin, 'js', 'extension.ts'), "export const extension: number = '.palette';\n");
    const result = buildHooks();
    expect(result.status).toBe(1);
    expect(result.stdout).toMatch(/extension\.ts.*TS2322/);
    expect(existsSync(join(out, 'js', 'hooks.mjs'))).toBe(false);
  }, 60_000);

  it("copies the ambientTypes folder's .d.ts files to types/ with their names", () => {
    const result = buildHooks();
    expect(result.status, result.stderr + result.stdout).toBe(0);
    expect(readdirSync(join(out, 'types')).sort()).toEqual(['ambient.d.ts', 'colors.d.ts']);
    expect(manifest().ambientTypes).toBe('types/ambient.d.ts');
  }, 60_000);

  it('fails on a type error in the ambient declarations', () => {
    writeFileSync(join(plugin, 'types', 'colors.d.ts'), 'type PaletteColors = Readonly<Record<string, Missing>>;\n');
    const result = buildHooks();
    expect(result.status).toBe(1);
    expect(result.stdout).toMatch(/colors\.d\.ts.*Cannot find name 'Missing'/);
  }, 60_000);

  it('fails before building when the output types/ overlaps the ambientTypes folder', () => {
    // --out demo/out puts the plugin directory at demo/out/demo, whose types/ is the ambientTypes folder.
    const types = join(plugin, 'out', 'demo', 'types');
    cpSync(join(plugin, 'types'), types, { recursive: true });
    writeSource({ id: 'demo', version: '0.1.0', hooks: 'js/hooks.ts', ambientTypes: 'out/demo/types/ambient.d.ts' });
    const result = buildHooks([], join('demo', 'out'));
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(
      `${join(plugin, 'plugin.json')}: the output ${types} overlaps the ambientTypes folder ${types}; pass another --out`,
    );
    expect(existsSync(join(plugin, 'out', 'demo', 'js', 'hooks.mjs'))).toBe(false);
  });

  describe('the palette sample in a project', () => {
    const sample = join(repository, 'examples', 'plugins', 'palette');
    const projectTypes = join(repository, 'packages', 'cli', 'dist', 'project-types');
    const tsc = join(repository, 'packages', 'cli', 'node_modules', 'typescript', 'bin', 'tsc');

    /** A project whose `.celesta/` holds the sample's ambient declarations as Celesta installs them, importing ./brand.palette in `source`. */
    function projectWith(source: string): string {
      const built = spawnSync(process.execPath, [script, sample, '--out', join(tree, 'built')], { encoding: 'utf8' });
      expect(built.status, built.stderr + built.stdout).toBe(0);
      const project = join(tree, 'project');
      const support = join(project, '.celesta');
      mkdirSync(project, { recursive: true });
      cpSync(projectTypes, support, { recursive: true });
      cpSync(join(tree, 'built', 'palette', 'types'), join(support, 'plugins', 'palette', 'ambient'), { recursive: true });
      writeFileSync(
        join(support, 'node_modules', '@types', 'celesta-plugins', 'index.d.ts'),
        '/// <reference path="../../../plugins/palette/ambient/ambient.d.ts" />\n',
      );
      writeFileSync(join(project, 'tsconfig.json'), JSON.stringify({ extends: './.celesta/tsconfig.json' }));
      writeFileSync(join(project, 'brand.palette'), 'accent #ff8800\n');
      writeFileSync(join(project, 'entry.ts'), source);
      return project;
    }

    it('a project declaring the palette sample typechecks its .palette import', () => {
      const project = projectWith("import colors from './brand.palette';\nexport const accent: string | undefined = colors.accent;\n");
      const checked = spawnSync(process.execPath, [tsc, '--noEmit', '-p', project], { encoding: 'utf8' });
      expect(checked.status, checked.stdout).toBe(0);
    }, 60_000);

    it('and reports a wrong use of it', () => {
      const project = projectWith("import colors from './brand.palette';\nexport const accent: number | undefined = colors.accent;\n");
      const checked = spawnSync(process.execPath, [tsc, '--noEmit', '-p', project], { encoding: 'utf8' });
      expect(checked.status).not.toBe(0);
      expect(checked.stdout).toMatch(/entry\.ts.*TS2322/);
    }, 60_000);
  });

  describe('with --skip-js', () => {
    function built(files: string[], celesta = range) {
      for (const file of files) {
        mkdirSync(dirname(join(out, file)), { recursive: true });
        writeFileSync(join(out, file), 'export {};\n');
      }
      writeFileSync(join(out, 'celesta-plugin.json'), JSON.stringify({ celesta }));
    }

    it('reuses the hooks and ambient declarations an earlier run built', () => {
      built(['js/hooks.mjs', 'types/ambient.d.ts']);
      const result = buildHooks(['--skip-js']);
      expect(result.status, result.stderr).toBe(0);
      expect(manifest()).toMatchObject({ hooks: 'js/hooks.mjs', ambientTypes: 'types/ambient.d.ts' });
    });

    it('refuses --skip-js when js/hooks.mjs is missing', () => {
      built(['types/ambient.d.ts']);
      const result = buildHooks(['--skip-js']);
      expect(result.status).toBe(1);
      expect(result.stderr).toContain(`${join(out, 'js', 'hooks.mjs')} is missing; build ${plugin} once without --skip-js`);
    });

    it('refuses --skip-js when the ambient declarations are missing', () => {
      built(['js/hooks.mjs']);
      const result = buildHooks(['--skip-js']);
      expect(result.status).toBe(1);
      expect(result.stderr).toContain(`${join(out, 'types', 'ambient.d.ts')} is missing; build ${plugin} once without --skip-js`);
    });

    it('refuses --skip-js for a hooks-only plugin built for another range', () => {
      built(['js/hooks.mjs', 'types/ambient.d.ts'], '>=0.1.0, <0.2.0');
      const result = buildHooks(['--skip-js']);
      expect(result.status).toBe(1);
      expect(result.stderr).toContain('was built for Celesta >=0.1.0, <0.2.0');
    });
  });
});
