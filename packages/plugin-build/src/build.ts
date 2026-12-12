// Builds plugins into plugin directories Celesta loads: for each, its
// manifest (celesta-plugin.json), its process when it has one, the component
// module entries import as `@celesta-plugin/<id>` and that module's
// declarations (js/index.d.ts and the files it imports from) when it has
// one, its hooks module and ambient declarations, the license files it
// lists, under licenses/, and the Agent Skill folders it lists, under
// skills/. Each plugin's plugin.json says what it has (see manifest.ts).
//
// Two callers share it. Celesta's own scripts/plugins/build.mts builds the
// repository's plugins against the Celesta it belongs to: the manifest's
// `celesta` range comes from that Celesta's version, and modules are checked
// against its runtime's project types. The npm package's command
// (cli.ts) builds a plugin kept anywhere: plugin.json gives the range, which
// must include the package's own version (Celesta's), and modules are
// checked against the `@celesta.studio/*` packages the plugin installs. That
// command also collects the license texts of the crates its program is
// built from, links the program to the C runtime statically on Windows, and
// can write the ZIPs the registry takes and a download.
import { spawnSync } from 'node:child_process';
import type { SpawnSyncOptions } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { basename, delimiter, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';

import type { BuildOptions as EsbuildOptions } from 'esbuild';

import { cargoMetadata } from './cargo.ts';
import { licenseFiles } from './licenses.ts';
import {
  ambientTypesFolder,
  builtAmbientTypes,
  buildsOn,
  checkDependencies,
  checkPluginSource,
  pluginManifest,
  pluginVersion,
} from './manifest.ts';
import type { Built, PluginManifest, PluginSource } from './manifest.ts';
import { rustCfg, rustPlatform, rustTriple } from './platform.ts';
import { checkCelestaRange } from './range.ts';
import { cargoGraph, shippedPackages, writeRustLicenses } from './rust-licenses.ts';
import { isOsJunkName, SKILL_MARKER, skillFolders } from './skills.ts';

/** What the build runs TypeScript and esbuild with. */
export interface Tools {
  /** The path of `typescript/bin/tsc`, found when a module is first checked. */
  tsc: () => string;
  /** esbuild's module. */
  esbuild: () => Promise<{ build: (options: EsbuildOptions) => Promise<unknown> }>;
  /** Where a hooks module's `@celesta.studio/plugin-kit` resolves to; by default, from the hooks module. */
  pluginKit?: () => string;
}

/**
 * Where a plugin's `celesta` range comes from: the Celesta the build
 * belongs to (`range`, with `followers`, the ids of the plugins that may
 * give `"workspace"` for one another), or plugin.json, which must then
 * include each of `versions` (such as the package's own) and the
 * `celesta-plugin` crate in the plugin's Cargo.lock.
 */
export type CelestaRange =
  | { kind: 'workspace'; range: string; followers: ReadonlySet<string> }
  | { kind: 'plugin'; versions: Record<string, string> };

/** What a first-party build does around Cargo (the FFmpeg plugins' environment and checks). */
export interface CargoHooks {
  /** The environment Cargo builds `cargoPackage` in. */
  environment?: (cargoPackage: string) => NodeJS.ProcessEnv;
  /** Runs before Cargo, for the plugin in `source`; may throw to refuse it. */
  beforeBuild?: (cargoPackage: string, source: string) => void;
  /** Runs once the program is at `built`. */
  afterBuild?: (cargoPackage: string, built: string, source: string) => void;
}

export interface BuildOptions {
  /** The plugins' folders, each holding a plugin.json. */
  directories: string[];
  /** Where each plugin goes, as <out>/<id>; by default the dist/ folder beside each plugin's folder. */
  out?: string;
  /**
   * The Rust target to build for; by default the one the plugin's Cargo
   * configuration names with {@link BuildOptions.cargoConfig}, or else the
   * host's.
   */
  target?: string;
  /** Reuse the JavaScript an earlier run built for the same range. */
  skipJs?: boolean;
  celesta: CelestaRange;
  /**
   * The project TypeScript support's tsconfig.json modules are checked
   * against (Celesta's runtime's, which maps `react` and `@celesta.studio/*`),
   * with what to say when it is missing; without it, those imports resolve
   * from the packages the plugin installs.
   */
  projectTypes?: { tsconfig: string; missing: string };
  tools: Tools;
  /** Packages a module imports that are bundled into it rather than left to Celesta. */
  bundled?: ReadonlySet<string>;
  cargo?: CargoHooks;
  /** Copy the license texts of the crates the program is built from into licenses/rust/. */
  rustLicenses?: boolean;
  /**
   * Link Windows (MSVC) programs to the C runtime statically, so they need
   * no Visual C++ runtime DLLs: `-C target-feature=+crt-static`, added to the
   * rustflags the environment or the plugin's Cargo configuration gives.
   */
  crtStatic?: boolean;
  /** Build for the target the plugin's Cargo configuration names (`build.target`) when no target is given. */
  cargoConfig?: boolean;
  /**
   * Every `<os>-<arch>` the plugin is released for: the manifest names each
   * one's program, so every target's archive carries the same manifest.
   * Without it, the manifest names this target's program and those an
   * earlier run left in the plugin directory.
   */
  targets?: string[];
  /** Write the registry's archive here, as <registry>/<id>/<target>.zip. */
  registry?: string;
  /** Write a download here, as <download>/<cargoPackage or id>-<version>-<target>.zip. */
  download?: string;
}

/** A failure the caller reports as its message alone. */
export class BuildError extends Error {}

function fail(message: string): never {
  throw new BuildError(message);
}

/** Runs `command`, its output shown; a failure is a {@link BuildError} naming the exit code or signal. */
export function run(command: string, args: string[], options: SpawnSyncOptions = {}): void {
  const line = `${command} ${args.join(' ')}`;
  console.log(`> ${line}`);
  const result = spawnSync(command, args, { stdio: 'inherit', ...options });
  if (result.error) fail(`${line} failed: ${result.error.message}`);
  if (result.status !== 0) {
    fail(`${line} failed (${result.status === null ? `signal ${result.signal}` : `exit code ${result.status}`})`);
  }
}

function orFail<T>(step: () => T): T {
  try {
    return step();
  } catch (error) {
    if (error instanceof BuildError) throw error;
    fail(error instanceof Error ? error.message : String(error));
  }
}

/** The JSON in the file at `path`; a failure names the file. */
function readJson(path: string): any {
  return orFail(() => {
    try {
      return JSON.parse(readFileSync(path, 'utf8'));
    } catch (error) {
      throw new Error(`${path}: ${error instanceof Error ? error.message : String(error)}`);
    }
  });
}

/**
 * The compiler options a plugin's TypeScript is checked with when no
 * project TypeScript support is given: those of the support Celesta stages
 * for projects, without its mappings, so imports resolve from the packages
 * the plugin installs.
 */
export const COMPILER_OPTIONS = {
  target: 'ES2022',
  lib: ['ES2022'],
  module: 'ESNext',
  moduleResolution: 'Bundler',
  jsx: 'react-jsx',
  strict: true,
  noEmit: true,
  isolatedModules: true,
  allowImportingTsExtensions: true,
  resolveJsonModule: true,
  skipLibCheck: true,
} as const;

/** The `node_modules/@types` folders TypeScript would look in from `folder`: its own and each ancestor's. */
function typeRoots(folder: string): string[] {
  const roots: string[] = [];
  for (let current = folder; ; current = dirname(current)) {
    const types = join(current, 'node_modules', '@types');
    if (existsSync(types)) roots.push(types);
    if (dirname(current) === current) return roots;
  }
}

/** `path` with symbolic links resolved: those of its nearest existing ancestor when it does not exist. */
function realPath(path: string): string {
  // The native call gives the folder's own letter case, so a path written in
  // another case still compares equal on a case-insensitive disk.
  if (existsSync(path)) return realpathSync.native(path);
  const parent = dirname(path);
  return parent === path ? path : join(realPath(parent), basename(path));
}

/** Whether `path` is `folder` or inside it. */
function isWithin(path: string, folder: string): boolean {
  const inside = relative(folder, path);
  return inside === '' || (inside !== '..' && !inside.startsWith(`..${sep}`) && !isAbsolute(inside));
}

/** The version of each `celesta-plugin` package a Cargo.lock holds. */
export function lockedVersions(cargoLock: string, name: string): string[] {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const pattern = new RegExp(`^name = "${escaped}"\\nversion = "([^"]+)"$`, 'gm');
  return [...cargoLock.replace(/\r\n/g, '\n').matchAll(pattern)].map((match) => match[1]!);
}

/** Where a target's program sits in the plugin directory. */
export function programPath(target: string, cargoPackage: string): string {
  return `bin/${target}/${cargoPackage}${target.startsWith('windows-') ? '.exe' : ''}`;
}

/** A dependency whose declarations a module is checked against. */
interface Dependency {
  id: string;
  /** Its module's entry, for a plugin folder whose declarations are emitted first. */
  entry?: string;
  /** Its declarations, for a plugin directory already built. */
  types?: string;
}

/** Builds the plugins `options` names; throws a {@link BuildError} on a failure. */
export async function buildPlugins(options: BuildOptions): Promise<void> {
  const { celesta, tools } = options;
  const skipJs = options.skipJs ?? false;
  const followers = celesta.kind === 'workspace' ? celesta.followers : new Set<string>();
  const targets = options.targets;
  // Read only when asked for: the repository's own builds run before its
  // packages are installed, and this needs smol-toml.
  const cargoConfig = options.cargoConfig || options.crtStatic ? await import('./cargo-config.ts') : undefined;
  /** The Cargo configuration Cargo reads in `cwd`, with includes when that Cargo reads them. */
  const configs = (cwd: string, env: NodeJS.ProcessEnv) => {
    const version = spawnSync(process.env.CARGO ?? 'cargo', ['--version'], { cwd, env, encoding: 'utf8' }).stdout ?? '';
    return cargoConfig!.cargoConfigs(cwd, env, { include: cargoConfig!.readsIncludes(version) });
  };
  if (targets !== undefined) {
    for (const target of targets) {
      if (!/^[a-z0-9_]+-[a-z0-9_]+$/.test(target)) fail(`--targets: ${JSON.stringify(target)} is not <os>-<arch>, such as macos-aarch64`);
    }
  }

  /**
   * The plugin folder `<folder>/<id>`, or else the plugin directory with that
   * id in a folder on CELESTA_PLUGIN_PATH, with the ids it depends on in turn.
   *
   * @param from The plugin.json or manifest that names it, for errors.
   */
  function findDependency(id: string, folder: string, from: string): Dependency & { dependencies: string[] } {
    const found = (manifest: { roles?: string[]; dependencies?: object }, dependency: Dependency) => {
      if (manifest.roles?.includes('media')) {
        throw new Error(`${from}: the dependency ${id} is a media plugin, which no plugin can depend on`);
      }
      return { ...dependency, dependencies: Object.keys(manifest.dependencies ?? {}) };
    };
    const beside = join(folder, id);
    const sourcePath = join(beside, 'plugin.json');
    if (existsSync(sourcePath)) {
      const source: PluginSource = readJson(sourcePath);
      if (source.id === id) {
        checkPluginSource(source, sourcePath);
        checkDependencies(source, sourcePath, followers);
        return found(source, { id, entry: source.module === undefined ? undefined : join(beside, source.module) });
      }
    }
    const pluginPath = process.env.CELESTA_PLUGIN_PATH ?? '';
    const folders = pluginPath.split(delimiter).filter((entry) => entry !== '');
    for (const entry of folders) {
      const directories = existsSync(entry) ? readdirSync(entry, { withFileTypes: true }) : [];
      for (const directory of directories.filter((each) => each.isDirectory())) {
        const manifestPath = join(resolve(entry), directory.name, 'celesta-plugin.json');
        if (!existsSync(manifestPath)) continue;
        const manifest: Partial<PluginManifest> = readJson(manifestPath);
        if (manifest.id !== id) continue;
        const types = manifest.types === undefined ? undefined : join(dirname(manifestPath), manifest.types);
        return found(manifest, { id, types });
      }
    }
    throw new Error(
      `${from}: the dependency ${id} is neither a plugin folder at ${beside} ` +
        `nor a plugin directory in a folder on CELESTA_PLUGIN_PATH (${folders.length > 0 ? folders.join(delimiter) : 'not set'})`,
    );
  }

  /**
   * The dependencies of `plugin` (in the folder `source`), and theirs in
   * turn, each after those it depends on, so their declarations are emitted in
   * that order.
   */
  function dependencyDeclarations(source: string, plugin: PluginSource, sourcePath: string): Dependency[] {
    const order: Dependency[] = [];
    const visiting = new Set([plugin.id]);
    const done = new Set<string>();
    const visit = (id: string, from: string) => {
      if (done.has(id)) return;
      if (visiting.has(id)) throw new Error(`${from}: the dependency ${id} depends, in the end, on the plugin that depends on it`);
      visiting.add(id);
      const { dependencies, ...dependency } = findDependency(id, dirname(source), from);
      for (const next of dependencies) visit(next, `${from} (through ${id})`);
      visiting.delete(id);
      done.add(id);
      order.push(dependency);
    };
    for (const id of Object.keys(plugin.dependencies ?? {})) visit(id, sourcePath);
    return order;
  }

  /** The `celesta` range of `plugin`, checked; with `cargoLock` the Cargo.lock its program builds with. */
  function rangeOf(plugin: PluginSource, sourcePath: string, cargoLock?: string): string {
    if (celesta.kind === 'workspace') {
      if (plugin.celesta !== undefined) {
        fail(`${sourcePath}: celesta is written by the build, from the Celesta it builds with (${celesta.range}); leave it out of plugin.json`);
      }
      return celesta.range;
    }
    if (plugin.celesta === undefined) {
      fail(`${sourcePath}: celesta is required: the Celesta versions the plugin works with, as a Cargo version requirement such as ">=0.11.0, <0.12.0"`);
    }
    const versions: [string, string][] = Object.entries(celesta.versions);
    if (cargoLock !== undefined && existsSync(cargoLock)) {
      // Each version it holds: a workspace can lock several.
      for (const version of lockedVersions(readFileSync(cargoLock, 'utf8'), 'celesta-plugin')) {
        versions.push([`the celesta-plugin crate in ${cargoLock}`, version]);
      }
    }
    orFail(() => checkCelestaRange(plugin.celesta!, versions, sourcePath));
    return plugin.celesta;
  }

  // Every plugin.json, checked before anything is built, and with --skip-js the
  // module an earlier run built for the same range.
  const plugins = options.directories.flatMap((directory) => {
    const source = resolve(directory);
    const sourcePath = join(source, 'plugin.json');
    const plugin: PluginSource = readJson(sourcePath);
    orFail(() => checkPluginSource(plugin, sourcePath));
    orFail(() => checkDependencies(plugin, sourcePath, followers));
    // Only a plugin with a program or a list of systems asks rustc for the
    // platform, so one with only JavaScript builds without Rust.
    const rust = plugin.cargoPackage !== undefined || plugin.os !== undefined;
    const given =
      options.target ??
      (rust && options.cargoConfig ? orFail(() => cargoConfig!.configuredTarget(configs(source, process.env))) : undefined);
    // Cargo's name for the host's target, which rustc does not know: the host's triple, named, builds where Cargo puts it.
    const target = rust && given === 'host-tuple' ? orFail(() => rustTriple({ cwd: source })) : given;
    const platform = rust ? orFail(() => rustPlatform({ target, cwd: source })) : undefined;
    if (platform !== undefined && !buildsOn(plugin, platform.os)) {
      console.log(`${plugin.id}: skipped, it is built for ${plugin.os?.join(', ')} only`);
      return [];
    }
    orFail(() => pluginVersion({ version: plugin.version }, undefined, sourcePath));
    // The Cargo workspace, read first when plugin.json gives the range, to check its Cargo.lock.
    const cargo =
      plugin.cargoPackage !== undefined && celesta.kind === 'plugin'
        ? orFail(() => cargoMetadata(join(source, 'Cargo.toml'), { cwd: source }))
        : undefined;
    const range = rangeOf(plugin, sourcePath, cargo === undefined ? undefined : join(cargo.workspaceRoot, 'Cargo.lock'));
    const releaseTargets =
      targets === undefined || plugin.cargoPackage === undefined
        ? undefined
        : targets.filter((target) => buildsOn(plugin, target.split('-')[0]!));
    const here = platform === undefined ? 'any' : `${platform.os}-${platform.arch}`;
    if (releaseTargets !== undefined && !releaseTargets.includes(here)) {
      fail(`${sourcePath}: --targets (${targets!.join(', ')}) leaves out ${here}, which this run builds`);
    }
    const licenses = orFail(() => licenseFiles(source, plugin, sourcePath));
    if (options.rustLicenses && plugin.cargoPackage !== undefined) {
      const taken = licenses.find(({ name }) => ['rust', 'rust-packages.json'].includes(name.toLowerCase()));
      if (taken !== undefined) fail(`${sourcePath}: the license file ${taken.name} has a name the crates' licenses take`);
    }
    const skills = orFail(() => skillFolders(source, plugin, sourcePath));
    const out = join(options.out === undefined ? join(dirname(source), 'dist') : resolve(options.out), plugin.id);
    // The build replaces folders of <out> (js/, licenses/, skills/, types/), so it must not be the plugin's folder or hold it.
    if (isWithin(realPath(source), realPath(out))) {
      fail(`${sourcePath}: the output ${out} is, or holds, the plugin's folder, whose files the build would replace; pass another --out`);
    }
    // An archive written into the plugin directory would be in the plugin Celesta loads, and in the next run's archives.
    for (const [option, folder] of [
      ['--registry', options.registry === undefined ? undefined : join(resolve(options.registry), plugin.id)],
      ['--download', options.download === undefined ? undefined : resolve(options.download)],
    ] as const) {
      if (folder !== undefined && isWithin(realPath(folder), realPath(out))) {
        fail(`${sourcePath}: ${option} writes into the plugin directory ${out}; pass a folder outside it`);
      }
    }
    // Each run replaces <out>/skills, so it must not hold, or be held by, a skill it copies from.
    const outSkills = realPath(join(out, 'skills'));
    for (const { from } of skills) {
      const skill = realPath(from);
      if (isWithin(skill, outSkills) || isWithin(outSkills, skill)) {
        fail(`${sourcePath}: the output ${join(out, 'skills')} overlaps the skill ${from}; pass another --out`);
      }
    }
    // Each run replaces <out>/types, so it must not hold, or be held by, the ambient declarations it copies.
    if (plugin.ambientTypes !== undefined) {
      const folder = join(source, ambientTypesFolder(plugin.ambientTypes));
      const outTypes = realPath(join(out, 'types'));
      if (isWithin(realPath(folder), outTypes) || isWithin(outTypes, realPath(folder))) {
        fail(`${sourcePath}: the output ${join(out, 'types')} overlaps the ambientTypes folder ${folder}; pass another --out`);
      }
    }
    const manifestPath = join(out, 'celesta-plugin.json');
    const previous: Partial<PluginManifest> = existsSync(manifestPath) ? readJson(manifestPath) : {};
    // What --skip-js reuses from an earlier run: the module, the hooks and the ambient declarations.
    const reused = [
      ...(plugin.module !== undefined ? ['js/index.js', 'js/index.d.ts'] : []),
      ...(plugin.hooks !== undefined ? ['js/hooks.mjs'] : []),
      ...(plugin.ambientTypes !== undefined ? [builtAmbientTypes(plugin.ambientTypes)] : []),
    ];
    if (skipJs && reused.length > 0) {
      for (const file of reused) {
        const built = join(out, ...file.split('/'));
        if (!existsSync(built)) fail(`${built} is missing; build ${source} once without --skip-js`);
      }
      // JavaScript built against another Celesta must not get this one's range.
      if (previous.celesta !== range) {
        fail(
          `${join(out, 'js')} was built for Celesta ${previous.celesta ?? '(no range)'}, not ${range}; build ${source} once without --skip-js`,
        );
      }
    }
    const buildsModule = !skipJs && plugin.module !== undefined;
    const dependencies = buildsModule ? orFail(() => dependencyDeclarations(source, plugin, sourcePath)) : [];
    return [{ source, sourcePath, plugin, target, range, here, releaseTargets, licenses, skills, out, manifestPath, previous, dependencies }];
  });

  const projectTypes = options.projectTypes;
  const buildsModules =
    !skipJs &&
    plugins.some(({ plugin }) => plugin.module !== undefined || plugin.hooks !== undefined || plugin.ambientTypes !== undefined);
  if (buildsModules && projectTypes !== undefined && !existsSync(projectTypes.tsconfig)) fail(projectTypes.missing);
  const bundled = options.bundled ?? new Set<string>();

  /**
   * The program: built with Cargo in the workspace the plugin's Cargo.toml
   * belongs to and copied under bin/<os>-<arch>/. Cargo runs in the plugin's
   * folder, so it reads the same configuration (`.cargo/config.toml`)
   * wherever the build is started.
   *
   * @param source The plugin's folder.
   * @param out The plugin directory.
   * @param targetDirectory Where that workspace builds, as Cargo says.
   */
  function buildExecutable(
    source: string,
    out: string,
    cargoPackage: string,
    targetDirectory: string,
    target: string | undefined,
  ): Record<string, string> {
    const { os, arch } = orFail(() => rustPlatform({ target, cwd: source }));
    orFail(() => options.cargo?.beforeBuild?.(cargoPackage, source));
    const binary = os === 'windows' ? `${cargoPackage}.exe` : cargoPackage;
    const cargo = process.env.CARGO ?? 'cargo';
    const manifest = join(source, 'Cargo.toml');
    const args = ['build', '--release', '--locked', '--manifest-path', manifest, '--bin', cargoPackage];
    if (target) args.push('--target', target);
    const env = { ...(options.cargo?.environment?.(cargoPackage) ?? process.env) };
    if (options.crtStatic) {
      const triple = orFail(() => rustTriple({ target, cwd: source }));
      if (triple.endsWith('-windows-msvc')) {
        // Added to the flags the environment gives, which win over Cargo's
        // configuration; otherwise to the rustflags the configuration gives
        // (the target's, or else build.rustflags), as cargo-config.ts says.
        const flag = ['-C', 'target-feature=+crt-static'];
        if (env.CARGO_ENCODED_RUSTFLAGS !== undefined) {
          env.CARGO_ENCODED_RUSTFLAGS = [...env.CARGO_ENCODED_RUSTFLAGS.split('\x1f').filter(Boolean), ...flag].join('\x1f');
        } else if (env.RUSTFLAGS !== undefined) {
          env.RUSTFLAGS = `${env.RUSTFLAGS} ${flag.join(' ')}`.trim();
        } else {
          const read = orFail(() => configs(source, env));
          args.push(
            ...orFail(() => cargoConfig!.addedRustflags(read, triple, flag, { env, cfg: () => rustCfg({ target: triple, cwd: source, flags: flag }) })),
          );
        }
      }
    }
    run(cargo, args, { cwd: source, env });
    const built = join(targetDirectory, ...(target ? [target] : []), 'release', binary);
    if (!existsSync(built)) fail(`${built} was not built`);
    orFail(() => options.cargo?.afterBuild?.(cargoPackage, built, source));
    mkdirSync(join(out, 'bin', `${os}-${arch}`), { recursive: true });
    copyFileSync(built, join(out, 'bin', `${os}-${arch}`, binary));
    return { [`${os}-${arch}`]: `bin/${os}-${arch}/${binary}` };
  }

  /**
   * The tsconfig.json written for checking `files` of the plugin in `source`:
   * one extending the project TypeScript support, or one with
   * {@link COMPILER_OPTIONS} that finds `@types` from the plugin's folder.
   */
  function tsconfig(source: string, compilerOptions: object, files: string[]): object {
    if (projectTypes !== undefined) return { extends: projectTypes.tsconfig, compilerOptions, files };
    return { compilerOptions: { ...COMPILER_OPTIONS, typeRoots: typeRoots(source), ...compilerOptions }, files };
  }

  /**
   * Emits the declarations of the module `entry` into `outDir`, checked
   * against the runtime's: with a tsconfig (at `config`). `paths` maps more
   * imports (`@celesta-plugin/<id>`) to declarations; given any with the
   * project TypeScript support, the support's own mappings are repeated with
   * them, since a tsconfig's `paths` replaces those of the one it extends.
   */
  function emitDeclarations(source: string, entry: string, outDir: string, config: string, paths: Record<string, string[]>): void {
    let mapped = {};
    if (Object.keys(paths).length > 0) {
      let own: Record<string, string[]> = {};
      if (projectTypes !== undefined) {
        // The support's mappings are relative to its folder, which has no baseUrl.
        const folder = dirname(projectTypes.tsconfig);
        const given: Record<string, string[]> = readJson(projectTypes.tsconfig).compilerOptions?.paths ?? {};
        own = Object.fromEntries(Object.entries(given).map(([name, targets]) => [name, targets.map((target) => resolve(folder, target))]));
      }
      mapped = { paths: { ...own, ...paths } };
    }
    mkdirSync(dirname(config), { recursive: true });
    writeFileSync(
      config,
      JSON.stringify(
        tsconfig(
          source,
          { noEmit: false, declaration: true, emitDeclarationOnly: true, rootDir: dirname(entry), outDir, ...mapped },
          [entry],
        ),
      ),
    );
    run(process.execPath, [tools.tsc(), '-p', config]);
    if (!existsSync(join(outDir, 'index.d.ts'))) fail(`${entry} gave no index.d.ts; name the module's entry index.ts`);
  }

  /**
   * The module as one ES module, and its declarations, under js/.
   *
   * @param source The plugin's folder.
   * @param out The plugin directory.
   * @param module The module's entry, relative to `source`.
   * @param dependencies What its imports of other plugins' modules are checked against, each after those it depends on.
   */
  async function buildModule(source: string, out: string, module: string, dependencies: Dependency[]): Promise<void> {
    const entry = join(source, module);
    // Each dependency's declarations: emitted from its plugin folder under
    // .dependencies/<id>, or those of its plugin directory.
    const emitted = join(out, '.dependencies');
    rmSync(emitted, { recursive: true, force: true });
    const paths: Record<string, string[]> = {};
    for (const { id, entry: dependencyEntry, types } of dependencies) {
      let declarations = types;
      if (dependencyEntry !== undefined) {
        emitDeclarations(dirname(dependencyEntry), dependencyEntry, join(emitted, id), join(emitted, `${id}.tsconfig.json`), paths);
        declarations = join(emitted, id, 'index.d.ts');
      }
      if (declarations !== undefined) paths[`@celesta-plugin/${id}`] = [declarations];
    }
    const types = join(out, '.types');
    rmSync(types, { recursive: true, force: true });
    emitDeclarations(source, entry, join(types, 'out'), join(types, 'tsconfig.json'), paths);
    // Every declaration file, in the layout of the module's sources: a module
    // of several files has an index.d.ts that re-exports from the others.
    rmSync(join(out, 'js'), { recursive: true, force: true });
    cpSync(join(types, 'out'), join(out, 'js'), { recursive: true });
    rmSync(types, { recursive: true, force: true });
    rmSync(emitted, { recursive: true, force: true });

    // `react`, `@celesta.studio/*`, other plugins' modules (`@celesta-plugin/*`),
    // and Node's modules stay imports: the CLI points them at its own runtime,
    // and at the dependencies' modules, when it bundles the module into an entry.
    // The packages in `bundled` are bundled instead (Celesta's first-party
    // plugins are made from `@celesta.studio/voicevox` and its like, which the
    // runtime serves only for entries written before they moved). A package
    // named after its plugin (`@celesta-plugin/code`) is that plugin's module,
    // so importing it stays an import even when it is in `bundled`.
    await (
      await tools.esbuild()
    ).build({
      entryPoints: [entry],
      outfile: join(out, 'js', 'index.js'),
      bundle: true,
      format: 'esm',
      platform: 'node',
      plugins: [
        {
          name: 'runtime-imports',
          setup(build) {
            build.onResolve({ filter: /^(react(\/.*)?|@celesta\.studio\/.+|@celesta-plugin\/.+)$/ }, ({ path }) =>
              !path.startsWith('@celesta-plugin/') && bundled.has(path.split('/').slice(0, 2).join('/'))
                ? undefined
                : { path, external: true },
            );
          },
        },
      ],
      logLevel: 'warning',
    });
  }

  /**
   * Type-checks `files` of the plugin in `source`, with a tsconfig written
   * under `scratch`, which is removed afterwards. `compilerOptions` are added
   * to the base ones.
   */
  function typeCheck(source: string, files: string[], scratch: string, compilerOptions: object = {}): void {
    rmSync(scratch, { recursive: true, force: true });
    mkdirSync(scratch, { recursive: true });
    const config = join(scratch, 'tsconfig.json');
    writeFileSync(config, JSON.stringify(tsconfig(source, compilerOptions, files)));
    try {
      run(process.execPath, [tools.tsc(), '-p', config]);
    } finally {
      rmSync(scratch, { recursive: true, force: true });
    }
  }

  /**
   * The hooks module as one ES module, js/hooks.mjs, which Celesta imports
   * from the plugin directory: everything but Node's built-in modules is
   * bundled in, `@celesta.studio/plugin-kit` included.
   *
   * @param source The plugin's folder.
   * @param out The plugin directory.
   * @param hooks The hooks module's entry, relative to `source`.
   */
  async function buildHooks(source: string, out: string, hooks: string): Promise<void> {
    const entry = join(source, hooks);
    typeCheck(source, [entry], join(out, '.hooks-check'));
    const pluginKit = tools.pluginKit?.();
    await (
      await tools.esbuild()
    ).build({
      entryPoints: [entry],
      outfile: join(out, 'js', 'hooks.mjs'),
      bundle: true,
      format: 'esm',
      platform: 'node',
      // A CommonJS dependency bundled in uses `require`, `__filename` and
      // `__dirname`, which an ES module does not have: give it Node's
      // `require` (or it fails with "Dynamic require") and this module's file
      // and folder. The dependency's own are gone once it is bundled, so one
      // that reads files beside itself still cannot find them.
      banner: {
        js: [
          "import { createRequire as __celestaCreateRequire } from 'node:module';",
          "import { dirname as __celestaDirname } from 'node:path';",
          "import { fileURLToPath as __celestaFileURLToPath } from 'node:url';",
          'const require = __celestaCreateRequire(import.meta.url);',
          'const __filename = __celestaFileURLToPath(import.meta.url);',
          'const __dirname = __celestaDirname(__filename);',
        ].join(' '),
      },
      plugins:
        pluginKit === undefined
          ? []
          : [
              {
                name: 'plugin-types-package',
                setup(build) {
                  build.onResolve({ filter: /^@celesta\.studio\/plugin-kit$/ }, () => ({ path: pluginKit }));
                },
              },
            ],
      logLevel: 'warning',
    });
  }

  /**
   * The ambient declarations: `ambientTypes` is checked, then the .d.ts files
   * of its folder replace types/ in the plugin directory, names kept.
   *
   * @param source The plugin's folder.
   * @param out The plugin directory.
   * @param ambientTypes The declarations' file, relative to `source`.
   */
  function copyAmbientTypes(source: string, out: string, ambientTypes: string): void {
    // The support skips checking declaration files, which these are; Node's
    // own are left out so only the plugin's are checked.
    typeCheck(source, [join(source, ambientTypes)], join(out, '.types-check'), { skipLibCheck: false, types: [] });
    const folder = join(source, ambientTypesFolder(ambientTypes));
    rmSync(join(out, 'types'), { recursive: true, force: true });
    mkdirSync(join(out, 'types'), { recursive: true });
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      if (entry.isFile() && entry.name.endsWith('.d.ts')) copyFileSync(join(folder, entry.name), join(out, 'types', entry.name));
    }
  }

  for (const { source, sourcePath, plugin, target, range, here, releaseTargets, licenses, skills, out, manifestPath, previous, dependencies } of plugins) {
    mkdirSync(out, { recursive: true });
    // The other platforms' executables an earlier run copied here, while they
    // are, and only when it built them against a Celesta with the same range.
    const sameRange = previous.celesta === range;
    const kept = Object.fromEntries(
      Object.entries(previous.executable ?? {}).filter(([, path]) => sameRange && existsSync(join(out, path))),
    );
    if (!sameRange && Object.keys(previous.executable ?? {}).length > 0) {
      console.log(`${plugin.id}: dropping the executables built for Celesta ${previous.celesta ?? '(no range)'}, not ${range}`);
    }

    let built: Built = { celesta: range };
    let shipped: ReturnType<typeof shippedPackages> = [];
    if (plugin.cargoPackage !== undefined) {
      const { cargoPackage } = plugin;
      const cargoToml = join(source, 'Cargo.toml');
      const { targetDirectory, versions } = orFail(() => cargoMetadata(cargoToml, { cwd: source }));
      const cargoVersion = versions.get(cargoPackage);
      if (cargoVersion === undefined) fail(`${cargoToml} is in no workspace with the package ${cargoPackage}`);
      orFail(() => pluginVersion(plugin, cargoVersion, sourcePath));
      const executable = buildExecutable(source, out, cargoPackage, targetDirectory, target);
      // A program an earlier run built under another name (cargoPackage renamed) would ship beside this one.
      const former = previous.executable?.[here];
      // Compared as files, not as names: on a case-insensitive disk a name that differs in case alone is the new program.
      if (former !== undefined && /^bin\/[^/]+\/[^/]+$/.test(former) && !former.includes('..')) {
        const formerPath = join(out, ...former.split('/'));
        const current = executable[here] === undefined ? undefined : realPath(join(out, ...executable[here].split('/')));
        if (existsSync(formerPath) && realPath(formerPath) !== current) rmSync(formerPath, { force: true });
      }
      const named =
        releaseTargets === undefined
          ? { ...kept, ...executable }
          : Object.fromEntries([...releaseTargets].sort().map((target) => [target, programPath(target, cargoPackage)]));
      built = { celesta: range, cargoVersion, executable: named };
      if (options.rustLicenses) {
        const triple = orFail(() => rustTriple({ target, cwd: source }));
        shipped = orFail(() => shippedPackages(cargoGraph(cargoToml, triple, { cwd: source }), cargoPackage));
      }
    }
    if (!skipJs && plugin.module !== undefined) await buildModule(source, out, plugin.module, dependencies);
    // After the module, whose build replaces js/.
    if (!skipJs && plugin.hooks !== undefined) await buildHooks(source, out, plugin.hooks);
    if (!skipJs && plugin.ambientTypes !== undefined) copyAmbientTypes(source, out, plugin.ambientTypes);

    rmSync(join(out, 'licenses'), { recursive: true, force: true });
    if (licenses.length > 0) {
      mkdirSync(join(out, 'licenses'));
      for (const { from, name } of licenses) copyFileSync(from, join(out, 'licenses', name));
    }
    if (options.rustLicenses && plugin.cargoPackage !== undefined) {
      const missing = writeRustLicenses(shipped, join(out, 'licenses'));
      if (missing.length > 0) {
        console.log(`${plugin.id}: no license file in ${missing.length} crates, listed in licenses/rust-packages.json: ${missing.join(', ')}`);
      }
    }

    // Each skill's folder, but for the OS junk files Celesta's hash ignores and
    // a marker file, which only Celesta writes.
    rmSync(join(out, 'skills'), { recursive: true, force: true });
    for (const { from, name } of skills) {
      cpSync(from, join(out, 'skills', name), {
        recursive: true,
        filter: (path) => !isOsJunkName(basename(path)) && path !== join(from, SKILL_MARKER),
      });
    }
    built = { ...built, skills: skills.map(({ name }) => name) };

    const manifest = orFail(() => pluginManifest(plugin, built, sourcePath, followers));
    writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
    const executables = manifest.executable ? ` (executables: ${Object.keys(manifest.executable).join(', ')})` : '';
    console.log(`${plugin.id}: ${out}${executables}`);

    // The archives: what the manifest names, from this run (the manifest,
    // this target's program with the folder it is in, which holds the native
    // libraries it loads, the module and hooks, the ambient types, the
    // skills) and the licenses. The output folder is not cleaned between
    // runs, so anything else in it (other targets' programs, files of a
    // former configuration, tsc's scratch folders, an archive written there,
    // a Finder .DS_Store) stays out.
    if (options.registry !== undefined || options.download !== undefined) {
      // Loaded here: the repository's own builds write no archives, and run before its packages are installed.
      const { zipPlugin } = await import('./zip.ts');
      const archiveTarget = plugin.cargoPackage === undefined ? 'any' : here;
      const programs = archiveTarget === 'any' ? [] : [manifest.executable?.[here]].filter((path) => path !== undefined);
      const trees = [
        'licenses',
        ...programs.map((program) => dirname(program)),
        // A module rebuilds js/ whole; hooks alone write js/hooks.mjs, beside what a former module left.
        ...(manifest.module !== undefined ? ['js'] : []),
        ...(manifest.ambientTypes !== undefined ? ['types'] : []),
        ...(manifest.skills ?? []),
      ];
      const archives: [string, string | undefined][] = [];
      if (options.registry !== undefined) archives.push([join(resolve(options.registry), plugin.id, `${archiveTarget}.zip`), undefined]);
      if (options.download !== undefined) {
        archives.push([join(resolve(options.download), `${plugin.cargoPackage ?? plugin.id}-${manifest.version}-${archiveTarget}.zip`), plugin.id]);
      }
      const files = ['celesta-plugin.json', ...programs, ...(manifest.module === undefined && manifest.hooks !== undefined ? [manifest.hooks] : [])];
      const shipped = (path: string) =>
        !isOsJunkName(basename(path)) &&
        (files.some((file) => file === path || file.startsWith(`${path}/`)) ||
          trees.some((tree) => tree === path || path.startsWith(`${tree}/`) || tree.startsWith(`${path}/`)));
      for (const [path, folder] of archives) {
        const bytes = orFail(() => zipPlugin(out, { programs, folder, include: shipped }));
        mkdirSync(dirname(path), { recursive: true });
        rmSync(path, { force: true });
        writeFileSync(path, bytes);
        console.log(`${plugin.id}: ${path}`);
      }
    }
  }
}
