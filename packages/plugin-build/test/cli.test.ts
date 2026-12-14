import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateRawSync } from 'node:zlib';

import { SemVer } from 'semver';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

const packageFolder = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const cli = join(packageFolder, 'src', 'cli.ts');
const { version } = JSON.parse(readFileSync(join(packageFolder, 'package.json'), 'utf8')) as { version: string };
// Keep the pre-release in the comparator and omit any build metadata.
const { major, minor, patch, version: minimum } = new SemVer(version);
const openRange = `>=${minimum}`;
const range = `${openRange}, <${major}.${minor + 1}.0`;
const compatibleCrate = `${major}.${minor}.${patch + 1}`;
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
    for (const option of ['--out', '--target', '--celesta', '--skip-js', '--features', '--no-default-features', '--targets', '--registry', '--download']) {
      expect(help.stdout).toContain(option);
    }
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
    const incompatible = minor > 0 ? `${major}.${minor - 1}.9` : `${major}.1.0`;
    lock(incompatible);
    const refused = build(['--target', LINUX]);
    expect(refused.status).toBe(1);
    expect(refused.stderr).toContain(`which leaves out the celesta-plugin crate in ${join(plugin, 'Cargo.lock')} ${incompatible}`);
    expect(existsSync(join(plugin, 'ran-build.json'))).toBe(false);

    lock(compatibleCrate);
    const result = build(['--target', LINUX]);
    expect(result.status, result.stderr).toBe(0);
  });

  it('checks every celesta-plugin version a Cargo.lock holds', () => {
    writeFileSync(
      join(plugin, 'Cargo.lock'),
      'version = 4\n\n' +
        `[[package]]\nname = "celesta-plugin"\nversion = "${major + 1}.0.0"\n\n` +
        `[[package]]\nname = "celesta-plugin"\nversion = "${compatibleCrate}"\n`,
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

  it('accepts an open upper bound and --celesta override (even when plugin.json omits celesta)', () => {
    writePluginJson({ celesta: openRange, cargoPackage: 'acme-demo', licenses: ['LICENSE-MIT'] });
    const open = build(['--target', LINUX]);
    expect(open.status, open.stderr).toBe(0);
    expect(manifest().celesta).toBe(openRange);

    const overridden = build(['--target', LINUX, '--celesta', range]);
    expect(overridden.status, overridden.stderr).toBe(0);
    expect(manifest().celesta).toBe(range);

    const withoutField = JSON.parse(readFileSync(join(plugin, 'plugin.json'), 'utf8'));
    delete withoutField.celesta;
    writeFileSync(join(plugin, 'plugin.json'), JSON.stringify(withoutField));
    const cliOnly = build(['--target', LINUX, '--celesta', range]);
    expect(cliOnly.status, cliOnly.stderr).toBe(0);
    expect(manifest().celesta).toBe(range);

    const outOfRange = build(['--target', LINUX, '--celesta', other]);
    expect(outOfRange.status).toBe(1);
    expect(outOfRange.stderr).toContain(`which leaves out @celesta.studio/plugin-build ${version}`);

    const badSyntax = build(['--target', LINUX, '--celesta', '0.11 || 0.12']);
    expect(badSyntax.status).toBe(1);
    expect(badSyntax.stderr).toContain('--celesta: "0.11 || 0.12" is not a Cargo version requirement');
  });

  it('passes --target explicitly (precedence: --target > CARGO_BUILD_TARGET > host), ignoring .cargo/config.toml build.target', () => {
    mkdirSync(join(plugin, '.cargo'), { recursive: true });
    writeFileSync(join(plugin, '.cargo', 'config.toml'), `[build]\ntarget = "${WINDOWS}"\n`);
    const host = /^host:\s*(\S+)/m.exec(spawnSync('rustc', ['-vV'], { encoding: 'utf8' }).stdout)![1]!;

    const fromHost = build([]);
    expect(fromHost.status, fromHost.stderr).toBe(0);
    expect(cargoRun().args).toEqual(expect.arrayContaining(['--target', host]));

    const fromEnv = build([], { CARGO_BUILD_TARGET: LINUX });
    expect(fromEnv.status, fromEnv.stderr).toBe(0);
    expect(cargoRun().args).toEqual(expect.arrayContaining(['--target', LINUX]));

    const fromFlag = build(['--target', WINDOWS], { CARGO_BUILD_TARGET: LINUX });
    expect(fromFlag.status, fromFlag.stderr).toBe(0);
    expect(cargoRun().args).toEqual(expect.arrayContaining(['--target', WINDOWS]));
  });

  it('builds a plugin with no program for host-tuple without asking rustc', () => {
    mkdirSync(join(plugin, 'js'));
    writeFileSync(join(plugin, 'js', 'index.ts'), 'export const length: number = 2;\n');
    writePluginJson({ module: 'js/index.ts' });
    const result = build(['--target', 'host-tuple'], { PATH: dirname(process.execPath) });
    expect(result.status, result.stderr).toBe(0);
    expect(manifest().executable).toBeUndefined();
  });

  it('builds a Windows program without overriding Cargo rustflags', () => {
    const result = build(['--target', WINDOWS], { RUSTFLAGS: '-C debuginfo=1' });
    expect(result.status, result.stderr).toBe(0);
    expect(cargoRun().args).not.toContain('--config');
    expect(cargoRun().rustflags).toBe('-C debuginfo=1');
    expect(manifest().executable).toEqual({ 'windows-x86_64': 'bin/windows-x86_64/acme-demo.exe' });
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
      'licenses/npm-packages.json',
    ]);
  });

  it('builds the program with the Cargo features given, and lists the crates those features reach', () => {
    const result = build(['--target', LINUX, '--features', 'b,a', '--features', 'c a', '--no-default-features']);
    expect(result.status, result.stderr).toBe(0);
    const args = cargoRun().args;
    expect(args.slice(args.indexOf('--target'))).toEqual(['--target', LINUX, '--no-default-features', '--features', 'a,b,c']);
    const graph = readFileSync(join(plugin, 'ran-metadata.txt'), 'utf8')
      .split('\n')
      .find((line) => line.includes('--filter-platform'))!;
    expect(graph).toContain('--no-default-features --features a,b,c');
    // What the plugin directory was built with stays out of the archives.
    expect(JSON.parse(readFileSync(join(out(), '.celesta-plugin-build.json'), 'utf8'))).toEqual({
      targets: { 'linux-x86_64': { program: 'bin/linux-x86_64/acme-demo', features: ['a', 'b', 'c'], defaultFeatures: false } },
    });
  });

  it("drops the other targets' programs an earlier run built with other features", () => {
    expect(build(['--target', WINDOWS]).status).toBe(0);
    expect(build(['--target', LINUX]).status).toBe(0);
    expect(Object.keys(manifest().executable)).toEqual(['windows-x86_64', 'linux-x86_64']);
    const withFeature = build(['--target', LINUX, '--features', 'local']);
    expect(withFeature.status, withFeature.stderr).toBe(0);
    expect(withFeature.stdout).toContain('acme.demo: dropping the windows-x86_64 executable built with the default features, not --features local');
    expect(Object.keys(manifest().executable)).toEqual(['linux-x86_64']);
    expect(build(['--target', WINDOWS, '--features', 'local']).status).toBe(0);
    expect(Object.keys(manifest().executable)).toEqual(['linux-x86_64', 'windows-x86_64']);
    const withDefaults = build(['--target', LINUX]);
    expect(withDefaults.status, withDefaults.stderr).toBe(0);
    expect(withDefaults.stdout).toContain('dropping the windows-x86_64 executable built with --features local, not the default features');
    expect(Object.keys(manifest().executable)).toEqual(['linux-x86_64']);
  });

  it('keeps no program that --targets named but this folder did not build with the features given', () => {
    expect(build(['--target', WINDOWS]).status).toBe(0);
    // The release run names Windows's program too, which is still the one built with the default features.
    const release = build(['--target', LINUX, '--features', 'local', '--targets', 'linux-x86_64,windows-x86_64']);
    expect(release.status, release.stderr).toBe(0);
    expect(Object.keys(manifest().executable)).toEqual(['linux-x86_64', 'windows-x86_64']);
    const local = build(['--target', LINUX, '--features', 'local']);
    expect(local.status, local.stderr).toBe(0);
    expect(local.stdout).toContain('dropping the windows-x86_64 executable built with features this folder has no record of, not --features local');
    expect(Object.keys(manifest().executable)).toEqual(['linux-x86_64']);
  });

  it('builds the binary cargoBin names, checking the version of cargoPackage, and names the download after it', () => {
    writePluginJson({ cargoPackage: 'acme-demo', cargoBin: 'celesta-plugin-demo', licenses: ['LICENSE-MIT'] });
    const args = ['--target', LINUX, '--targets', 'linux-x86_64,windows-x86_64', '--download', 'dist/release'];
    const result = build(args);
    expect(result.status, result.stderr).toBe(0);
    const cargoArgs = cargoRun().args;
    // The package picks the binary, so another workspace member's binary of that name is never the one built.
    expect(cargoArgs.slice(cargoArgs.indexOf('--package'), cargoArgs.indexOf('--package') + 4)).toEqual([
      '--package',
      'acme-demo',
      '--bin',
      'celesta-plugin-demo',
    ]);
    expect(manifest().executable).toEqual({
      'linux-x86_64': 'bin/linux-x86_64/celesta-plugin-demo',
      'windows-x86_64': 'bin/windows-x86_64/celesta-plugin-demo.exe',
    });
    expect(readFileSync(join(out(), 'bin', 'linux-x86_64', 'celesta-plugin-demo'), 'utf8')).toBe(LINUX);
    // The crates are still those of the package.
    expect(readdirSync(join(out(), 'licenses', 'rust'))).toEqual(['serde-1.0.0']);
    expect(readdirSync(join(plugin, 'dist', 'release'))).toEqual(['celesta-plugin-demo-0.2.0-linux-x86_64.zip']);

    // Back to the package's own binary: the former program goes.
    writePluginJson({ cargoPackage: 'acme-demo', licenses: ['LICENSE-MIT'] });
    expect(build(['--target', LINUX]).status).toBe(0);
    expect(readdirSync(join(out(), 'bin', 'linux-x86_64'))).toEqual(['acme-demo']);
  });

  it("drops the other targets' programs of the binary cargoBin named before", () => {
    writePluginJson({ cargoPackage: 'acme-demo', cargoBin: 'worker-v1', licenses: ['LICENSE-MIT'] });
    expect(build(['--target', WINDOWS]).status).toBe(0);
    expect(build(['--target', LINUX]).status).toBe(0);
    // A run that fails after Cargo leaves the former programs the manifest still names.
    mkdirSync(join(plugin, 'js'));
    writeFileSync(join(plugin, 'js', 'hooks.ts'), 'export default {;\n');
    writePluginJson({ cargoPackage: 'acme-demo', cargoBin: 'worker-v2', hooks: 'js/hooks.ts', licenses: ['LICENSE-MIT'] });
    expect(build(['--target', LINUX]).status).not.toBe(0);
    expect(manifest().executable['windows-x86_64']).toBe('bin/windows-x86_64/worker-v1.exe');
    expect(existsSync(join(out(), 'bin', 'windows-x86_64', 'worker-v1.exe'))).toBe(true);
    expect(existsSync(join(out(), 'bin', 'linux-x86_64', 'worker-v1'))).toBe(true);

    writePluginJson({ cargoPackage: 'acme-demo', cargoBin: 'worker-v2', licenses: ['LICENSE-MIT'] });
    const result = build(['--target', LINUX]);
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain('acme.demo: removing bin/windows-x86_64/worker-v1.exe, which is not the program worker-v2');
    expect(manifest().executable).toEqual({ 'linux-x86_64': 'bin/linux-x86_64/worker-v2' });
    // The former program goes, the rest of its folder stays, and Windows's archive has the new one alone.
    expect(readdirSync(join(out(), 'bin', 'windows-x86_64'))).toEqual([]);
    writeFileSync(join(out(), 'bin', 'windows-x86_64', 'helper.dll'), 'dll\n');
    expect(build(['--target', WINDOWS, '--registry', 'dist/registry']).status).toBe(0);
    expect(
      readZip(join(plugin, 'dist', 'registry', 'acme.demo', 'windows-x86_64.zip'))
        .map(([path]) => path)
        .filter((path) => path.startsWith('bin/')),
    ).toEqual(['bin/windows-x86_64/helper.dll', 'bin/windows-x86_64/worker-v2.exe']);
  });

  // A folder without write permission stands for a program Windows will not let go of; root ignores it.
  it.skipIf(process.platform === 'win32' || process.getuid?.() === 0)('removes a former program a run could not remove in the next run', () => {
    writePluginJson({ cargoPackage: 'acme-demo', cargoBin: 'worker-v1', licenses: ['LICENSE-MIT'] });
    expect(build(['--target', WINDOWS]).status).toBe(0);
    expect(build(['--target', LINUX]).status).toBe(0);
    writePluginJson({ cargoPackage: 'acme-demo', cargoBin: 'worker-v2', licenses: ['LICENSE-MIT'] });
    const windows = join(out(), 'bin', 'windows-x86_64');
    chmodSync(windows, 0o555);
    try {
      expect(build(['--target', LINUX]).status).not.toBe(0);
    } finally {
      chmodSync(windows, 0o755);
    }
    const record = () => JSON.parse(readFileSync(join(out(), '.celesta-plugin-build.json'), 'utf8'));
    expect(record().remove).toEqual(['bin/linux-x86_64/worker-v1', 'bin/windows-x86_64/worker-v1.exe']);
    expect(readdirSync(windows)).toEqual(['worker-v1.exe']);

    const again = build(['--target', LINUX]);
    expect(again.status, again.stderr).toBe(0);
    expect(readdirSync(windows)).toEqual([]);
    expect(record().remove).toBeUndefined();
  });

  it('removes no program of the current binary after a run that failed after Cargo', () => {
    expect(build(['--target', WINDOWS]).status).toBe(0);
    mkdirSync(join(plugin, 'js'));
    writeFileSync(join(plugin, 'js', 'hooks.ts'), 'export default {;\n');
    writePluginJson({ cargoPackage: 'acme-demo', hooks: 'js/hooks.ts', licenses: ['LICENSE-MIT'] });
    expect(build(['--target', WINDOWS]).status).not.toBe(0);
    expect(JSON.parse(readFileSync(join(out(), '.celesta-plugin-build.json'), 'utf8')).remove).toBeUndefined();
    writeFileSync(join(plugin, 'js', 'hooks.ts'), 'export default {};\n');
    const result = build(['--target', LINUX, '--features', 'local']);
    expect(result.status, result.stderr).toBe(0);
    // Dropped from the manifest for its features, Windows's program stays on disk.
    expect(Object.keys(manifest().executable)).toEqual(['linux-x86_64']);
    expect(existsSync(join(out(), 'bin', 'windows-x86_64', 'acme-demo.exe'))).toBe(true);
  });

  it('leaves alone a former program outside bin/<target>/, and still writes the archives', () => {
    mkdirSync(out(), { recursive: true });
    writeFileSync(join(out(), 'worker'), 'old\n');
    writeFileSync(join(out(), 'celesta-plugin.json'), JSON.stringify({ id: 'acme.demo', version: '0.2.0', celesta: range, executable: { 'linux-x86_64': 'worker' } }));
    const result = build(['--target', LINUX, '--download', 'dist/release']);
    expect(result.status, result.stderr).toBe(0);
    expect(existsSync(join(out(), 'worker'))).toBe(true);
    expect(readdirSync(join(plugin, 'dist', 'release'))).toEqual(['acme-demo-0.2.0-linux-x86_64.zip']);
    expect(build(['--target', LINUX, '--download', 'dist/release']).status).toBe(0);
  });

  it('refuses two plugins whose downloads would have one name', () => {
    writePluginJson({ cargoPackage: 'acme-demo', cargoBin: 'worker', licenses: ['LICENSE-MIT'] });
    const other = join(plugin, 'other');
    mkdirSync(other);
    for (const file of ['package.json', 'Cargo.toml', 'LICENSE-MIT', 'metadata', 'build']) {
      writeFileSync(join(other, file), readFileSync(join(plugin, file)));
    }
    writeFileSync(
      join(other, 'plugin.json'),
      JSON.stringify({ id: 'acme.other', version: '0.2.0', celesta: range, cargoPackage: 'acme-demo', cargoBin: 'worker', licenses: ['LICENSE-MIT'] }),
    );
    const result = build(['--target', LINUX, '--download', 'dist/release', '.', 'other']);
    expect(result.status).not.toBe(0);
    expect(result.stderr).toContain('--download would write worker-0.2.0-linux-x86_64.zip, as it does for');
    expect(existsSync(join(plugin, 'dist'))).toBe(false);
    // Built apart, without --download, they are fine.
    expect(build(['--target', LINUX, '.', 'other']).status).toBe(0);
  });

  it('ships the license texts of the npm packages the module and hooks bundle, and keeps them with --skip-js', () => {
    const modules = join(plugin, 'node_modules');
    const npmPackage = (name: string, files: Record<string, string>) => {
      mkdirSync(join(modules, name), { recursive: true });
      writeFileSync(join(modules, name, 'package.json'), JSON.stringify({ name, version: '1.0.0', license: 'MIT', main: 'index.js' }));
      for (const [file, text] of Object.entries(files)) writeFileSync(join(modules, name, file), text);
    };
    npmPackage('left-pad', { 'index.js': 'module.exports = (s) => " " + s;\n', LICENSE: 'left-pad mit\n' });
    npmPackage('@acme/util', { 'index.js': 'module.exports = 1;\n' });
    npmPackage('hook-dep', { 'index.js': 'module.exports = 2;\n', 'LICENSE-MIT': 'hook-dep mit\n' });
    for (const name of ['left-pad', '@acme/util', 'hook-dep']) {
      writeFileSync(join(modules, name, 'index.d.ts'), `declare const value: any;\nexport = value;\n`);
    }
    mkdirSync(join(plugin, 'js'));
    writeFileSync(
      join(plugin, 'js', 'index.ts'),
      "import pad from 'left-pad';\nimport util from '@acme/util';\n\nexport const label: string = pad(String(util));\n",
    );
    writeFileSync(join(plugin, 'js', 'hooks.ts'), "import value from 'hook-dep';\nimport pad from 'left-pad';\n\nexport default { value, pad };\n");
    writePluginJson({ module: 'js/index.ts', hooks: 'js/hooks.ts', licenses: ['LICENSE-MIT'] });
    const result = build(['--registry', 'dist/registry']);
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain('acme.demo: no license file in 1 npm packages, listed in licenses/npm-packages.json: @acme/util 1.0.0');
    const listed = [
      { name: '@acme/util', version: '1.0.0', license: 'MIT', repository: null },
      { name: 'hook-dep', version: '1.0.0', license: 'MIT', repository: null },
      { name: 'left-pad', version: '1.0.0', license: 'MIT', repository: null },
    ];
    expect(JSON.parse(readFileSync(join(out(), 'licenses', 'npm-packages.json'), 'utf8'))).toEqual(listed);
    expect(readZip(join(plugin, 'dist', 'registry', 'acme.demo', 'any.zip')).map(([path]) => path)).toEqual([
      'celesta-plugin.json',
      'js/hooks.mjs',
      'js/index.d.ts',
      'js/index.js',
      'licenses/LICENSE-MIT',
      'licenses/npm-packages.json',
      'licenses/npm/hook-dep-1.0.0/LICENSE-MIT',
      'licenses/npm/left-pad-1.0.0/LICENSE',
    ]);

    const skipped = build(['--skip-js']);
    expect(skipped.status, skipped.stderr).toBe(0);
    expect(JSON.parse(readFileSync(join(out(), 'licenses', 'npm-packages.json'), 'utf8'))).toEqual(listed);
    expect(readdirSync(join(out(), 'licenses')).sort()).toEqual(['LICENSE-MIT', 'npm', 'npm-packages.json']);

    rmSync(join(out(), 'licenses'), { recursive: true });
    const missing = build(['--skip-js']);
    expect(missing.status).toBe(1);
    expect(missing.stderr).toContain(`${join(out(), 'licenses', 'npm-packages.json')} is missing; build ${plugin} once without --skip-js`);
  });

  it("refuses a license file named as the npm packages' licenses are", () => {
    mkdirSync(join(plugin, 'js'));
    writeFileSync(join(plugin, 'js', 'hooks.ts'), 'export default {};\n');
    writeFileSync(join(plugin, 'npm-packages.json'), '[]\n');
    writePluginJson({ hooks: 'js/hooks.ts', licenses: ['npm-packages.json'] });
    const result = build([]);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("the license file npm-packages.json has a name the npm packages' licenses take");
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
      'licenses/npm-packages.json',
    ]);

    writeFileSync(join(plugin, 'js', 'index.ts'), "import { frames } from '@celesta.studio/react';\n\nexport const length: string = frames(2);\n");
    const failed = build([]);
    expect(failed.status).toBe(1);
    expect(failed.stdout).toContain("Type 'number' is not assignable to type 'string'");
  });

  it('resolves bare imports in emitted sibling dependency declarations from ancestor node_modules', () => {
    const react = join(plugin, 'node_modules', '@celesta.studio', 'react');
    mkdirSync(react, { recursive: true });
    writeFileSync(join(react, 'package.json'), JSON.stringify({ name: '@celesta.studio/react', version, types: 'index.d.ts' }));
    writeFileSync(join(react, 'index.d.ts'), 'export interface Clip { duration: number; }\n');

    const dep = join(plugin, 'dep');
    mkdirSync(join(dep, 'js'), { recursive: true });
    writeFileSync(join(dep, 'plugin.json'), JSON.stringify({ id: 'dep', version: '0.1.0', celesta: range, module: 'js/index.ts' }));
    writeFileSync(join(dep, 'js', 'index.ts'), "import type { Clip } from '@celesta.studio/react';\nexport function takeClip(clip: Clip): number { return clip.duration; }\n");

    const app = join(plugin, 'app');
    mkdirSync(join(app, 'js'), { recursive: true });
    writeFileSync(
      join(app, 'plugin.json'),
      JSON.stringify({ id: 'app', version: '0.1.0', celesta: range, module: 'js/index.ts', dependencies: { dep: '>=0.1.0' } }),
    );
    writeFileSync(join(app, 'js', 'index.ts'), "import { takeClip } from '@celesta-plugin/dep';\nexport const n: number = takeClip({ duration: 'wrong' });\n");

    const result = build([app, '--out', join(plugin, 'dist')]);
    expect(result.status).toBe(1);
    expect(result.stdout).toContain('TS2322');
  });
});
