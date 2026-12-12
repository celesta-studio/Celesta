// Stage the TypeScript support directory the editor copies into a project's
// `.celesta/`: the declarations of every Celesta package the runtime serves,
// React's supporting types, Node's globals, and a base tsconfig mapping those
// imports. Entries use the bundled runtime, so projects get matching types
// without an install.
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolvePackageManifest } from '../../../scripts/resolve-package-manifest.mjs';

const source = fileURLToPath(new URL('../', import.meta.url));
const destination = join(source, 'dist', 'project-types');
const modules = join(destination, 'node_modules');
rmSync(destination, { recursive: true, force: true });

const manifest = JSON.parse(readFileSync(join(source, 'package.json'), 'utf8'));
const celesta = Object.keys(manifest.dependencies).filter((name) => name.startsWith('@celesta.studio/'));
// The first-party plugins whose packages are named after them
// (`@celesta-plugin/code`) and that the runtime bundles: an import of one
// that no installed plugin answers is the bundled package
// (packages/cli/src/cli.ts), and its names before the rename were
// `@celesta.studio/<id>` and `@celesta/<id>`.
const bundledPlugins = Object.keys(manifest.dependencies).filter((name) => name.startsWith('@celesta-plugin/'));
// The plugins on their way to repositories of their own (externals/<id>) whose
// `@celesta.studio/<id>` packages the runtime bundles: an import of
// `@celesta-plugin/<id>` that no installed plugin answers is that package.
const bundledExternals = celesta.filter((name) =>
  existsSync(join(source, '..', '..', 'externals', name.slice('@celesta.studio/'.length), 'plugin.json')),
);
// Packages added after the move to `@celesta.studio`, which never had an
// `@celesta/` name to map.
const BORN_SCOPED = new Set(['@celesta.studio/plugin-kit']);

// Declarations and license notices only; the runtime ships the JavaScript.
function copyTypes(name, parent) {
  const packageJson = resolvePackageManifest(name, parent);
  const directory = dirname(packageJson);
  const target = join(modules, name);
  if (statSync(target, { throwIfNoEntry: false })) return;
  const metadata = JSON.parse(readFileSync(packageJson, 'utf8'));
  if (metadata.types && !statSync(join(directory, metadata.types), { throwIfNoEntry: false })?.isFile()) {
    throw new Error(`Missing declarations for ${name}: ${metadata.types}. Build the package before staging project types.`);
  }
  cpSync(directory, target, {
    recursive: true,
    dereference: true,
    filter: (path) => {
      const parts = relative(directory, path).split(sep);
      if (parts.includes('node_modules')) return false;
      const base = parts.at(-1);
      return statSync(path).isDirectory() || base.endsWith('.d.ts') || base === 'package.json' || /^licen[cs]e/i.test(base);
    },
  });
  for (const dependency of Object.keys(metadata.dependencies ?? {})) {
    copyTypes(dependency, directory);
  }
}
for (const name of [...celesta, ...bundledPlugins]) {
  copyTypes(name, source);
}
copyTypes('@types/react', source);
copyTypes('@types/node', source);
// The esbuild types `@celesta.studio/plugin-kit` takes as a peer dependency:
// this runtime's, which plugins' hooks get.
copyTypes('esbuild', source);
// The ambient declarations of the plugins a project declares: Celesta
// rewrites this file with a reference to each (crates/react-bridge/src/project_types.rs).
mkdirSync(join(modules, '@types', 'celesta-plugins'), { recursive: true });
writeFileSync(join(modules, '@types', 'celesta-plugins', 'index.d.ts'), 'export {};\n');

writeJson(join(destination, 'tsconfig.json'), {
  compilerOptions: {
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
    // Only the bundled declarations, so a project's own `@types/node` or
    // `@types/react` of another version cannot collide with them.
    typeRoots: ['./node_modules/@types'],
    types: ['node', 'celesta-plugins'],
    paths: {
      ...Object.fromEntries(celesta.map((name) => [name, [`./node_modules/${name}`]])),
      // The names before the `@celesta.studio` scope, which the runtime
      // still resolves (packages/cli/src/cli.ts), for the packages that had one.
      ...Object.fromEntries(
        celesta
          .filter((name) => !BORN_SCOPED.has(name))
          .map((name) => [name.replace('@celesta.studio/', '@celesta/'), [`./node_modules/${name}`]]),
      ),
      // The bundled plugins' packages by the names they had before.
      ...Object.fromEntries(
        bundledPlugins.flatMap((name) => {
          const id = name.slice('@celesta-plugin/'.length);
          return [`@celesta.studio/${id}`, `@celesta/${id}`].map((old) => [old, [`./node_modules/${name}`]]);
        }),
      ),
      // The bundled externals by their plugin names, an installed plugin first.
      ...Object.fromEntries(
        bundledExternals.map((name) => {
          const id = name.slice('@celesta.studio/'.length);
          return [`@celesta-plugin/${id}`, [`./plugins/${id}`, `./node_modules/${name}`]];
        }),
      ),
      // Other packages' declarations import the core runtime's internals.
      '@celesta.studio/react/internal': ['./node_modules/@celesta.studio/react/dist/internal.d.ts'],
      // Installed content plugins' modules; Celesta copies their declarations
      // into ./plugins/<id>/ (crates/react-bridge/src/project_types.rs). A
      // bundled plugin no installed one answers falls back to its package.
      '@celesta-plugin/*': ['./plugins/*', './node_modules/@celesta-plugin/*'],
      react: ['./node_modules/@types/react'],
      'react/*': ['./node_modules/@types/react/*'],
    },
  },
});

// The editor refreshes a project's copy whenever this stamp differs.
const hash = createHash('sha256');
function hashTree(directory) {
  for (const name of readdirSync(directory).sort()) {
    const path = join(directory, name);
    if (statSync(path).isDirectory()) {
      hashTree(path);
    } else {
      hash.update(relative(destination, path).split(sep).join('/'));
      hash.update('\0');
      hash.update(readFileSync(path));
    }
  }
}
hashTree(destination);
writeJson(join(destination, 'version.json'), { version: manifest.version, hash: hash.digest('hex') });

function writeJson(path, value) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
}
