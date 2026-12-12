import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateRawSync } from 'node:zlib';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

const packageFolder = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const cli = join(packageFolder, 'src', 'cli.ts');
const { version } = JSON.parse(readFileSync(join(packageFolder, 'package.json'), 'utf8')) as { version: string };
const [major, minor] = version.split('.').map(Number) as [number, number];
// A range with this package's version in it, and one without.
const range = `>=${major}.${minor}.0, <${major}.${minor + 1}.0`;
const other = `>=${major}.${minor + 1}.0, <${major}.${minor + 2}.0`;

const LINUX = 'x86_64-unknown-linux-gnu';
const WINDOWS = 'x86_64-pc-windows-msvc';

// A plugin repository in a temporary folder, with an empty CARGO_HOME so
// that no Cargo configuration of the machine's applies. `CARGO` is Node, run in the
// plugin's folder, so `cargo metadata ...` and `cargo build ...` run the
// `metadata` and `build` files there: the first prints what Cargo would
// (with dependencies or, with --no-deps, without), the second writes the
// binary where Cargo would and records its arguments and RUSTFLAGS. rustc
// is the real one, always given a --target, so the platform is the same on
// every host.
let plugin: string;

function writePluginJson(fields: object) {
  writeFileSync(join(plugin, 'plugin.json'), JSON.stringify({ id: 'acme.demo', version: '0.2.0', celesta: range, ...fields }));
}

function crate(name: string, files: Record<string, string>) {
  const directory = join(plugin, 'registry-src', name);
  mkdirSync(directory, { recursive: true });
  for (const [file, text] of Object.entries(files)) writeFileSync(join(directory, file), text);
  return { id: `${name} 1.0.0`, name, version: '1.0.0', manifest_path: join(directory, 'Cargo.toml'), license: 'MIT', repository: null, dependencies: [] };
}

beforeEach(() => {
  plugin = realpathSync(mkdtempSync(join(tmpdir(), 'celesta-plugin-build-')));
  writeFileSync(join(plugin, 'package.json'), '{ "type": "commonjs" }\n');
  writePluginJson({ cargoPackage: 'acme-demo', licenses: ['LICENSE-MIT'], description: 'Draws demos.', homepage: 'https://acme.example/demo' });
  writeFileSync(join(plugin, 'LICENSE-MIT'), 'mit\n');
  writeFileSync(join(plugin, 'Cargo.toml'), '[package]\nname = "acme-demo"\nversion = "0.2.0"\n');
  const self = { id: 'acme-demo 0.2.0', name: 'acme-demo', version: '0.2.0', manifest_path: join(plugin, 'Cargo.toml'), dependencies: [] };
  const serde = crate('serde', { 'LICENSE-APACHE': 'apache\n', 'LICENSE-MIT': 'serde mit\n' });
  const tempfile = crate('tempfile', { LICENSE: 'tempfile\n' });
  const graph = {
    workspace_root: plugin,
    target_directory: join(plugin, 'target'),
    workspace_members: [self.id],
    packages: [self, serde, tempfile],
    resolve: {
      nodes: [
        { id: self.id, deps: [{ pkg: serde.id, dep_kinds: [{ kind: null }] }, { pkg: tempfile.id, dep_kinds: [{ kind: 'dev' }] }] },
        { id: serde.id, deps: [] },
        { id: tempfile.id, deps: [] },
      ],
    },
  };
  const noDeps = { workspace_root: plugin, target_directory: join(plugin, 'target'), packages: [self] };
  writeFileSync(
    join(plugin, 'metadata'),
    "require('node:fs').appendFileSync(require('node:path').join(__dirname, 'ran-metadata.txt'), process.argv.slice(2).join(' ') + '\\n');\n" +
      `console.log(JSON.stringify(process.argv.includes('--no-deps') ? ${JSON.stringify(noDeps)} : ${JSON.stringify(graph)}));\n`,
  );
  writeFileSync(
    join(plugin, 'build'),
    "const { mkdirSync, writeFileSync } = require('node:fs');\n" +
      "const { join } = require('node:path');\n" +
      'const at = (flag) => process.argv[process.argv.indexOf(flag) + 1];\n' +
      "writeFileSync(join(__dirname, 'ran-build.json'), JSON.stringify({ args: process.argv.slice(2), rustflags: process.env.RUSTFLAGS ?? null }));\n" +
      "const folder = join(__dirname, 'target', at('--target'), 'release');\n" +
      'mkdirSync(folder, { recursive: true });\n' +
      "writeFileSync(join(folder, at('--bin') + (at('--target').includes('windows') ? '.exe' : '')), at('--target'));\n",
  );
});

