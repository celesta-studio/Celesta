// The hooks a Celesta plugin can give, in the module its plugin.json names as
// `hooks`. Celesta imports that module and calls the hooks its default export
// has; see docs/handoff/2026-12-08-plugin-hooks-design.md.
import type * as esbuild from 'esbuild';

/** The esbuild options the CLI bundles an entry with. */
export type BuildOptions = esbuild.BuildOptions;

// What an esbuild plugin a hook adds is written with, from the esbuild the
// CLI uses, so a plugin needs no esbuild of its own for the types.
export type {
  Loader,
  OnLoadArgs,
  OnLoadResult,
  OnResolveArgs,
  OnResolveResult,
  Plugin as EsbuildPlugin,
  PluginBuild,
} from 'esbuild';

/** What a `bundler` hook is told about the bundle it changes. */
export interface BundlerContext {
  /** The entry's absolute path. */
  entry: string;
  /** The folder with the entry's `celesta.config.json`. */
  projectRoot: string;
  /** The plugin's own directory, for reading its files. */
  pluginDirectory: string;
  /**
   * Whether the bundle is the editor preview's, built with JSX positions
   * (`--source-locations`). Whether frames will be preview or export frames
   * is not known while bundling.
   */
  sourceLocations: boolean;
  /** The CLI's esbuild, so a hook uses the same version and binary. */
  esbuild: typeof esbuild;
}

/**
 * Receives the options the CLI is about to bundle the entry with, as the
 * plugins before this one left them, and returns the options to use.
 */
export type BundlerHook = (options: BuildOptions, context: BundlerContext) => BuildOptions | Promise<BuildOptions>;

/** The default export of a plugin's hooks module. */
export interface PluginHooks {
  bundler?: BundlerHook;
}

/** The hooks this version of Celesta calls; it warns about any other name. */
export const KNOWN_HOOKS = ['bundler'] as const;

/** Returns `hooks`; it exists for the types. */
export function definePlugin<T extends PluginHooks>(hooks: T): T {
  return hooks;
}
