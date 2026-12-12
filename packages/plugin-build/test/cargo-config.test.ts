import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { addedRustflags, type CargoConfig, cargoConfigs, cfgHolds, configuredTarget } from '../src/cargo-config.ts';

const WINDOWS_CFG = new Set(['windows', 'target_os="windows"', 'target_env="msvc"', 'target_arch="x86_64"', 'panic="unwind"']);

describe('cfgHolds', () => {
  it.each([
    ['windows', true],
    ['unix', false],
    ['target_os = "windows"', true],
    ['target_os = "linux"', false],
    ['all(windows, target_env = "msvc")', true],
    ['all(windows, target_env = "gnu")', false],
    ['any(unix, target_arch = "x86_64")', true],
    ['not(unix)', true],
    ['all()', true],
    ['any()', false],
  ])('cfg(%s) holds for x86_64-pc-windows-msvc: %s', (expression, expected) => {
    expect(cfgHolds(expression, WINDOWS_CFG)).toBe(expected);
  });

  it.each(['', 'all(windows', 'windows unix', 'not(windows, unix)', '= "x"'])('refuses cfg(%s)', (expression) => {
    expect(() => cfgHolds(expression, WINDOWS_CFG)).toThrow();
  });
});

describe('cargoConfigs', () => {
  let root: string;
  beforeEach(() => {
    root = realpathSync(mkdtempSync(join(tmpdir(), 'celesta-cargo-config-')));
  });
  afterEach(() => rmSync(root, { recursive: true, force: true }));

  const write = (folder: string, file: string, text: string) => {
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, file), text);
  };

  it("reads $CARGO_HOME's, then each folder's from the farthest to the nearest, config over config.toml", () => {
    write(join(root, 'home'), 'config.toml', 'a = 1\n');
    write(join(root, '.cargo'), 'config.toml', 'b = 1\n');
    write(join(root, 'plugin', '.cargo'), 'config.toml', 'ignored = 1\n');
    write(join(root, 'plugin', '.cargo'), 'config', 'c = 1\n');
    const configs = cargoConfigs(join(root, 'plugin'), { CARGO_HOME: join(root, 'home') });
    expect(configs.map(({ path }) => path).slice(-3)).toEqual([
      join(root, 'home', 'config.toml'),
      join(root, '.cargo', 'config.toml'),
      join(root, 'plugin', '.cargo', 'config'),
    ]);
  });

  it('reads $CARGO_HOME once when it is also a folder\'s .cargo, as that folder\'s', () => {
    write(join(root, '.cargo'), 'config.toml', 'a = 1\n');
    write(join(root, 'plugin', '.cargo'), 'config.toml', 'b = 1\n');
    const configs = cargoConfigs(join(root, 'plugin'), { CARGO_HOME: join(root, '.cargo') });
    expect(configs.map(({ path }) => path).slice(-2)).toEqual([join(root, '.cargo', 'config.toml'), join(root, 'plugin', '.cargo', 'config.toml')]);
  });

  it('takes a relative CARGO_HOME from the folder Cargo runs in', () => {
    write(join(root, 'plugin', 'home'), 'config.toml', 'a = 1\n');
    const configs = cargoConfigs(join(root, 'plugin'), { CARGO_HOME: 'home' });
    expect(configs.map(({ path }) => path)).toContain(join(root, 'plugin', 'home', 'config.toml'));
  });

  it('reads the files a file includes before it, later ones winning, relative to it', () => {
    write(join(root, 'plugin', '.cargo'), 'config.toml', 'include = ["a.toml", { path = "shared/b.toml" }, { path = "gone.toml", optional = true }]\n');
    write(join(root, 'plugin', '.cargo'), 'a.toml', 'include = ["inner.toml"]\n');
    write(join(root, 'plugin', '.cargo'), 'inner.toml', '[build]\ntarget = "inner"\n');
    write(join(root, 'plugin', '.cargo', 'shared'), 'b.toml', '[build]\ntarget = "b"\n');
    const configs = cargoConfigs(join(root, 'plugin'), { CARGO_HOME: join(root, 'home') });
    const folder = join(root, 'plugin', '.cargo');
    expect(configs.map(({ path }) => path)).toEqual([
      join(folder, 'inner.toml'),
      join(folder, 'a.toml'),
      join(folder, 'shared', 'b.toml'),
      join(folder, 'config.toml'),
    ]);
    expect(configs.at(-1)!.table).toEqual({});
    expect(configuredTarget(configs)).toBe('b');
  });

  it('refuses a missing include and one that includes itself', () => {
    write(join(root, 'plugin', '.cargo'), 'config.toml', 'include = ["gone.toml"]\n');
    expect(() => cargoConfigs(join(root, 'plugin'), { CARGO_HOME: join(root, 'home') })).toThrow('gone.toml, which is not there');
    write(join(root, 'plugin', '.cargo'), 'config.toml', 'include = ["config.toml"]\n');
    expect(() => cargoConfigs(join(root, 'plugin'), { CARGO_HOME: join(root, 'home') })).toThrow('includes itself');
  });

  it('names the file Cargo cannot read', () => {
    write(join(root, 'plugin', '.cargo'), 'config.toml', 'build = [\n');
    expect(() => cargoConfigs(join(root, 'plugin'), { CARGO_HOME: join(root, 'home') })).toThrow(join(root, 'plugin', '.cargo', 'config.toml'));
  });
});

