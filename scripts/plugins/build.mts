// Builds plugins into plugin directories Celesta loads: for each, its manifest
// (celesta-plugin.json), its process when it has one, the component module
// entries import as `@celesta-plugin/<id>` and that module's declarations
// (js/index.d.ts and the files it imports from) when it has one, and the license files it lists, under licenses/, and the Agent Skill folders it lists, under skills/. Each
// plugin's plugin.json says what it has, its version and roles included. A
// plugin with a process gives the same version in its Cargo package, and one
// whose versions differ is refused before that plugin is built. Every
// plugin.json is checked first, so a plugin with a key plugin.json may not
// have, nothing to build, components but no module, no version, a license
// file that is not there, two license files sharing a name, or, with
// --skip-js, a module no earlier run built, fails the run before anything is
// built. The manifest's `celesta` range, the Celesta versions the plugin
// works with, comes from the Celesta this script belongs to (its root
// Cargo.toml's version): the one whose crates the plugin's process is built
// with and whose runtime its module is checked against.
//
// A plugin's plugin.json may name a hooks module (`hooks`), which is
// type-checked against the runtime's project types and built into
// js/hooks.mjs with everything but Node's built-in modules bundled in, after
// the module (whose build replaces js/); and ambient declarations
// (`ambientTypes`, a .d.ts file in a folder of its own below the plugin's
// folder), which are type-checked and whose folder's .d.ts files replace
// types/, names kept. A plugin may have hooks and nothing else. An <out>
// whose types/ overlaps that folder fails the run before anything is built,
// and --skip-js reuses js/hooks.mjs and types/ as it reuses the module.
//
// A plugin's plugin.json may list the plugins whose modules its module
// imports (`@celesta-plugin/<id>`) as `dependencies`, which the manifest
// carries. Those imports stay imports, and the module is checked against each
// dependency's declarations: those of the plugin folder named after it beside
// the plugin's folder (plugins/voicevox for plugins/sharevox), emitted first,
// or else those of the plugin directory with its id in a folder on
// CELESTA_PLUGIN_PATH (an installed copy). A dependency found in neither
// fails the run before anything is built. `"workspace"` for a dependency,
// which only the first-party plugins that follow Celesta's version
// (FOLLOWS_CELESTA in version.mts) give for one another, becomes the
// manifest's `celesta` range.
//
//   node scripts/plugins/build.mts <plugin directory>...
//                                  [--out <dir>] [--target <triple>] [--skip-js] [--distribution]
//
// Each plugin directory resolves against the current directory, as does
// --out. When a plugin has a module and --skip-js is not given, run
// `pnpm install && pnpm run build:runtime` at the repository root first: the
// runtime supplies the declarations of `react` and `@celesta.studio/*`,
// `tsc`, and `esbuild`. A plugin with only a process, or a run with
// --skip-js, needs Cargo alone. A plugin directory goes to
// <out>/<id>, where <out> is by default the dist/ folder beside the plugin's
// folder (plugins/vrm goes to plugins/dist/vrm, examples/plugins/flag to
// examples/plugins/dist/flag); put <out> on CELESTA_PLUGIN_PATH or pass it as
// the exporter's --plugin-dir.
//
// Each run adds this platform's (or --target's) executable and keeps the
// others' whose files are still there, so builds on several platforms can
// fill one directory; the JavaScript is the same everywhere, so later builds
// may pass --skip-js. Both hold only while the earlier run wrote the same
// `celesta` range: a run for another range drops the other executables, and
// refuses --skip-js. Each run replaces licenses/ with the files plugin.json
// lists, and skills/ with the skill folders it lists, so an <out> whose
// skills/ overlaps one of those folders (--out plugins for plugins/voicevox)
// fails the run before anything is built.
import { spawnSync } from 'node:child_process';
import type { SpawnSyncOptions } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, delimiter, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { cargoMetadata } from './cargo.mts';
import { ffmpegEnvironment, isFfmpegPackage } from './ffmpeg.mts';
import { pluginModulePackages } from './inputs.mts';
import { licenseFiles } from './licenses.mts';
import {
  ambientTypesFolder,
  builtAmbientTypes,
  buildsOn,
  celestaRange,
  checkDependencies,
  checkPluginSource,
  pluginManifest,
  pluginVersion,
} from './manifest.mts';
import type { Built, PluginManifest, PluginSource } from './manifest.mts';
import { rustPlatform } from './platform.mts';
import { isOsJunkName, SKILL_MARKER, skillFolders } from './skills.mts';
import { followerIds, workspaceVersion } from './version.mts';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..', '..');

