// Plugins' `bundler` hooks (`@celesta.studio/plugin-kit`): each plugin a project
// declares that has a hooks module gets the esbuild options the CLI is about
// to bundle the entry with, and returns the options to use. Celesta keeps
// what it needs: a hook, or an esbuild plugin a hook adds, that changes one
// of the protected options, or asks for output the bundle cannot hold, fails
// the bundle naming the plugin. See
// docs/handoff/2026-12-08-plugin-hooks-design.md.

import { realpathSync } from 'node:fs';
import { builtinModules } from 'node:module';
import * as path from 'node:path';
import { pathToFileURL } from 'node:url';

import { KNOWN_HOOKS } from '@celesta.studio/plugin-kit';
import type { BundlerContext, PluginHooks } from '@celesta.studio/plugin-kit';
import type { BuildOptions, OnLoadResult, OnResolveResult, Plugin, PluginBuild } from 'esbuild';

import type { FoundPlugin } from './plugins';

export interface HookResult {
  options: BuildOptions;
  /** Absolute real paths, `file` namespace only, whose contents an onLoad of a hook's esbuild plugin returned. */
  transformed: Set<string>;
  /** Absolute paths from watchFiles and watchDirs of onResolve and onLoad results. */
  watched: Set<string>;
  /**
   * Milliseconds each plugin took, by id: its hook, and the callbacks of the
   * esbuild plugins it added, which keep adding while the bundle builds.
   */
  timings: Map<string, number>;
}

/** The options Celesta needs as it set them; `define` has two keys of its own, below. */
const PROTECTED = [
  'entryPoints',
  'bundle',
  'write',
  'format',
  'platform',
  'absWorkingDir',
  'outfile',
  'outdir',
  'splitting',
  'packages',
  'sourcemap',
  'sourceRoot',
  'sourcesContent',
  'jsx',
  'jsxDev',
  'jsxImportSource',
  'jsxFactory',
  'jsxFragment',
  'tsconfig',
  'tsconfigRaw',
  'inject',
] as const;
const PROTECTED_DEFINES = ['import.meta.dirname', 'import.meta.filename'] as const;

/** The protected options of `options` as text, by the name an error gives them. */
function protectedSnapshot(options: BuildOptions): Map<string, string> {
  const snapshot = new Map<string, string>();
  for (const key of PROTECTED) snapshot.set(key, JSON.stringify(options[key]) ?? 'undefined');
  for (const key of PROTECTED_DEFINES) snapshot.set(`define['${key}']`, JSON.stringify(options.define?.[key]) ?? 'undefined');
  return snapshot;
}

/** The first protected option that differs between `snapshot` and `options`, by name. */
function changedSince(snapshot: Map<string, string>, options: BuildOptions): string | undefined {
  if (options.plugins !== undefined && !Array.isArray(options.plugins)) return 'plugins';
  const now = protectedSnapshot(options);
  for (const [key, value] of snapshot) if (now.get(key) !== value) return key;
  return undefined;
}

/** The first protected option that differs between `before` and `after`, by name (`define['import.meta.dirname']` style). */
export function changedProtectedOption(before: BuildOptions, after: BuildOptions): string | undefined {
  return changedSince(protectedSnapshot(before), after);
}

/** Whether `name` is a Node built-in module, with or without `node:`. */
function isBuiltin(name: string): boolean {
  return name.startsWith('node:') || builtinModules.includes(name);
}

/**
 * Why the CLI cannot use what `options` would make, or undefined: it writes
 * the single output file to a temporary folder, imports it, and removes the
 * folder, so loaders that write files of their own are refused, and so are
 * externals Node would look for from that folder, or cannot import at all
 * (see {@link importableAnywhere}). `platform` is Node's, for tests.
 */
