// Builds plugins into plugin directories Celesta loads: for each, its
// manifest (celesta-plugin.json), its Rust executable when it has one, its
// component module and declarations (js/), its hooks module (js/hooks.mjs),
// ambient declarations (types/), licenses (licenses/), Agent Skills (skills/),
// and optionally deterministic registry/download ZIP archives.
import { spawnSync } from 'node:child_process';
import type { SpawnSyncOptions } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, delimiter, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';

import esbuild from 'esbuild';
import type { BuildOptions as EsbuildOptions } from 'esbuild';

import { cargoMetadata } from './cargo.ts';
import type { CargoMetadata } from './cargo.ts';
import { licenseFiles } from './licenses.ts';
import {
  ambientTypesFolder,
  builtAmbientTypes,
  buildsOn,
  checkDependencies,
  cargoBinary,
  checkPluginSource,
  pluginManifest,
  pluginVersion,
} from './manifest.ts';
import type { Built, PluginManifest, PluginSource } from './manifest.ts';
import { bundledPackages, writeNpmLicenses } from './npm-licenses.ts';
import { rustPlatform, rustTriple } from './platform.ts';
import type { Platform } from './platform.ts';
import { checkCelestaRange, isCargoRequirement } from './range.ts';
import { cargoGraph, shippedPackages, writeRustLicenses } from './rust-licenses.ts';
import { isOsJunkName, SKILL_MARKER, skillFolders } from './skills.ts';
import { zipPlugin } from './zip.ts';

const require = createRequire(import.meta.url);

/** What the build runs TypeScript and esbuild with (defaults to this package's own). */
export interface Tools {
  tsc: () => string;
  esbuild: () => Promise<{ build: (options: EsbuildOptions) => Promise<unknown> }>;
  pluginKit?: () => string;
}

const DEFAULT_TOOLS: Tools = {
  tsc: () => require.resolve('typescript/bin/tsc'),
  esbuild: async () => esbuild,
};

/**
 * How the manifest's `celesta` version requirement is resolved and checked:
 * - `override`: always use this range (e.g. CLI `--celesta`).
 * - `default`: fallback when `plugin.json` omits `celesta`.
 * - `versions`: versions (such as `@celesta.studio/plugin-build` or Celesta)
 *   that an explicit range must include, along with `celesta-plugin` in `Cargo.lock`.
 * - `followers`: plugin ids that may specify `"workspace"` for one another's
 *   dependencies.
 */
export interface CelestaOptions {
  override?: string;
  default?: string;
  versions?: Record<string, string>;
  followers?: ReadonlySet<string>;
}

/** The Cargo feature flags a plugin's program is built with. */
export interface CargoFeatures {
  /** Features to turn on, as Cargo's `--features` takes them (`a`, `a,b`, or `dependency/a`). */
  features?: string[];
  /** Turn off the package's default features (`--no-default-features`). */
  noDefaultFeatures?: boolean;
}

/** `features`, normalized: each feature once, sorted, and whether the default features are on. */
export function normalizeFeatures({ features = [], noDefaultFeatures = false }: CargoFeatures = {}): {
  features: string[];
  defaultFeatures: boolean;
} {
  const list = [...new Set(features.flatMap((entry) => entry.split(/[\s,]+/)).filter(Boolean))].sort();
  return { features: list, defaultFeatures: !noDefaultFeatures };
}

/** The arguments Cargo takes for `features`. */
export function cargoFeatureArgs(features: CargoFeatures = {}): string[] {
  const { features: list, defaultFeatures } = normalizeFeatures(features);
  return [...(defaultFeatures ? [] : ['--no-default-features']), ...(list.length > 0 ? ['--features', list.join(',')] : [])];
}

/**
 * What the build records in the plugin directory, outside what it ships, so
 * a later run knows what the programs there were built with: for each target
 * whose program this folder holds as built, its path and Cargo features.
 */
const BUILD_RECORD = '.celesta-plugin-build.json';

interface BuiltProgram {
  program: string;
  features: string[];
  defaultFeatures: boolean;
}

/** Hooks around Cargo (used by first-party FFmpeg builds). */
export interface CargoHooks {
  environment?: (cargoPackage: string) => NodeJS.ProcessEnv;
  beforeBuild?: (cargoPackage: string, source: string) => void;
  afterBuild?: (cargoPackage: string, built: string, source: string) => void;
}