afterEach(() => {
  rmSync(plugin, { recursive: true, force: true });
});

function build(args: string[], env: NodeJS.ProcessEnv = {}) {
  return spawnSync(process.execPath, [cli, ...args], {
    cwd: plugin,
    encoding: 'utf8',
    env: {
      ...process.env,
      CARGO: process.execPath,
      CARGO_HOME: join(plugin, 'cargo-home'),
      CARGO_BUILD_TARGET: undefined,
      RUSTFLAGS: undefined,
      CARGO_ENCODED_RUSTFLAGS: undefined,
      [`CARGO_TARGET_${WINDOWS.toUpperCase().replace(/-/g, '_')}_RUSTFLAGS`]: undefined,
      ...env,
    },
  });
}

const out = () => join(plugin, 'dist', 'acme.demo');
const manifest = () => JSON.parse(readFileSync(join(out(), 'celesta-plugin.json'), 'utf8'));
const cargoRun = (): { args: string[]; rustflags: string | null } => JSON.parse(readFileSync(join(plugin, 'ran-build.json'), 'utf8'));

/** The entries of a ZIP: path, Unix mode, and contents. */
function readZip(path: string): [string, string, string][] {
  const bytes = readFileSync(path);
  const end = bytes.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  let at = bytes.readUInt32LE(end + 16);
  const entries: [string, string, string][] = [];
  for (let i = 0; i < bytes.readUInt16LE(end + 10); i++) {
    const nameLength = bytes.readUInt16LE(at + 28);
    const local = bytes.readUInt32LE(at + 42);
    const size = bytes.readUInt32LE(at + 20);
    const start = local + 30 + bytes.readUInt16LE(local + 26) + bytes.readUInt16LE(local + 28);
    entries.push([
      bytes.subarray(at + 46, at + 46 + nameLength).toString('utf8'),
      (bytes.readUInt32LE(at + 38) >>> 16).toString(8),
      inflateRawSync(bytes.subarray(start, start + size)).toString('utf8'),
    ]);
    at += 46 + nameLength + bytes.readUInt16LE(at + 30) + bytes.readUInt16LE(at + 32);
  }
  return entries;
}