export function unsupportedOutput(options: BuildOptions, platform: NodeJS.Platform = process.platform): string | undefined {
  for (const [extension, loader] of Object.entries(options.loader ?? {})) {
    if (loader === 'file' || loader === 'copy') {
      return `the loader for ${extension} is ${loader}, which writes a file of its own; the bundle holds only what it inlines`;
    }
  }
  if (options.packages === 'external') return "packages: 'external' would leave every npm package out of the bundle";
  for (const name of options.external ?? []) {
    if (!importableAnywhere(name, platform)) return `external ${JSON.stringify(name)} ${NOT_IMPORTABLE}`;
  }
  return undefined;
}

/**
 * Whether an external `name` imports from the temporary folder the bundle
 * runs from: a Node built-in module, a `file:` URL, or, outside Windows, an
 * absolute path. The bundle is an ES module and esbuild leaves an external's
 * specifier as it is, so on Windows `C:\…` would be read as a URL with the
 * scheme `c:`.
 */
function importableAnywhere(name: string, platform: NodeJS.Platform = process.platform): boolean {
  return isBuiltin(name) || name.startsWith('file:') || (platform !== 'win32' && path.posix.isAbsolute(name));
}

const NOT_IMPORTABLE =
  'is not a Node built-in module, a file: URL, or (outside Windows) an absolute path; the bundle is an ES module imported from a temporary folder';

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** The hooks `plugin`'s hooks module exports, checked; a hook name this Celesta does not know is warned about. */
async function loadHooks(plugin: FoundPlugin & { hooks: string }): Promise<PluginHooks> {
  let exported: unknown;
  try {
    exported = ((await import(pathToFileURL(plugin.hooks).href)) as { default?: unknown }).default;
  } catch (error) {
    throw new Error(`plugin ${plugin.id}: its hooks module could not be loaded: ${describe(error)}`);
  }
  if (typeof exported !== 'object' || exported === null) {
    throw new Error(`plugin ${plugin.id}: its hooks module's default export is not an object of hooks`);
  }
  for (const name of Object.keys(exported)) {
    if (!(KNOWN_HOOKS as readonly string[]).includes(name)) process.stderr.write(`plugin ${plugin.id}: unknown hook ${name} ignored\n`);
  }
  const hooks = exported as PluginHooks;
  if (hooks.bundler !== undefined && typeof hooks.bundler !== 'function') {
    throw new Error(`plugin ${plugin.id}: bundler hook is not a function`);
  }
  return hooks;
}

/** `file` with symbolic links resolved, or as it is when it cannot be. */
function real(file: string): string {
  try {
    return realpathSync(file);
  } catch {
    return file;
  }
}

/**
 * `added`, an esbuild plugin plugin `id`'s hook added, made to check what its
 * setup leaves in the options, refuse onLoad results Celesta cannot bundle,
 * record what its callbacks load and watch into `result`, and time them.
 */
function watchedPlugin(added: Plugin, id: string, result: HookResult): Plugin {
  const time = <T>(run: () => Promise<T> | T): Promise<T> => {
    const started = performance.now();
    return Promise.resolve(run()).finally(() => result.timings.set(id, (result.timings.get(id) ?? 0) + performance.now() - started));
  };
  const watch = (found: OnResolveResult | OnLoadResult | null | undefined) => {
    for (const file of [...(found?.watchFiles ?? []), ...(found?.watchDirs ?? [])]) result.watched.add(path.resolve(file));
  };
  return {
    name: added.name,
    async setup(build: PluginBuild) {
      const before = protectedSnapshot(build.initialOptions);
      const wrapped: PluginBuild = Object.create(build);
      wrapped.onResolve = (options, callback) =>
        build.onResolve(options, (args) =>
          time(async () => {
            const found = await callback(args);
            const external = found?.path ?? args.path;
            if (found?.external === true && !importableAnywhere(external)) {
              throw new Error(`plugin ${id}: esbuild plugin ${added.name} makes ${JSON.stringify(external)} external, which ${NOT_IMPORTABLE}`);
            }
            watch(found);
            return found;
          }),
        );
      wrapped.onLoad = (options, callback) =>
        build.onLoad(options, (args) =>
          time(async () => {
            const loaded = await callback(args);
            if (loaded?.loader === 'file' || loaded?.loader === 'copy') {
              throw new Error(
                `plugin ${id}: esbuild plugin ${added.name} loads ${args.path} with the ${loaded.loader} loader, which writes a file of its own; the bundle holds only what it inlines`,
              );
            }
            if (loaded?.contents !== undefined && args.namespace === 'file') result.transformed.add(real(args.path));
            watch(loaded);
            return loaded;
          }),
        );
      await time(() => added.setup(wrapped));
      const changed = changedSince(before, build.initialOptions);
      if (changed !== undefined) throw new Error(`plugin ${id}: esbuild plugin ${added.name} changed ${changed}, which Celesta needs`);
      const unsupported = unsupportedOutput(build.initialOptions);
      if (unsupported !== undefined) throw new Error(`plugin ${id}: esbuild plugin ${added.name}: ${unsupported}`);
    },
  };
}