const usage = `Usage: node scripts/plugins/build.mts <plugin directory>... [options]

Options:
  --out <dir>         Write plugins under this directory (default: dist/ beside each plugin).
  --target <triple>   Build for this Rust target (default: CARGO_BUILD_TARGET or the host).
  --skip-js           Reuse a previously built JavaScript module.
  --distribution      Verify native FFmpeg builds meet distribution license requirements.
  -h, --help          Show this help.

FFmpeg build environment:
  Standard: PKG_CONFIG_PATH (Unix); VCPKG_ROOT and VCPKGRS_TRIPLET (Windows).
  x264: FFMPEG_X264_PKG_CONFIG_PATH (Unix); FFMPEG_X264_VCPKG_ROOT and
        FFMPEG_X264_VCPKGRS_TRIPLET (Windows). Unset overrides use the standard variables.

Dependencies:
  A module that imports another plugin's (@celesta-plugin/<id>) is checked against
  the plugin folder <id> beside the plugin's folder, or else the plugin directory
  whose manifest has that id in a folder on CELESTA_PLUGIN_PATH.

Examples (Unix):
  PKG_CONFIG_PATH=/opt/ffmpeg-standard/lib/pkgconfig node scripts/plugins/build.mts plugins/ffmpeg
  FFMPEG_X264_PKG_CONFIG_PATH=/opt/ffmpeg-x264/lib/pkgconfig node scripts/plugins/build.mts plugins/ffmpeg-x264`;

function usageError(message: string): never {
  console.error(`build.mts: ${message}\nRun node scripts/plugins/build.mts --help for usage.`);
  process.exit(2);
}

function parseBuildArgs() {
  try {
    return parseArgs({
      allowPositionals: true,
      options: {
        help: { type: 'boolean', short: 'h' },
        out: { type: 'string' },
        target: { type: 'string' },
        'skip-js': { type: 'boolean', default: false },
        distribution: { type: 'boolean', default: false },
      },
    });
  } catch (error) {
    if (!(error instanceof Error)) throw error;
    usageError(error.message.split('. To specify a positional argument')[0]);
  }
}

const { values, positionals } = parseBuildArgs();
if (values.help) {
  console.log(usage);
  process.exit(0);
}
if (positionals.length === 0) usageError('expected at least one plugin directory');
// Cargo accepts this without --target; use it for validation and output paths too.
values.target ??= process.env.CARGO_BUILD_TARGET;

function fail(message: string): never {
  console.error(`build.mts: ${message}`);
  process.exit(1);
}