const config = (path: string, table: Record<string, unknown>): CargoConfig => ({ path, table });

describe('configuredTarget', () => {
  it('merges build.target as Cargo does: a string replaces, lists join', () => {
    expect(configuredTarget([config('far', { build: { target: 'a' } }), config('near', { build: { target: 'b' } })])).toBe('b');
    expect(configuredTarget([config('far', { build: { target: ['a'] } }), config('near', { build: { target: ['a'] } })])).toBe('a');
    expect(configuredTarget([config('none', { build: {} })])).toBeUndefined();
  });

  it('refuses several targets, also from several files, and a target specification', () => {
    expect(() => configuredTarget([config('c', { build: { target: ['a', 'b'] } })])).toThrow('c: build.target names');
    expect(() => configuredTarget([config('far', { build: { target: ['a'] } }), config('near', { build: { target: ['b'] } })])).toThrow(
      'far, near: build.target names ["a","b"]',
    );
    expect(() => configuredTarget([config('c', { build: { target: 'my.json' } })])).toThrow('target specification');
  });
});

describe('addedRustflags', () => {
  const flags = ['-C', 'target-feature=+crt-static'];
  const triple = 'x86_64-pc-windows-msvc';
  const cfg = () => WINDOWS_CFG;

  it('asks for the cfg values only when a cfg table gives rustflags', () => {
    let asked = false;
    addedRustflags([config('c', { build: { rustflags: ['x'] } })], triple, flags, {
      env: {},
      cfg: () => {
        asked = true;
        return WINDOWS_CFG;
      },
    });
    expect(asked).toBe(false);
  });

  it("gives the nearest string again, since Cargo lets the command line's replace it", () => {
    const configs = [config('far', { build: { rustflags: '--cfg far' } }), config('near', { build: { rustflags: '--cfg near' } })];
    expect(addedRustflags(configs, triple, flags, { env: {}, cfg })).toEqual([
      '--config',
      'build.rustflags="--cfg near -C target-feature=+crt-static"',
    ]);
  });

  it('quotes a triple that is not a bare TOML key', () => {
    const configs = [config('c', { target: { 'a.b': { rustflags: ['x'] } } })];
    expect(addedRustflags(configs, 'a.b', flags, { env: {}, cfg })).toEqual(['--config', 'target."a.b".rustflags=["-C","target-feature=+crt-static"]']);
  });
});