export interface BuildOptions {
  /** The plugins' folders, each holding a plugin.json. */
  directories: string[];
  /** Where each plugin goes, as <out>/<id>; by default dist/ beside each plugin's folder. */
  out?: string;
  /** The Rust target triple to build for; defaults to the host. */
  target?: string;
  /** Reuse the JavaScript an earlier run built for the same `celesta` range. */
  skipJs?: boolean;
  celesta?: CelestaOptions;
  /** Optional base tsconfig (e.g. Celesta runtime's staged project types) for checking modules. */
  projectTypes?: { tsconfig: string; missing: string };
  tools?: Partial<Tools>;
  /** Packages a module imports that are bundled into it rather than left external. */
  bundled?: ReadonlySet<string>;
  cargo?: CargoHooks;
  /** The Cargo features every plugin's program in the run is built with. */
  cargoFeatures?: CargoFeatures;
  /** Copy the license texts of shipped Rust crates into licenses/rust/. */
  rustLicenses?: boolean;
  /** Copy the license texts of the npm packages the module and hooks bundle into licenses/npm/. */
  npmLicenses?: boolean;
  /** Every `<os>-<arch>` the plugin is released for, listed in the manifest. */
  targets?: string[];
  /** Write the registry archive as <registry>/<id>/<target>.zip. */
  registry?: string;
  /** Write a download archive as <download>/<cargoBin, cargoPackage, or id>-<version>-<target>.zip. */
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

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function readJson(path: string): unknown {
  return orFail(() => {
    try {
      return JSON.parse(readFileSync(path, 'utf8'));
    } catch (error) {
      throw new Error(`${path}: ${error instanceof Error ? error.message : String(error)}`);
    }
  });
}

/** Compiler options used when checking a plugin's TypeScript without staged project types. */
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

function typeRoots(folder: string): string[] {
  const roots: string[] = [];
  for (let current = folder; ; current = dirname(current)) {
    const types = join(current, 'node_modules', '@types');
    if (existsSync(types)) roots.push(types);
    if (dirname(current) === current) return roots;
  }
}

function realPath(path: string): string {
  if (existsSync(path)) return realpathSync.native(path);
  const parent = dirname(path);
  return parent === path ? path : join(realPath(parent), basename(path));
}

function isWithin(path: string, folder: string): boolean {
  const inside = relative(folder, path);
  return inside === '' || (inside !== '..' && !inside.startsWith(`..${sep}`) && !isAbsolute(inside));
}

function withScratchDir<T>(dir: string, step: (dir: string) => T): T {
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  try {
    return step(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** The version of each package named `name` in `Cargo.lock`. */
export function lockedVersions(cargoLock: string, name: string): string[] {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const pattern = new RegExp(`^name = "${escaped}"\\nversion = "([^"]+)"$`, 'gm');
  return [...cargoLock.replace(/\r\n/g, '\n').matchAll(pattern)].map((match) => match[1]!);
}

/** Where a target's program, the Cargo binary `binary`, sits in the plugin directory. */
export function programPath(target: string, binary: string): string {
  return `bin/${target}/${binary}${target.startsWith('windows-') ? '.exe' : ''}`;
}

interface Dependency {
  id: string;
  entry?: string;
  types?: string;
}

function findDependency(id: string, folder: string, from: string, followers: ReadonlySet<string>): Dependency & { dependencies: string[] } {
  const found = (manifest: { roles?: string[]; dependencies?: object }, dependency: Dependency) => {
    if (manifest.roles?.includes('media')) {
      throw new Error(`${from}: the dependency ${id} is a media plugin, which no plugin can depend on`);
    }
    return { ...dependency, dependencies: Object.keys(manifest.dependencies ?? {}) };
  };
  const beside = join(folder, id);
  const sourcePath = join(beside, 'plugin.json');
  if (existsSync(sourcePath)) {
    const source = readJson(sourcePath) as PluginSource;
    if (source.id === id) {
      checkPluginSource(source, sourcePath);
      checkDependencies(source, sourcePath, followers);
      return found(source, { id, entry: source.module === undefined ? undefined : join(beside, source.module) });
    }
  }
  const folders = (process.env.CELESTA_PLUGIN_PATH ?? '').split(delimiter).filter(Boolean);
  for (const entry of folders) {
    const directories = existsSync(entry) ? readdirSync(entry, { withFileTypes: true }) : [];
    for (const directory of directories.filter((each) => each.isDirectory())) {
      const manifestPath = join(resolve(entry), directory.name, 'celesta-plugin.json');
      if (!existsSync(manifestPath)) continue;
      const manifest = readJson(manifestPath) as Partial<PluginManifest>;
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

function dependencyDeclarations(source: string, plugin: PluginSource, sourcePath: string, followers: ReadonlySet<string>): Dependency[] {
  const order: Dependency[] = [];
  const visiting = new Set([plugin.id]);
  const done = new Set<string>();
  const visit = (id: string, from: string) => {
    if (done.has(id)) return;
    if (visiting.has(id)) throw new Error(`${from}: the dependency ${id} depends, in the end, on the plugin that depends on it`);
    visiting.add(id);
    const { dependencies, ...dependency } = findDependency(id, dirname(source), from, followers);
    for (const next of dependencies) visit(next, `${from} (through ${id})`);
    visiting.delete(id);
    done.add(id);
    order.push(dependency);
  };
  for (const id of Object.keys(plugin.dependencies ?? {})) visit(id, sourcePath);
  return order;
}

function resolveRange(celesta: CelestaOptions, plugin: PluginSource, sourcePath: string, cargoLock?: string): string {
  const explicit = celesta.override ?? plugin.celesta;
  if (explicit === undefined) {
    if (celesta.default !== undefined) return celesta.default;
    fail(`${sourcePath}: celesta is required: the Celesta versions the plugin works with, as a Cargo version requirement such as ">=0.11.0"`);
  }
  const versions: [string, string][] = Object.entries(celesta.versions ?? {});
  if (cargoLock !== undefined && existsSync(cargoLock)) {
    for (const version of lockedVersions(readFileSync(cargoLock, 'utf8'), 'celesta-plugin')) {
      versions.push([`the celesta-plugin crate in ${cargoLock}`, version]);
    }
  }
  if (versions.length > 0) orFail(() => checkCelestaRange(explicit, versions, sourcePath));
  return explicit;
}

function buildExecutable(
  source: string,
  out: string,
  cargoPackage: string,
  bin: string,
  targetDirectory: string,
  triple: string,
  platform: Platform,
  options: BuildOptions,
): Record<string, string> {
  const { os, arch } = platform;
  orFail(() => options.cargo?.beforeBuild?.(cargoPackage, source));
  const binary = os === 'windows' ? `${bin}.exe` : bin;
  const cargo = process.env.CARGO ?? 'cargo';
  const manifest = join(source, 'Cargo.toml');
  // Always pass --target so a .cargo/config.toml `build.target` cannot divert
  // Cargo to a different directory while we copy a stale host binary.
  const args = [
    'build',
    '--release',
    '--locked',
    '--manifest-path',
    manifest,
    '--package',
    cargoPackage,
    '--bin',
    bin,
    '--target',
    triple,
    ...cargoFeatureArgs(options.cargoFeatures),
  ];
  const env = { ...(options.cargo?.environment?.(cargoPackage) ?? process.env) };
  run(cargo, args, { cwd: source, env });
  const built = join(targetDirectory, triple, 'release', binary);
  if (!existsSync(built)) fail(`${built} was not built`);
  orFail(() => options.cargo?.afterBuild?.(cargoPackage, built, source));
  mkdirSync(join(out, 'bin', `${os}-${arch}`), { recursive: true });
  copyFileSync(built, join(out, 'bin', `${os}-${arch}`, binary));
  return { [`${os}-${arch}`]: `bin/${os}-${arch}/${binary}` };
}

function makeTsconfig(
  source: string,
  compilerOptions: object,
  files: string[],
  projectTypes?: { tsconfig: string },
): object {
  if (projectTypes !== undefined) return { extends: projectTypes.tsconfig, compilerOptions, files };
  return { compilerOptions: { ...COMPILER_OPTIONS, typeRoots: typeRoots(source), ...compilerOptions }, files };
}

function emitDeclarations(
  source: string,
  entry: string,
  outDir: string,
  config: string,
  paths: Record<string, string[]>,
  tools: Tools,
  projectTypes?: { tsconfig: string },
): void {
  let mapped = {};
  if (Object.keys(paths).length > 0) {
    let own: Record<string, string[]> = {};
    if (projectTypes !== undefined) {
      const folder = dirname(projectTypes.tsconfig);
      const tsconfig = readJson(projectTypes.tsconfig);
      const compilerOptions = isRecord(tsconfig) ? tsconfig.compilerOptions : undefined;
      const given = ((isRecord(compilerOptions) ? compilerOptions.paths : undefined) ?? {}) as Record<string, string[]>;
      own = Object.fromEntries(Object.entries(given).map(([name, targets]) => [name, targets.map((t) => resolve(folder, t))]));
    }
    mapped = { paths: { ...own, ...paths } };
  }
  mkdirSync(dirname(config), { recursive: true });
  writeFileSync(
    config,
    JSON.stringify(
      makeTsconfig(source, { noEmit: false, declaration: true, emitDeclarationOnly: true, rootDir: dirname(entry), outDir, ...mapped }, [entry], projectTypes),
    ),
  );
  run(process.execPath, [tools.tsc(), '-p', config]);
  if (!existsSync(join(outDir, 'index.d.ts'))) fail(`${entry} gave no index.d.ts; name the module's entry index.ts`);
}

function typeCheck(
  source: string,
  files: string[],
  scratch: string,
  tools: Tools,
  projectTypes?: { tsconfig: string },
  compilerOptions: object = {},
): void {
  withScratchDir(scratch, (dir) => {
    const config = join(dir, 'tsconfig.json');
    writeFileSync(config, JSON.stringify(makeTsconfig(source, compilerOptions, files, projectTypes)));
    run(process.execPath, [tools.tsc(), '-p', config]);
  });
}

async function buildModule(
  source: string,
  out: string,
  module: string,
  dependencies: Dependency[],
  tools: Tools,
  bundled: ReadonlySet<string>,
  projectTypes?: { tsconfig: string },
): Promise<string[]> {
  const entry = join(source, module);
  // Keep emitted dependency declarations under <out> (not os.tmpdir()) so bare
  // imports inside them still resolve from ancestor node_modules/.
  withScratchDir(join(out, '.types'), (scratch) => {
    const emitted = join(scratch, 'dependencies');
    const paths: Record<string, string[]> = {};
    for (const { id, entry: dependencyEntry, types } of dependencies) {
      let declarations = types;
      if (dependencyEntry !== undefined) {
        emitDeclarations(dirname(dependencyEntry), dependencyEntry, join(emitted, id), join(emitted, `${id}.tsconfig.json`), paths, tools, projectTypes);
        declarations = join(emitted, id, 'index.d.ts');
      }
      if (declarations !== undefined) paths[`@celesta-plugin/${id}`] = [declarations];
    }
    const typesOut = join(scratch, 'out');
    emitDeclarations(source, entry, typesOut, join(scratch, 'tsconfig.json'), paths, tools, projectTypes);
    rmSync(join(out, 'js'), { recursive: true, force: true });
    cpSync(typesOut, join(out, 'js'), { recursive: true });
  });

  const result = await (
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
    metafile: true,
    logLevel: 'warning',
  });
  return bundleInputs(result);
}

/** The paths esbuild read for a bundle (its metafile's inputs), relative to the working directory. */
function bundleInputs(result: unknown): string[] {
  const inputs = (result as { metafile?: { inputs?: Record<string, unknown> } } | undefined)?.metafile?.inputs;
  return inputs === undefined ? [] : Object.keys(inputs);
}

async function buildHooks(
  source: string,
  out: string,
  hooks: string,
  tools: Tools,
  projectTypes?: { tsconfig: string },
): Promise<string[]> {
  const entry = join(source, hooks);
  typeCheck(source, [entry], join(out, '.hooks-check'), tools, projectTypes);
  const pluginKit = tools.pluginKit?.();
  const result = await (
    await tools.esbuild()
  ).build({
    entryPoints: [entry],
    outfile: join(out, 'js', 'hooks.mjs'),
    bundle: true,
    format: 'esm',
    platform: 'node',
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
    metafile: true,
    logLevel: 'warning',
  });
  return bundleInputs(result);
}

function copyAmbientTypes(
  source: string,
  out: string,
  ambientTypes: string,
  tools: Tools,
  projectTypes?: { tsconfig: string },
): void {
  typeCheck(source, [join(source, ambientTypes)], join(out, '.types-check'), tools, projectTypes, { skipLibCheck: false, types: [] });
  const folder = join(source, ambientTypesFolder(ambientTypes));
  rmSync(join(out, 'types'), { recursive: true, force: true });
  mkdirSync(join(out, 'types'), { recursive: true });
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    if (entry.isFile() && entry.name.endsWith('.d.ts')) copyFileSync(join(folder, entry.name), join(out, 'types', entry.name));
  }
}

function writeArchives(
  plugin: PluginSource,
  manifest: PluginManifest,
  out: string,
  here: string,
  registry: string | undefined,
  download: string | undefined,
): void {
  const archiveTarget = plugin.cargoPackage === undefined ? 'any' : here;
  const programs = archiveTarget === 'any' ? [] : [manifest.executable?.[here]].filter((path) => path !== undefined);
  const trees = [
    'licenses',
    ...programs.map((program) => dirname(program)),
    ...(manifest.module !== undefined ? ['js'] : []),
    ...(manifest.ambientTypes !== undefined ? ['types'] : []),
    ...(manifest.skills ?? []),
  ];
  const files = ['celesta-plugin.json', ...programs, ...(manifest.module === undefined && manifest.hooks !== undefined ? [manifest.hooks] : [])];
  const shipped = (path: string) =>
    !isOsJunkName(basename(path)) &&
    (files.some((file) => file === path || file.startsWith(`${path}/`)) ||
      trees.some((tree) => tree === path || path.startsWith(`${tree}/`) || tree.startsWith(`${path}/`)));
  const archives: [string, string | undefined][] = [];
  if (registry !== undefined) archives.push([join(resolve(registry), plugin.id, `${archiveTarget}.zip`), undefined]);
  if (download !== undefined) {
    archives.push([join(resolve(download), downloadName(plugin, manifest.version, here)), plugin.id]);
  }
  for (const [path, folder] of archives) {
    const bytes = orFail(() => zipPlugin(out, { programs, folder, include: shipped }));
    mkdirSync(dirname(path), { recursive: true });
    rmSync(path, { force: true });
    writeFileSync(path, bytes);
    console.log(`${plugin.id}: ${path}`);
  }
}

/** The name of the archive --download writes: after the binary (or the id), the version, and the target. */
function downloadName(plugin: PluginSource, version: string, here: string): string {
  const archiveTarget = plugin.cargoPackage === undefined ? 'any' : here;
  return `${cargoBinary(plugin) ?? plugin.id}-${version}-${archiveTarget}.zip`;
}

interface PreparedPlugin {
  source: string;
  sourcePath: string;
  plugin: PluginSource;
  platform: Platform | undefined;
  triple: string | undefined;
  cargo: CargoMetadata | undefined;
  range: string;
  here: string;
  releaseTargets: string[] | undefined;
  licenses: { from: string; name: string }[];
  skills: { from: string; name: string }[];
  out: string;
  manifestPath: string;
  previous: Partial<PluginManifest>;
  dependencies: Dependency[];
}

function readBuildRecord(out: string, previous: Record<string, string>): Record<string, BuiltProgram> {
  const path = join(out, BUILD_RECORD);
  // A folder built before the record holds programs built with the default features.
  if (!existsSync(path)) {
    return Object.fromEntries(Object.entries(previous).map(([target, program]) => [target, { program, features: [], defaultFeatures: true }]));
  }
  const json = readJson(path);
  const targets = isRecord(json) ? json.targets : undefined;
  const record: Record<string, BuiltProgram> = {};
  if (!isRecord(targets)) return record;
  for (const [target, entry] of Object.entries(targets)) {
    if (!isRecord(entry) || typeof entry.program !== 'string') continue;
    const features = Array.isArray(entry.features) ? entry.features.filter((each): each is string => typeof each === 'string') : [];
    record[target] = { program: entry.program, features: [...features].sort(), defaultFeatures: entry.defaultFeatures !== false };
  }
  return record;
}

/** The programs of a former binary name an earlier run was to remove and had not. */
function readPendingRemovals(out: string): string[] {
  const path = join(out, BUILD_RECORD);
  const json = existsSync(path) ? readJson(path) : undefined;
  const remove = isRecord(json) ? json.remove : undefined;
  return Array.isArray(remove) ? remove.filter((each): each is string => typeof each === 'string') : [];
}

function describeFeatures({ features, defaultFeatures }: { features: string[]; defaultFeatures: boolean }): string {
  const parts = [...(defaultFeatures ? [] : ['--no-default-features']), ...(features.length > 0 ? [`--features ${features.join(',')}`] : [])];
  return parts.length > 0 ? parts.join(' ') : 'the default features';
}

/** Builds the plugins `options` names; throws a {@link BuildError} on a failure. */
export async function buildPlugins(options: BuildOptions): Promise<void> {
  const celesta = options.celesta ?? {};
  const tools: Tools = { ...DEFAULT_TOOLS, ...options.tools };
  const skipJs = options.skipJs ?? false;
  const features = normalizeFeatures(options.cargoFeatures);
  const followers = celesta.followers ?? new Set<string>();
  const targets = options.targets;
  if (celesta.override !== undefined && !isCargoRequirement(celesta.override)) {
    fail(`--celesta: ${JSON.stringify(celesta.override)} is not a Cargo version requirement such as ">=0.11.0"`);
  }
  if (targets !== undefined) {
    for (const target of targets) {
      if (!/^[a-z0-9_]+-[a-z0-9_]+$/.test(target)) fail(`--targets: ${JSON.stringify(target)} is not <os>-<arch>, such as macos-aarch64`);
    }
  }

  // Validate every plugin before building anything.
  const plugins: PreparedPlugin[] = options.directories.flatMap((directory) => {
    const source = resolve(directory);
    const sourcePath = join(source, 'plugin.json');
    const plugin = readJson(sourcePath) as PluginSource;
    orFail(() => checkPluginSource(plugin, sourcePath));
    orFail(() => checkDependencies(plugin, sourcePath, followers));

    const needsRust = plugin.cargoPackage !== undefined || plugin.os !== undefined;
    const givenTarget = options.target === 'host-tuple' ? undefined : options.target;
    const triple = plugin.cargoPackage !== undefined ? orFail(() => rustTriple({ target: givenTarget, cwd: source })) : undefined;
    const platform = needsRust ? orFail(() => rustPlatform({ target: triple ?? givenTarget, cwd: source })) : undefined;
    if (platform !== undefined && !buildsOn(plugin, platform.os)) {
      console.log(`${plugin.id}: skipped, it is built for ${plugin.os?.join(', ')} only`);
      return [];
    }
    orFail(() => pluginVersion({ version: plugin.version }, undefined, sourcePath));

    const cargo = plugin.cargoPackage !== undefined ? orFail(() => cargoMetadata(join(source, 'Cargo.toml'), { cwd: source })) : undefined;
    const range = resolveRange(celesta, plugin, sourcePath, cargo === undefined ? undefined : join(cargo.workspaceRoot, 'Cargo.lock'));

    const releaseTargets =
      targets === undefined || plugin.cargoPackage === undefined
        ? undefined
        : targets.filter((t) => buildsOn(plugin, t.split('-')[0]!));
    const here = platform === undefined ? 'any' : `${platform.os}-${platform.arch}`;
    if (releaseTargets !== undefined && !releaseTargets.includes(here)) {
      fail(`${sourcePath}: --targets (${targets!.join(', ')}) leaves out ${here}, which this run builds`);
    }

    const licenses = orFail(() => licenseFiles(source, plugin, sourcePath));
    if (options.rustLicenses && plugin.cargoPackage !== undefined) {
      const taken = licenses.find(({ name }) => ['rust', 'rust-packages.json'].includes(name.toLowerCase()));
      if (taken !== undefined) fail(`${sourcePath}: the license file ${taken.name} has a name the crates' licenses take`);
    }
    const bundles = plugin.module !== undefined || plugin.hooks !== undefined;
    if (options.npmLicenses && bundles) {
      const taken = licenses.find(({ name }) => ['npm', 'npm-packages.json'].includes(name.toLowerCase()));
      if (taken !== undefined) fail(`${sourcePath}: the license file ${taken.name} has a name the npm packages' licenses take`);
    }
    const skills = orFail(() => skillFolders(source, plugin, sourcePath));

    const out = join(options.out === undefined ? join(dirname(source), 'dist') : resolve(options.out), plugin.id);
    if (isWithin(realPath(source), realPath(out))) {
      fail(`${sourcePath}: the output ${out} is, or holds, the plugin's folder, whose files the build would replace; pass another --out`);
    }
    for (const [option, folder] of [
      ['--registry', options.registry === undefined ? undefined : join(resolve(options.registry), plugin.id)],
      ['--download', options.download === undefined ? undefined : resolve(options.download)],
    ] as const) {
      if (folder !== undefined && isWithin(realPath(folder), realPath(out))) {
        fail(`${sourcePath}: ${option} writes into the plugin directory ${out}; pass a folder outside it`);
      }
    }
    const outSkills = realPath(join(out, 'skills'));
    for (const { from } of skills) {
      const skill = realPath(from);
      if (isWithin(skill, outSkills) || isWithin(outSkills, skill)) {
        fail(`${sourcePath}: the output ${join(out, 'skills')} overlaps the skill ${from}; pass another --out`);
      }
    }
    if (plugin.ambientTypes !== undefined) {
      const folder = join(source, ambientTypesFolder(plugin.ambientTypes));
      const outTypes = realPath(join(out, 'types'));
      if (isWithin(realPath(folder), outTypes) || isWithin(outTypes, realPath(folder))) {
        fail(`${sourcePath}: the output ${join(out, 'types')} overlaps the ambientTypes folder ${folder}; pass another --out`);
      }
    }

    const manifestPath = join(out, 'celesta-plugin.json');
    const previous = (existsSync(manifestPath) ? readJson(manifestPath) : {}) as Partial<PluginManifest>;
    const reused = [
      ...(plugin.module !== undefined ? ['js/index.js', 'js/index.d.ts'] : []),
      ...(plugin.hooks !== undefined ? ['js/hooks.mjs'] : []),
      ...(plugin.ambientTypes !== undefined ? [builtAmbientTypes(plugin.ambientTypes)] : []),
      ...(options.npmLicenses && bundles ? ['licenses/npm-packages.json'] : []),
    ];
    if (skipJs && reused.length > 0) {
      for (const file of reused) {
        const built = join(out, ...file.split('/'));
        if (!existsSync(built)) fail(`${built} is missing; build ${source} once without --skip-js`);
      }
      if (previous.celesta !== range) {
        fail(
          `${join(out, 'js')} was built for Celesta ${previous.celesta ?? '(no range)'}, not ${range}; build ${source} once without --skip-js`,
        );
      }
    }

    const dependencies = !skipJs && plugin.module !== undefined ? orFail(() => dependencyDeclarations(source, plugin, sourcePath, followers)) : [];
    return [
      { source, sourcePath, plugin, platform, triple, cargo, range, here, releaseTargets, licenses, skills, out, manifestPath, previous, dependencies },
    ];
  });

  if (options.download !== undefined) {
    const names = new Map<string, string>();
    for (const { sourcePath, plugin, here } of plugins) {
      const name = downloadName(plugin, plugin.version!, here);
      const other = names.get(name);
      if (other !== undefined && other !== sourcePath) {
        fail(`${sourcePath}: --download would write ${name}, as it does for ${other}; give one of them another cargoBin or version`);
      }
      names.set(name, sourcePath);
    }
  }

  const projectTypes = options.projectTypes;
  const buildsModules =
    !skipJs && plugins.some(({ plugin }) => plugin.module !== undefined || plugin.hooks !== undefined || plugin.ambientTypes !== undefined);
  if (buildsModules && projectTypes !== undefined && !existsSync(projectTypes.tsconfig)) fail(projectTypes.missing);
  const bundled = options.bundled ?? new Set<string>();

  for (const { source, sourcePath, plugin, platform, triple, cargo, range, here, releaseTargets, licenses, skills, out, manifestPath, previous, dependencies } of plugins) {
    mkdirSync(out, { recursive: true });
    const sameRange = previous.celesta === range;
    const record = readBuildRecord(out, previous.executable ?? {});
    const bin = cargoBinary(plugin);
    // Another target's program stays only if this folder built it, as the
    // binary cargoBin names, with these features, for this range.
    const kept: Record<string, string> = {};
    // Programs of a former binary name (this target's and others'), removed
    // once the new manifest is written, so a failed run leaves the old one
    // working. The record keeps them until they are gone, so one a run could
    // not remove (a program still running, on Windows) goes in the next.
    const stale: string[] = readPendingRemovals(out);
    let current: string | undefined;
    if (!sameRange && Object.keys(previous.executable ?? {}).length > 0) {
      console.log(`${plugin.id}: dropping the executables built for Celesta ${previous.celesta ?? '(no range)'}, not ${range}`);
    }
    for (const [target, path] of Object.entries(previous.executable ?? {})) {
      if (bin === undefined || target === here) continue;
      if (path !== programPath(target, bin)) {
        console.log(`${plugin.id}: removing ${path}, which is not the program ${bin}`);
        stale.push(path);
        continue;
      }
      if (!sameRange) continue;
      const recorded = record[target];
      if (recorded === undefined || recorded.program !== path || describeFeatures(recorded) !== describeFeatures(features)) {
        const builtWith = recorded === undefined || recorded.program !== path ? 'features this folder has no record of' : describeFeatures(recorded);
        console.log(`${plugin.id}: dropping the ${target} executable built with ${builtWith}, not ${describeFeatures(features)}`);
      } else if (existsSync(join(out, path))) {
        kept[target] = path;
      }
    }

    let built: Built = { celesta: range, workspaceRange: celesta.default };
    let shipped: ReturnType<typeof shippedPackages> = [];
    if (plugin.cargoPackage !== undefined) {
      const { cargoPackage } = plugin;
      const cargoToml = join(source, 'Cargo.toml');
      const { targetDirectory, versions } = cargo!;
      const cargoVersion = versions.get(cargoPackage);
      if (cargoVersion === undefined) fail(`${cargoToml} is in no workspace with the package ${cargoPackage}`);
      orFail(() => pluginVersion(plugin, cargoVersion, sourcePath));
      const executable = buildExecutable(source, out, cargoPackage, bin!, targetDirectory, triple!, platform!, options);
      // Only the programs this folder holds as built: --targets names others it did not build.
      const programs = { ...kept, ...executable };
      const targetsBuilt = Object.fromEntries(
        Object.keys(programs)
          .sort()
          .map((target) => [target, target === here ? { program: programs[target]!, ...features } : record[target]!]),
      );
      current = executable[here] === undefined ? undefined : realPath(join(out, ...executable[here].split('/')));
      const former = previous.executable?.[here];
      if (former !== undefined && former !== executable[here]) stale.push(former);
      const remove = [...new Set(stale)].sort();
      writeFileSync(join(out, BUILD_RECORD), `${JSON.stringify({ targets: targetsBuilt, ...(remove.length > 0 ? { remove } : {}) }, null, 2)}\n`);
      const named =
        releaseTargets === undefined
          ? { ...kept, ...executable }
          : Object.fromEntries([...releaseTargets].sort().map((t) => [t, programPath(t, bin!)]));
      built = { celesta: range, workspaceRange: celesta.default, cargoVersion, executable: named };
      if (options.rustLicenses) {
        const featureArgs = cargoFeatureArgs(options.cargoFeatures);
        shipped = orFail(() => shippedPackages(cargoGraph(cargoToml, triple!, { cwd: source, features: featureArgs }), cargoPackage));
      }
    }

    const inputs: string[] = [];
    if (!skipJs && plugin.module !== undefined) {
      inputs.push(...(await buildModule(source, out, plugin.module, dependencies, tools, bundled, projectTypes)));
    }
    if (!skipJs && plugin.hooks !== undefined) inputs.push(...(await buildHooks(source, out, plugin.hooks, tools, projectTypes)));
    if (!skipJs && plugin.ambientTypes !== undefined) copyAmbientTypes(source, out, plugin.ambientTypes, tools, projectTypes);

    // --skip-js keeps the npm packages' licenses of the run that built the JavaScript.
    const bundles = plugin.module !== undefined || plugin.hooks !== undefined;
    const keepNpm = skipJs && options.npmLicenses && bundles;
    const licensesOut = join(out, 'licenses');
    if (keepNpm && existsSync(licensesOut)) {
      for (const entry of readdirSync(licensesOut)) {
        if (entry !== 'npm' && entry !== 'npm-packages.json') rmSync(join(licensesOut, entry), { recursive: true, force: true });
      }
    } else {
      rmSync(licensesOut, { recursive: true, force: true });
    }
    if (licenses.length > 0) {
      mkdirSync(licensesOut, { recursive: true });
      for (const { from, name } of licenses) copyFileSync(from, join(licensesOut, name));
    }
    if (options.npmLicenses && bundles && !skipJs) {
      // esbuild's metafile paths are relative to its working directory, the current one.
      const packages = orFail(() => bundledPackages(inputs, process.cwd()));
      const missing = orFail(() => writeNpmLicenses(packages, licensesOut));
      if (missing.length > 0) {
        console.log(`${plugin.id}: no license file in ${missing.length} npm packages, listed in licenses/npm-packages.json: ${missing.join(', ')}`);
      }
    }
    if (options.rustLicenses && plugin.cargoPackage !== undefined) {
      const missing = writeRustLicenses(shipped, join(out, 'licenses'));
      if (missing.length > 0) {
        console.log(`${plugin.id}: no license file in ${missing.length} crates, listed in licenses/rust-packages.json: ${missing.join(', ')}`);
      }
    }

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
    // The program alone goes: the rest of its folder (DLLs and such) stays.
    // Never one the manifest names, nor one at the path of the program cargoBin names now.
    const named = new Set(Object.values(manifest.executable ?? {}));
    const isProgram = (path: string) => bin !== undefined && path === programPath(path.split('/')[1]!, bin);
    for (const former of new Set(stale)) {
      if (named.has(former) || !/^bin\/[^/]+\/[^/]+$/.test(former) || former.includes('..') || isProgram(former)) continue;
      const formerPath = join(out, ...former.split('/'));
      if (existsSync(formerPath) && realPath(formerPath) !== current) {
        orFail(() => rmSync(formerPath, { force: true }));
      }
    }
    if (stale.length > 0) {
      const recordPath = join(out, BUILD_RECORD);
      const { remove: _, ...rest } = (existsSync(recordPath) ? readJson(recordPath) : {}) as Record<string, unknown>;
      writeFileSync(recordPath, `${JSON.stringify(rest, null, 2)}\n`);
    }
    const executables = manifest.executable ? ` (executables: ${Object.keys(manifest.executable).join(', ')})` : '';
    console.log(`${plugin.id}: ${out}${executables}`);

    if (options.registry !== undefined || options.download !== undefined) {
      writeArchives(plugin, manifest, out, here, options.registry, options.download);
    }
  }
}