function run(command: string, args: string[], options: SpawnSyncOptions = {}): void {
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

// The Celesta the plugins are built against, and the range its manifests give.
const celestaVersion = orFail(() => workspaceVersion(readFileSync(join(root, 'Cargo.toml'), 'utf8')));
const range = orFail(() => celestaRange(celestaVersion));
// The plugins that may give "workspace" for a dependency on one another.
const followers = orFail(() => followerIds(root));

/** A dependency whose declarations a module is checked against. */
interface Dependency {
  id: string;
  /** Its module's entry, for a plugin folder whose declarations are emitted first. */
  entry?: string;
  /** Its declarations, for a plugin directory already built. */
  types?: string;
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

/** `path` with symbolic links resolved: those of its nearest existing ancestor when it does not exist. */
function realPath(path: string): string {
  if (existsSync(path)) return realpathSync(path);
  const parent = dirname(path);
  return parent === path ? path : join(realPath(parent), basename(path));
}

/** Whether `path` is `folder` or inside it. */
function isWithin(path: string, folder: string): boolean {
  const inside = relative(folder, path);
  return inside === '' || (inside !== '..' && !inside.startsWith(`..${sep}`) && !isAbsolute(inside));
}

// Every plugin.json, checked before anything is built, and with --skip-js the
// module an earlier run built for the same range.
const plugins = positionals.flatMap((directory) => {
  const source = resolve(directory);
  const sourcePath = join(source, 'plugin.json');
  const plugin: PluginSource = readJson(sourcePath);
  orFail(() => checkPluginSource(plugin, sourcePath));
  orFail(() => checkDependencies(plugin, sourcePath, followers));
  const { os } = orFail(() => rustPlatform({ target: values.target, cwd: source }));
  if (!buildsOn(plugin, os)) {
    console.log(`${plugin.id}: skipped, it is built for ${plugin.os?.join(', ')} only`);
    return [];
  }
  orFail(() => pluginVersion({ version: plugin.version }, undefined, sourcePath));
  const licenses = orFail(() => licenseFiles(source, plugin, sourcePath));
  const skills = orFail(() => skillFolders(source, plugin, sourcePath));
  const out = join(values.out === undefined ? join(dirname(source), 'dist') : resolve(values.out), plugin.id);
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
  if (values['skip-js'] && reused.length > 0) {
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
  const buildsModule = !values['skip-js'] && plugin.module !== undefined;
  const dependencies = buildsModule ? orFail(() => dependencyDeclarations(source, plugin, sourcePath)) : [];
  return [{ source, sourcePath, plugin, licenses, skills, out, manifestPath, previous, dependencies }];
});

const runtime = join(root, 'packages', 'cli');
const projectTypes = join(runtime, 'dist', 'project-types');
const buildsModules =
  !values['skip-js'] &&
  plugins.some(({ plugin }) => plugin.module !== undefined || plugin.hooks !== undefined || plugin.ambientTypes !== undefined);
if (buildsModules && !existsSync(join(projectTypes, 'tsconfig.json'))) {
  fail(`${projectTypes} is missing; run pnpm install && pnpm run build:runtime in ${root}`);
}
const fromRuntime = createRequire(join(runtime, 'package.json'));
const pluginPackages = pluginModulePackages(root);

/**
 * The plugin's process: built with Cargo in the workspace the plugin's
 * Cargo.toml belongs to and copied under bin/<os>-<arch>/. Cargo runs in the
 * plugin's folder, so it reads the same configuration (`.cargo/config.toml`)
 * wherever the script is started.
 *
 * @param source The plugin's folder.
 * @param out The plugin directory.
 * @param targetDirectory Where that workspace builds, as Cargo says.
 */
function buildExecutable(source: string, out: string, cargoPackage: string, targetDirectory: string): Record<string, string> {
  const { os, arch } = orFail(() => rustPlatform({ target: values.target, cwd: source }));
  const ffmpeg = isFfmpegPackage(cargoPackage);
  const host = ffmpeg ? orFail(() => rustPlatform({ cwd: source })) : undefined;
  const native = host?.os === os && host?.arch === arch;
  if (ffmpeg && values.distribution && !native) {
    fail('FFmpeg distribution validation must run on the target OS and architecture; cross-compiled distributions cannot be staged');
  }
  const binary = os === 'windows' ? `${cargoPackage}.exe` : cargoPackage;
  const cargo = process.env.CARGO ?? 'cargo';
  const manifest = join(source, 'Cargo.toml');
  const args = ['build', '--release', '--locked', '--manifest-path', manifest, '--bin', cargoPackage];
  if (values.target) args.push('--target', values.target);
  run(cargo, args, { cwd: source, env: ffmpegEnvironment(cargoPackage) });
  const built = join(targetDirectory, ...(values.target ? [values.target] : []), 'release', binary);
  if (!existsSync(built)) fail(`${built} was not built`);
  if (ffmpeg && native) {
    // Every native build opens its encoders (--check-build), so a build whose
    // FFmpeg lacks one fails here. Only a distribution also checks the
    // licence (--check-license): local builds may use a system GPL FFmpeg.
    run(built, ['--check-build']);
    if (values.distribution) run(built, ['--check-license']);
  }
  mkdirSync(join(out, 'bin', `${os}-${arch}`), { recursive: true });
  copyFileSync(built, join(out, 'bin', `${os}-${arch}`, binary));
  return { [`${os}-${arch}`]: `bin/${os}-${arch}/${binary}` };
}

/**
 * Emits the declarations of the module `entry` into `outDir`, checked against
 * the runtime's: with a tsconfig (at `config`) extending the project
 * TypeScript support, which maps `react` and `@celesta.studio/*`. `paths`
 * maps more imports (`@celesta-plugin/<id>`) to declarations; given any, the
 * support's own mappings are repeated with them, since a tsconfig's `paths`
 * replaces those of the one it extends.
 */
function emitDeclarations(entry: string, outDir: string, config: string, paths: Record<string, string[]>): void {
  const base = join(projectTypes, 'tsconfig.json');
  let mapped = {};
  if (Object.keys(paths).length > 0) {
    // The support's mappings are relative to its folder, which has no baseUrl.
    const own: Record<string, string[]> = readJson(base).compilerOptions?.paths ?? {};
    const absolute = Object.entries(own).map(([name, targets]) => [name, targets.map((target) => resolve(projectTypes, target))]);
    mapped = { paths: { ...Object.fromEntries(absolute), ...paths } };
  }
  mkdirSync(dirname(config), { recursive: true });
  writeFileSync(
    config,
    JSON.stringify({
      extends: base,
      compilerOptions: {
        noEmit: false,
        declaration: true,
        emitDeclarationOnly: true,
        rootDir: dirname(entry),
        outDir,
        ...mapped,
      },
      files: [entry],
    }),
  );
  run(process.execPath, [fromRuntime.resolve('typescript/bin/tsc'), '-p', config]);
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
      emitDeclarations(dependencyEntry, join(emitted, id), join(emitted, `${id}.tsconfig.json`), paths);
      declarations = join(emitted, id, 'index.d.ts');
    }
    if (declarations !== undefined) paths[`@celesta-plugin/${id}`] = [declarations];
  }
  const types = join(out, '.types');
  rmSync(types, { recursive: true, force: true });
  emitDeclarations(entry, join(types, 'out'), join(types, 'tsconfig.json'), paths);
  // Every declaration file, in the layout of the module's sources: a module
  // of several files has an index.d.ts that re-exports from the others.
  rmSync(join(out, 'js'), { recursive: true, force: true });
  cpSync(join(types, 'out'), join(out, 'js'), { recursive: true });
  rmSync(types, { recursive: true, force: true });
  rmSync(emitted, { recursive: true, force: true });

  // `react`, `@celesta.studio/*`, other plugins' modules (`@celesta-plugin/*`),
  // and Node's modules stay imports: the CLI points them at its own runtime,
  // and at the dependencies' modules, when it bundles the module into an entry.
  // The packages first-party plugins are made from under another name
  // (`@celesta.studio/voicevox`) are bundled instead: they are plugins, and the
  // runtime serves them only for entries written before they moved, with a
  // warning. A package named after its plugin (`@celesta-plugin/code`) is
  // that plugin's module, so importing it stays an import like any other.
  await fromRuntime('esbuild').build({
    entryPoints: [entry],
    outfile: join(out, 'js', 'index.js'),
    bundle: true,
    format: 'esm',
    platform: 'node',
    plugins: [
      {
        name: 'runtime-imports',
        setup(build: { onResolve: (options: { filter: RegExp }, callback: (args: { path: string }) => unknown) => void }) {
          build.onResolve({ filter: /^(react(\/.*)?|@celesta\.studio\/.+|@celesta-plugin\/.+)$/ }, ({ path }) =>
            !path.startsWith('@celesta-plugin/') && pluginPackages.has(path.split('/').slice(0, 2).join('/'))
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
 * Type-checks `files` against the runtime's project TypeScript support, with
 * a tsconfig written under `scratch`, which is removed afterwards.
 * `compilerOptions` are added to the support's.
 */
function typeCheck(files: string[], scratch: string, compilerOptions: object = {}): void {
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(scratch, { recursive: true });
  const config = join(scratch, 'tsconfig.json');
  writeFileSync(config, JSON.stringify({ extends: join(projectTypes, 'tsconfig.json'), compilerOptions, files }));
  try {
    run(process.execPath, [fromRuntime.resolve('typescript/bin/tsc'), '-p', config]);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

/**
 * The hooks module as one ES module, js/hooks.mjs, which Celesta imports
 * from the plugin directory: everything but Node's built-in modules is
 * bundled in, `@celesta.studio/plugin-kit` from the runtime.
 *
 * @param source The plugin's folder.
 * @param out The plugin directory.
 * @param hooks The hooks module's entry, relative to `source`.
 */
async function buildHooks(source: string, out: string, hooks: string): Promise<void> {
  const entry = join(source, hooks);
  typeCheck([entry], join(out, '.hooks-check'));
  await fromRuntime('esbuild').build({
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
    plugins: [
      {
        name: 'plugin-types-package',
        setup(build: { onResolve: (options: { filter: RegExp }, callback: (args: { path: string }) => unknown) => void }) {
          build.onResolve({ filter: /^@celesta\.studio\/plugin-kit$/ }, () => ({ path: fromRuntime.resolve('@celesta.studio/plugin-kit') }));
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
  typeCheck([join(source, ambientTypes)], join(out, '.types-check'), { skipLibCheck: false, types: [] });
  const folder = join(source, ambientTypesFolder(ambientTypes));
  rmSync(join(out, 'types'), { recursive: true, force: true });
  mkdirSync(join(out, 'types'), { recursive: true });
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    if (entry.isFile() && entry.name.endsWith('.d.ts')) copyFileSync(join(folder, entry.name), join(out, 'types', entry.name));
  }
}

for (const { source, sourcePath, plugin, licenses, skills, out, manifestPath, previous, dependencies } of plugins) {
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

  let built: Built = { celestaVersion };
  if (plugin.cargoPackage !== undefined) {
    const { cargoPackage } = plugin;
    const cargoToml = join(source, 'Cargo.toml');
    const { targetDirectory, versions } = orFail(() => cargoMetadata(cargoToml, { cwd: source }));
    const cargoVersion = versions.get(cargoPackage);
    if (cargoVersion === undefined) fail(`${cargoToml} is in no workspace with the package ${cargoPackage}`);
    orFail(() => pluginVersion(plugin, cargoVersion, sourcePath));
    const executable = buildExecutable(source, out, cargoPackage, targetDirectory);
    built = { celestaVersion, cargoVersion, executable: { ...kept, ...executable } };
  }
  if (!values['skip-js'] && plugin.module !== undefined) await buildModule(source, out, plugin.module, dependencies);
  // After the module, whose build replaces js/.
  if (!values['skip-js'] && plugin.hooks !== undefined) await buildHooks(source, out, plugin.hooks);
  if (!values['skip-js'] && plugin.ambientTypes !== undefined) copyAmbientTypes(source, out, plugin.ambientTypes);

  rmSync(join(out, 'licenses'), { recursive: true, force: true });
  if (licenses.length > 0) {
    mkdirSync(join(out, 'licenses'));
    for (const { from, name } of licenses) copyFileSync(from, join(out, 'licenses', name));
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
}
