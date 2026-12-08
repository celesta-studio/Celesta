// The npm packages an entry imports run as Node.js loads them, from where
// they are installed, and are not copied into the entry's bundle.
//
// The bundle is written to a temporary directory, and a module copied into
// it loses its location: its `__dirname` is not defined, `import.meta.url`
// names the temporary file, `require` and `createRequire(import.meta.url)`
// resolve from there, a worker's `new URL('./worker.js', import.meta.url)`
// is missing, and a native addon (`.node`) cannot be bundled at all. Loaded
// by Node.js from its own directory, a package sees what it would see in any
// Node.js program.
//
// React and the Celesta packages must still be the runtime's own instances
// (see `loadEntry`), so a resolve hook sends a package's imports of them to
// the copies this CLI loads. `module.registerHooks` is that hook: Node.js
// 22.15 and later have it, and the app's Node.js does. Without it the
// packages are bundled as before.

import * as fs from 'node:fs';
import * as nodeModule from 'node:module';
import * as path from 'node:path';
import { pathToFileURL } from 'node:url';

/** The esbuild namespace of the modules that `require` a package's file. */
export const NODE_REQUIRE_NAMESPACE = 'celesta-node-require';

/** How Node.js loads a file of an installed package. */
export type PackageFileFormat = 'module' | 'commonjs' | 'addon';

/**
 * Sends every import of a shared module, from any module Node.js loads, to
 * `resolveShared`'s file; false when this Node.js has no synchronous module
 * hooks, and nothing is registered.
 */
export function shareRuntimeModules(resolveShared: (specifier: string) => string | undefined): boolean {
  const { registerHooks } = nodeModule as Partial<typeof nodeModule>;
  if (typeof registerHooks !== 'function') return false;
  registerHooks({
    resolve(specifier, context, nextResolve) {
      const shared = resolveShared(specifier);
      return shared === undefined
        ? nextResolve(specifier, context)
        : { url: pathToFileURL(shared).href, shortCircuit: true };
    },
  });
  return true;
}

/**
 * How Node.js loads `file` when it is a JavaScript file or native addon of
 * an installed package (under a `node_modules` directory); undefined for
 * any other file, which esbuild bundles (the entry's own files, a package's
 * TypeScript sources, JSON, text).
 */
export async function packageFileFormat(file: string, esbuild: typeof import('esbuild')): Promise<PackageFileFormat | undefined> {
  if (!file.split(/[\\/]/).includes('node_modules')) return undefined;
  switch (path.extname(file)) {
    case '.node':
      return 'addon';
    case '.mjs':
      return 'module';
    case '.cjs':
      return 'commonjs';
    case '.js': {
      const type = packageType(path.dirname(file));
      if (type === 'module' || type === 'commonjs') return type;
      // No `type`: Node.js runs a file with module syntax (`import`,
      // `export`, `import.meta`, top-level `await`) as an ES module, and
      // esbuild's parser finds the same syntax.
      return (await moduleSyntax(file, esbuild)) ? 'module' : 'commonjs';
    }
    default:
      return undefined;
  }
}

/** Whether `file` has ES module syntax, as esbuild parses it. */
async function moduleSyntax(file: string, esbuild: typeof import('esbuild')): Promise<boolean> {
  try {
    const { metafile } = await esbuild.build({
      entryPoints: [file],
      bundle: false,
      write: false,
      metafile: true,
      platform: 'node',
      logLevel: 'silent',
    });
    return Object.values(metafile.inputs).some((input) => input.format === 'esm');
  } catch {
    // A file esbuild cannot parse is left to Node.js to report.
    return false;
  }
}

/** The `type` of the package.json nearest `directory`, as Node.js reads it. */
function packageType(directory: string): unknown {
  for (let dir = directory; ; dir = path.dirname(dir)) {
    const manifest = path.join(dir, 'package.json');
    if (fs.existsSync(manifest)) {
      try {
        return (JSON.parse(fs.readFileSync(manifest, 'utf8')) as { type?: unknown }).type;
      } catch {
        return undefined;
      }
    }
    if (path.basename(dir) === 'node_modules' || path.dirname(dir) === dir) return undefined;
  }
}

/**
 * The directory of the installed package `file` belongs to: the folder
 * after its last `node_modules`, with its scope.
 */
export function packageDirectory(file: string): string {
  const parts = file.split(path.sep);
  const index = parts.lastIndexOf('node_modules');
  const end = parts[index + 1]?.startsWith('@') ? index + 3 : index + 2;
  return parts.slice(0, end).join(path.sep);
}

/** A module that `require`s `file` and exports what it exports. */
export function requireSource(file: string): string {
  return `module.exports = require(${JSON.stringify(file)});\n`;
}