/**
 * Calls the `bundler` hook of each of `plugins`, in their order, each with
 * the options the one before returned, starting from `options`. Each result
 * is checked as it comes: a protected option changed, or output the bundle
 * cannot hold, fails naming the plugin. The esbuild plugins a hook adds are
 * wrapped (see {@link watchedPlugin}).
 */
export async function applyBundlerHooks(
  options: BuildOptions,
  plugins: FoundPlugin[],
  context: Omit<BundlerContext, 'pluginDirectory'>,
): Promise<HookResult> {
  const result: HookResult = { options, transformed: new Set(), watched: new Set(), timings: new Map() };
  for (const plugin of plugins) {
    if (plugin.hooks === undefined) continue;
    const { bundler } = await loadHooks({ ...plugin, hooks: plugin.hooks });
    if (bundler === undefined) continue;
    const before = protectedSnapshot(result.options);
    const earlier = new Set(result.options.plugins ?? []);
    const started = performance.now();
    let returned: unknown;
    try {
      returned = await bundler(result.options, { ...context, pluginDirectory: plugin.directory });
    } catch (error) {
      throw new Error(`plugin ${plugin.id}: bundler hook: ${describe(error)}`);
    } finally {
      result.timings.set(plugin.id, (result.timings.get(plugin.id) ?? 0) + performance.now() - started);
    }
    if (typeof returned !== 'object' || returned === null || Array.isArray(returned)) {
      throw new Error(`plugin ${plugin.id}: bundler hook: it returned ${JSON.stringify(returned) ?? String(returned)} instead of build options`);
    }
    const next = returned as BuildOptions;
    const changed = changedSince(before, next);
    if (changed !== undefined) throw new Error(`plugin ${plugin.id}: bundler hook changed ${changed}, which Celesta needs`);
    const unsupported = unsupportedOutput(next);
    if (unsupported !== undefined) throw new Error(`plugin ${plugin.id}: bundler hook: ${unsupported}`);
    result.options = {
      ...next,
      plugins: (next.plugins ?? []).map((added) => (earlier.has(added) ? added : watchedPlugin(added, plugin.id, result))),
    };
  }
  return result;
}

/** At or above this many milliseconds a plugin's hooks are reported as slow. */
const SLOW_HOOKS_MS = 250;

/** Writes a line to stderr (or `write`) for each plugin whose hooks took {@link SLOW_HOOKS_MS} or more. */
export function reportSlowHooks(
  timings: Map<string, number>,
  write: (text: string) => void = (text) => process.stderr.write(text),
): void {
  for (const [id, milliseconds] of timings) {
    if (milliseconds >= SLOW_HOOKS_MS) write(`plugin ${id}: bundler hooks took ${Math.round(milliseconds)} ms\n`);
  }
}