describe('celesta-plugin-build', () => {
  it('prints its usage and its version', () => {
    const help = build(['--help']);
    expect(help.status, help.stderr).toBe(0);
    expect(help.stdout).toContain('Usage: celesta-plugin-build');
    for (const option of ['--out', '--target', '--skip-js', '--targets', '--registry', '--download']) expect(help.stdout).toContain(option);
    expect(build(['--version']).stdout.trim()).toBe(version);
  });

  it("writes the manifest with plugin.json's range, the program, and the crates' licenses", () => {
    const result = build(['--target', LINUX]);
    expect(result.status, result.stderr).toBe(0);
    expect(manifest()).toEqual({
      id: 'acme.demo',
      version: '0.2.0',
      protocol: 1,
      celesta: range,
      executable: { 'linux-x86_64': 'bin/linux-x86_64/acme-demo' },
      description: 'Draws demos.',
      homepage: 'https://acme.example/demo',
    });
    expect(readFileSync(join(out(), 'bin', 'linux-x86_64', 'acme-demo'), 'utf8')).toBe(LINUX);
    // The program's own license is plugin.json's; serde ships, tempfile is for tests alone.
    expect(readdirSync(join(out(), 'licenses')).sort()).toEqual(['LICENSE-MIT', 'rust', 'rust-packages.json']);
    expect(readdirSync(join(out(), 'licenses', 'rust'))).toEqual(['serde-1.0.0']);
    expect(readdirSync(join(out(), 'licenses', 'rust', 'serde-1.0.0')).sort()).toEqual(['LICENSE-APACHE', 'LICENSE-MIT']);
    expect(JSON.parse(readFileSync(join(out(), 'licenses', 'rust-packages.json'), 'utf8'))).toEqual([
      { name: 'serde', version: '1.0.0', license: 'MIT', repository: null },
    ]);
    // Not Windows: no static C runtime.
    expect(cargoRun().args).not.toContain('--config');
  });

  it.each([
    [{}, 'celesta is required'],
    [{ celesta: other }, `celesta is "${other}", which leaves out @celesta.studio/plugin-build ${version}`],
    [{ celesta: '0.11 || 0.12' }, 'which is not a Cargo version requirement'],
  ])('refuses plugin.json %j before Cargo builds', (fields, error) => {
    const source = JSON.parse(readFileSync(join(plugin, 'plugin.json'), 'utf8'));
    delete source.celesta;
    writeFileSync(join(plugin, 'plugin.json'), JSON.stringify({ ...source, ...fields }));
    const result = build(['--target', LINUX]);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(error);
    expect(existsSync(join(plugin, 'ran-build.json'))).toBe(false);
  });

  it("checks the celesta-plugin crate in Cargo.lock against the range before Cargo builds", () => {
    const lock = (crateVersion: string) =>
      writeFileSync(
        join(plugin, 'Cargo.lock'),
        `version = 4\r\n\r\n[[package]]\r\nname = "celesta-plugin"\r\nversion = "${crateVersion}"\r\n\r\n[[package]]\r\nname = "acme-demo"\r\nversion = "0.2.0"\r\n`,
      );
    lock(`${major}.${minor - 1 < 0 ? 0 : minor - 1}.9`);
    if (minor > 0) {
      const refused = build(['--target', LINUX]);
      expect(refused.status).toBe(1);
      expect(refused.stderr).toContain(`which leaves out the celesta-plugin crate in ${join(plugin, 'Cargo.lock')}`);
      expect(existsSync(join(plugin, 'ran-build.json'))).toBe(false);
    }
    lock(`${major}.${minor}.3`);
    const result = build(['--target', LINUX]);
    expect(result.status, result.stderr).toBe(0);
  });

  it('checks every celesta-plugin version a Cargo.lock holds', () => {
    writeFileSync(
      join(plugin, 'Cargo.lock'),
      'version = 4\n\n' +
        `[[package]]\nname = "celesta-plugin"\nversion = "${major + 1}.0.0"\n\n` +
        `[[package]]\nname = "celesta-plugin"\nversion = "${major}.${minor}.3"\n`,
    );
    const refused = build(['--target', LINUX]);
    expect(refused.status).toBe(1);
    expect(refused.stderr).toContain(`which leaves out the celesta-plugin crate in ${join(plugin, 'Cargo.lock')} ${major + 1}.0.0`);
  });

  it("refuses an output that is, or holds, the plugin's folder, whose files it would replace", () => {
    // <out>/acme.demo is the plugin's folder, and then a folder above it.
    for (const folder of [join(plugin, 'acme.demo'), join(plugin, 'acme.demo', 'inner')]) {
      mkdirSync(join(folder, 'js'), { recursive: true });
      writeFileSync(join(folder, 'plugin.json'), JSON.stringify({ id: 'acme.demo', version: '0.2.0', celesta: range, module: 'js/index.ts' }));
      writeFileSync(join(folder, 'js', 'index.ts'), 'export {};\n');
      const result = build([folder, '--out', plugin]);
      expect(result.status).toBe(1);
      expect(result.stderr).toContain(`the output ${join(plugin, 'acme.demo')} is, or holds, the plugin's folder`);
      expect(readFileSync(join(folder, 'js', 'index.ts'), 'utf8')).toBe('export {};\n');
    }
  });

  it('builds for the target the Cargo configuration names, unless --target names another', () => {
    mkdirSync(join(plugin, '.cargo'));
    writeFileSync(join(plugin, '.cargo', 'config.toml'), `[build]\ntarget = "${WINDOWS}"\n`);
    const result = build([]);
    expect(result.status, result.stderr).toBe(0);
    expect(cargoRun().args).toEqual(expect.arrayContaining(['--target', WINDOWS]));
    expect(manifest().executable).toEqual({ 'windows-x86_64': 'bin/windows-x86_64/acme-demo.exe' });
    // The static C runtime and the crate licenses follow that target too.
    expect(cargoRun().args).toEqual(expect.arrayContaining(['--config', `build.rustflags=["-C","target-feature=+crt-static"]`]));
    expect(readFileSync(join(plugin, 'ran-metadata.txt'), 'utf8')).toContain(`--filter-platform ${WINDOWS} `);

    const given = build(['--target', LINUX]);
    expect(given.status, given.stderr).toBe(0);
    expect(cargoRun().args).toEqual(expect.arrayContaining(['--target', LINUX]));

    writeFileSync(join(plugin, '.cargo', 'config.toml'), `[build]\ntarget = ["${WINDOWS}", "${LINUX}"]\n`);
    const several = build([]);
    expect(several.status).toBe(1);
    expect(several.stderr).toContain('build.target names');
  });

  it("builds for the host's triple when the Cargo configuration names host-tuple", () => {
    mkdirSync(join(plugin, '.cargo'));
    writeFileSync(join(plugin, '.cargo', 'config.toml'), '[build]\ntarget = "host-tuple"\n');
    const host = /^host:\s*(\S+)/m.exec(spawnSync('rustc', ['-vV'], { encoding: 'utf8' }).stdout)![1]!;
    const result = build([]);
    expect(result.status, result.stderr).toBe(0);
    expect(cargoRun().args).toEqual(expect.arrayContaining(['--target', host]));
  });

  it('builds a plugin with no program for host-tuple without asking rustc', () => {
    mkdirSync(join(plugin, 'js'));
    writeFileSync(join(plugin, 'js', 'index.ts'), 'export const length: number = 2;\n');
    writePluginJson({ module: 'js/index.ts' });
    const result = build(['--target', 'host-tuple'], { PATH: dirname(process.execPath) });
    expect(result.status, result.stderr).toBe(0);
    expect(manifest().executable).toBeUndefined();
  });

  it('reads the files the Cargo configuration includes', () => {
    mkdirSync(join(plugin, '.cargo'));
    writeFileSync(join(plugin, '.cargo', 'config.toml'), 'include = ["shared.toml"]\n');
    writeFileSync(join(plugin, '.cargo', 'shared.toml'), `[build]\ntarget = "${WINDOWS}"\nrustflags = "--cfg acme"\n`);
    const result = build([]);
    expect(result.status, result.stderr).toBe(0);
    const { args } = cargoRun();
    expect(args).toEqual(expect.arrayContaining(['--target', WINDOWS]));
    expect(args.slice(args.indexOf('--config'), args.indexOf('--config') + 2)).toEqual([
      '--config',
      'build.rustflags="--cfg acme -C target-feature=+crt-static"',
    ]);
  });

  it('links a Windows program to the C runtime statically', () => {
    const result = build(['--target', WINDOWS]);
    expect(result.status, result.stderr).toBe(0);
    const { args } = cargoRun();
    expect(args.slice(args.indexOf('--config'), args.indexOf('--config') + 2)).toEqual([
      '--config',
      'build.rustflags=["-C","target-feature=+crt-static"]',
    ]);
    expect(manifest().executable).toEqual({ 'windows-x86_64': 'bin/windows-x86_64/acme-demo.exe' });
  });

  // Cargo takes rustflags from the target's settings, else from build.rustflags,
  // and joins a --config list to a list but lets a --config string replace a string.
  const CRT = '["-C","target-feature=+crt-static"]';
  it.each([
    ['build.rustflags as a list', '[build]\nrustflags = ["--cfg", "acme"]\n', {}, `build.rustflags=${CRT}`],
    ['build.rustflags as a string', '[build]\nrustflags = "--cfg acme"\n', {}, 'build.rustflags="--cfg acme -C target-feature=+crt-static"'],
    [
      "the target's rustflags",
      `[target.${WINDOWS}]\nrustflags = ["--cfg", "acme"]\n[build]\nrustflags = ["--cfg", "other"]\n`,
      {},
      `target.${WINDOWS}.rustflags=${CRT}`,
    ],
    [
      "the target's rustflags as a string",
      `[target.${WINDOWS}]\nrustflags = "--cfg acme"\n`,
      {},
      `target.${WINDOWS}.rustflags="--cfg acme -C target-feature=+crt-static"`,
    ],
    [
      'a cfg the target meets',
      `[target.'cfg(all(windows, target_env = "msvc"))']\nrustflags = ["--cfg", "acme"]\n[build]\nrustflags = ["--cfg", "other"]\n`,
      {},
      `target.${WINDOWS}.rustflags=${CRT}`,
    ],
    [
      'a cfg the flag itself brings in',
      `[target.'cfg(target_feature = "crt-static")']\nrustflags = ["--cfg", "acme"]\n[build]\nrustflags = ["--cfg", "other"]\n`,
      {},
      `target.${WINDOWS}.rustflags=${CRT}`,
    ],
    ['a cfg the target does not meet', `[target.'cfg(unix)']\nrustflags = ["--cfg", "acme"]\n`, {}, `build.rustflags=${CRT}`],
    // Empty target flags leave build.rustflags in use, as Cargo does.
    [
      "the target's empty rustflags",
      `[target.${WINDOWS}]\nrustflags = []\n[build]\nrustflags = "--cfg acme"\n`,
      {},
      'build.rustflags="--cfg acme -C target-feature=+crt-static"',
    ],
    [
      "the target's rustflags set empty in the environment",
      '[build]\nrustflags = ["--cfg", "acme"]\n',
      { [`CARGO_TARGET_${WINDOWS.toUpperCase().replace(/-/g, '_')}_RUSTFLAGS`]: '' },
      `build.rustflags=${CRT}`,
    ],
    [
      "the target's rustflags from the environment",
      '[build]\nrustflags = ["--cfg", "other"]\n',
      { [`CARGO_TARGET_${WINDOWS.toUpperCase().replace(/-/g, '_')}_RUSTFLAGS`]: '--cfg acme' },
      `target.${WINDOWS}.rustflags=${CRT}`,
    ],
  ])('adds the static C runtime where the Cargo configuration gives rustflags: %s', (_, config, env, expected) => {
    mkdirSync(join(plugin, '.cargo'));
    writeFileSync(join(plugin, '.cargo', 'config.toml'), config);
    const result = build(['--target', WINDOWS], env);
    expect(result.status, result.stderr).toBe(0);
    const { args } = cargoRun();
    expect(args.slice(args.indexOf('--config'), args.indexOf('--config') + 2)).toEqual(['--config', expected]);
  });

  it('adds the static C runtime to RUSTFLAGS when the environment gives them, which win over the configuration', () => {
    const result = build(['--target', WINDOWS], { RUSTFLAGS: '-C debuginfo=1' });
    expect(result.status, result.stderr).toBe(0);
    expect(cargoRun()).toEqual(expect.objectContaining({ rustflags: '-C debuginfo=1 -C target-feature=+crt-static' }));
    expect(cargoRun().args).not.toContain('--config');
  });

  it('writes the same archives every time, naming every target in the manifest', () => {
    const targets = 'linux-x86_64,macos-aarch64,windows-x86_64';
    const args = ['--target', LINUX, '--targets', targets, '--registry', 'dist/registry', '--download', 'dist/release'];
    // Another target's program an earlier run left stays out of this target's archives,
    // as do the rest of what the output folder holds and the build did not write.
    mkdirSync(join(out(), 'bin', 'macos-aarch64'), { recursive: true });
    writeFileSync(join(out(), 'bin', 'macos-aarch64', 'acme-demo'), 'macos');
    for (const stale of ['js/index.js', 'types/old.d.ts', '.types/out/index.d.ts', 'skills/old/SKILL.md', 'notes.txt']) {
      mkdirSync(dirname(join(out(), stale)), { recursive: true });
      writeFileSync(join(out(), stale), 'stale');
    }
    writeFileSync(join(out(), '.DS_Store'), 'finder');
    // A library the program loads, beside it, goes with it.
    mkdirSync(join(out(), 'bin', 'linux-x86_64'), { recursive: true });
    writeFileSync(join(out(), 'bin', 'linux-x86_64', 'libacme.so'), 'library');
    const first = build(args);
    expect(first.status, first.stderr).toBe(0);
    expect(manifest().executable).toEqual({
      'linux-x86_64': 'bin/linux-x86_64/acme-demo',
      'macos-aarch64': 'bin/macos-aarch64/acme-demo',
      'windows-x86_64': 'bin/windows-x86_64/acme-demo.exe',
    });
    const registry = join(plugin, 'dist', 'registry', 'acme.demo', 'linux-x86_64.zip');
    const download = join(plugin, 'dist', 'release', 'acme-demo-0.2.0-linux-x86_64.zip');
    const entries = readZip(registry);
    expect(entries.map(([path, mode]) => [path, mode])).toEqual([
      ['bin/linux-x86_64/acme-demo', '100755'],
      ['bin/linux-x86_64/libacme.so', '100644'],
      ['celesta-plugin.json', '100644'],
      ['licenses/LICENSE-MIT', '100644'],
      ['licenses/rust-packages.json', '100644'],
      ['licenses/rust/serde-1.0.0/LICENSE-APACHE', '100644'],
      ['licenses/rust/serde-1.0.0/LICENSE-MIT', '100644'],
    ]);
    expect(readZip(download).map(([path]) => path)).toEqual(entries.map(([path]) => `acme.demo/${path}`));
    const bytes = [readFileSync(registry), readFileSync(download)];
    const second = build(args);
    expect(second.status, second.stderr).toBe(0);
    expect(readFileSync(registry).equals(bytes[0]!)).toBe(true);
    expect(readFileSync(download).equals(bytes[1]!)).toBe(true);
  });

  it.each([
    ['--registry', 'dist'],
    ['--download', 'dist/acme.demo/bin/linux-x86_64'],
  ])('refuses %s %s, which writes into the plugin directory', (option, folder) => {
    const result = build(['--target', LINUX, option, folder]);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`${option} writes into the plugin directory ${out()}`);
  });

  it('drops the program an earlier run built under another name', () => {
    expect(build(['--target', LINUX]).status).toBe(0);
    writeFileSync(join(plugin, 'Cargo.toml'), '[package]\nname = "acme-renamed"\nversion = "0.2.0"\n');
    writePluginJson({ cargoPackage: 'acme-renamed', licenses: ['LICENSE-MIT'] });
    const metadata = readFileSync(join(plugin, 'metadata'), 'utf8').replaceAll('acme-demo', 'acme-renamed');
    writeFileSync(join(plugin, 'metadata'), metadata);
    const result = build(['--target', LINUX]);
    expect(result.status, result.stderr).toBe(0);
    expect(readdirSync(join(out(), 'bin', 'linux-x86_64'))).toEqual(['acme-renamed']);
  });

  // Only where the disk ignores case, as macOS's and Windows' do by default.
  const caseInsensitive = existsSync(tmpdir().toUpperCase()) && existsSync(tmpdir().toLowerCase());
  it.runIf(caseInsensitive)('keeps the program when cargoPackage changes only in case', () => {
    expect(build(['--target', LINUX]).status).toBe(0);
    writeFileSync(join(plugin, 'Cargo.toml'), '[package]\nname = "Acme-Demo"\nversion = "0.2.0"\n');
    writePluginJson({ cargoPackage: 'Acme-Demo', licenses: ['LICENSE-MIT'] });
    writeFileSync(join(plugin, 'metadata'), readFileSync(join(plugin, 'metadata'), 'utf8').replaceAll('acme-demo', 'Acme-Demo'));
    const result = build(['--target', LINUX]);
    expect(result.status, result.stderr).toBe(0);
    expect(existsSync(join(out(), ...manifest().executable['linux-x86_64'].split('/')))).toBe(true);
  });

  it('archives only the hooks of a plugin whose module is gone', () => {
    mkdirSync(join(plugin, 'js'));
    writeFileSync(join(plugin, 'js', 'index.ts'), 'export const length: number = 2;\n');
    writeFileSync(join(plugin, 'js', 'hooks.ts'), 'export default {};\n');
    writePluginJson({ module: 'js/index.ts' });
    expect(build([]).status).toBe(0);
    writePluginJson({ hooks: 'js/hooks.ts' });
    const result = build(['--registry', 'dist/registry']);
    expect(result.status, result.stderr).toBe(0);
    expect(existsSync(join(out(), 'js', 'index.js'))).toBe(true);
    expect(readZip(join(plugin, 'dist', 'registry', 'acme.demo', 'any.zip')).map(([path]) => path)).toEqual([
      'celesta-plugin.json',
      'js/hooks.mjs',
    ]);
  });

  it('refuses --targets that leave out the target this run builds', () => {
    const result = build(['--target', LINUX, '--targets', 'macos-aarch64']);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('--targets (macos-aarch64) leaves out linux-x86_64, which this run builds');
  });

  it('checks a module against the @celesta.studio packages the plugin installs, and leaves them to Celesta', () => {
    const react = join(plugin, 'node_modules', '@celesta.studio', 'react');
    mkdirSync(react, { recursive: true });
    writeFileSync(join(react, 'package.json'), JSON.stringify({ name: '@celesta.studio/react', version, types: 'index.d.ts' }));
    writeFileSync(join(react, 'index.d.ts'), 'export declare function frames(seconds: number): number;\n');
    mkdirSync(join(plugin, 'js'));
    writeFileSync(join(plugin, 'js', 'index.ts'), "import { frames } from '@celesta.studio/react';\n\nexport const length: number = frames(2);\n");
    writePluginJson({ module: 'js/index.ts' });
    const result = build(['--registry', 'dist/registry']);
    expect(result.status, result.stderr).toBe(0);
    expect(readFileSync(join(out(), 'js', 'index.js'), 'utf8')).toContain('from "@celesta.studio/react"');
    expect(readFileSync(join(out(), 'js', 'index.d.ts'), 'utf8')).toContain('export declare const length: number;');
    expect(manifest()).toEqual(expect.objectContaining({ module: 'js/index.js', types: 'js/index.d.ts', celesta: range }));
    // A plugin without a program has one archive for every system.
    expect(readZip(join(plugin, 'dist', 'registry', 'acme.demo', 'any.zip')).map(([path]) => path)).toEqual([
      'celesta-plugin.json',
      'js/index.d.ts',
      'js/index.js',
    ]);

    writeFileSync(join(plugin, 'js', 'index.ts'), "import { frames } from '@celesta.studio/react';\n\nexport const length: string = frames(2);\n");
    const failed = build([]);
    expect(failed.status).toBe(1);
    expect(failed.stdout).toContain("Type 'number' is not assignable to type 'string'");
  });
});
