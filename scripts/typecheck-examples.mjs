// Type-check the examples that have a tsconfig.json. Each one extends
// `./.celesta/tsconfig.json`, so first copy in the support directory the
// editor's `--init` installs, staged by `pnpm run build:runtime` at
// packages/cli/dist/project-types. Unlike `--init`, this writes nothing but
// `.celesta/`, which ignores itself in Git.
//
// An example whose celesta.config.json declares first-party plugins
// (`plugins.dependencies`, such as `code`) gets their declarations in
// `.celesta/plugins/<id>/`, as Celesta copies an installed plugin's: this
// script builds those plugins from plugins/<id> (or externals/<id>, for one
// on its way to its own repository) with scripts/plugins/build.mts
// first, so the check needs no registry download. So does one the example
// imports without declaring it (examples/score, which runs from a
// `--plugin-dir` until the plugin is published).
//
//   node scripts/typecheck-examples.mjs [name...]
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const examples = join(root, 'examples');
const template = join(root, 'packages', 'cli', 'dist', 'project-types');
if (!existsSync(join(template, 'version.json'))) {
  console.error(`Missing ${template}. Run \`pnpm run build:runtime\` first.`);
  process.exit(1);
}
const tsc = join(
  dirname(createRequire(join(root, 'packages', 'cli', 'package.json')).resolve('typescript/package.json')),
  'bin',
  'tsc',
);

const names = process.argv.slice(2);
const targets = names.length
  ? names
  : readdirSync(examples)
      .filter((name) => existsSync(join(examples, name, 'tsconfig.json')))
      .sort();

/** The JSON in the file at `path`. */
function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

/** The registry plugins `project`'s celesta.config.json declares, by id. */
function declaredPlugins(project) {
  const config = join(project, 'celesta.config.json');
  if (!existsSync(config)) return [];
  return Object.keys(JSON.parse(readFileSync(config, 'utf8')).plugins?.dependencies ?? {});
}

/** The `@celesta-plugin/<id>` ids `project`'s sources import. */
function importedPlugins(project) {
  const ids = new Set();
  for (const file of sources(project)) {
    for (const [, id] of readFileSync(file, 'utf8').matchAll(/['"]@celesta-plugin\/([a-z0-9.-]+)['"]/g)) ids.add(id);
  }
  return ids;
}

const samples = join(examples, 'plugins');

/** The folder of the first-party plugin `id`, under plugins/ or externals/; undefined if there is none. */
function firstPartyFolder(id) {
  return ['plugins', 'externals'].map((parent) => join(root, parent, id)).find((folder) => existsSync(join(folder, 'plugin.json')));
}

/** Whether `id` is a first-party plugin under plugins/ or externals/. */
function isFirstParty(id) {
  return firstPartyFolder(id) !== undefined;
}

/** Whether `id` is a sample plugin under examples/plugins/. */
function isSample(id) {
  return existsSync(join(samples, id, 'plugin.json'));
}

/**
 * The first-party plugins `project` declares or imports, by id. A declared
 * sample plugin (one a project locks from its own `plugins/` folder, which
 * holds a build of examples/plugins/<id>) is left to `sampleImports`; a
 * declared id that is neither
 * is kept so the check below reports it.
 */
function firstPartyPlugins(project) {
  const declared = declaredPlugins(project).filter((id) => isFirstParty(id) || !isSample(id));
  const imported = [...importedPlugins(project)].filter((id) => !declared.includes(id) && isFirstParty(id));
  return [...new Set([...declared, ...imported])].sort();
}

/** The `.ts` and `.tsx` files under `dir`, without node_modules and `.celesta`. */
function sources(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    if (entry.name === 'node_modules' || entry.name === '.celesta') return [];
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return sources(path);
    return /\.tsx?$/.test(entry.name) ? [path] : [];
  });
}

/** The sample plugins (examples/plugins/<id>) `project` imports as `@celesta-plugin/<id>`, other than `declared`. */
function sampleImports(project, declared) {
  return [...importedPlugins(project)].filter((id) => !declared.includes(id) && isSample(id)).sort();
}

// Every first-party plugin the examples declare, built once.
const plugins = [...new Set(targets.flatMap((name) => firstPartyPlugins(join(examples, name))))].sort();
for (const id of plugins) {
  if (!isFirstParty(id)) {
    console.error(
      `An example declares the plugin ${id}, which is neither a first-party plugin under plugins/ or externals/ nor a sample under examples/plugins/`,
    );
    process.exit(1);
  }
}
const built = plugins.length ? mkdtempSync(join(tmpdir(), 'celesta-example-plugins-')) : undefined;
if (built) {
  const { status } = spawnSync(
    process.execPath,
    [join(root, 'scripts', 'plugins', 'build.mts'), ...plugins.map((id) => firstPartyFolder(id)), '--out', built],
    { stdio: 'inherit' },
  );
  if (status !== 0) {
    console.error(`Building the plugins ${plugins.join(', ')} failed.`);
    process.exit(1);
  }
  process.on('exit', () => rmSync(built, { recursive: true, force: true }));
}

let failed = 0;
for (const name of targets) {
  const project = join(examples, name);
  if (!existsSync(join(project, 'tsconfig.json'))) {
    console.error(`examples/${name} has no tsconfig.json`);
    failed++;
    continue;
  }
  // The same layout crates/react-bridge/src/project_types.rs installs.
  const support = join(project, '.celesta');
  rmSync(support, { recursive: true, force: true });
  cpSync(template, support, { recursive: true });
  writeFileSync(join(support, '.gitignore'), '# Generated by Celesta and refreshed when Celesta updates.\n*\n');
  // The declarations alone, as crates/react-bridge/src/project_types.rs copies them.
  for (const id of firstPartyPlugins(project)) {
    cpSync(join(built, id, 'js'), join(support, 'plugins', id), {
      recursive: true,
      filter: (source) => !source.endsWith('.js'),
    });
  }
  // A sample plugin from examples/plugins that the example imports is
  // checked from its module's source, which needs no build (its program
  // does, for a render, but not for its types).
  for (const id of sampleImports(project, firstPartyPlugins(project))) {
    cpSync(join(samples, id, 'js'), join(support, 'plugins', id), { recursive: true });
  }
  // Ambient declarations (`ambientTypes`) of the plugins the example declares
  // or imports, referenced from @types/celesta-plugins as Celesta does: a
  // first-party plugin's from its build, a sample's from its source folder.
  const references = [];
  const ambient = [
    ...firstPartyPlugins(project).map((id) => [id, join(built, id), readJson(join(built, id, 'celesta-plugin.json')).ambientTypes]),
    ...[...new Set([...declaredPlugins(project).filter(isSample), ...sampleImports(project, [])])].map((id) => [
      id,
      join(samples, id),
      readJson(join(samples, id, 'plugin.json')).ambientTypes,
    ]),
  ];
  for (const [id, directory, file] of ambient.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) {
    if (typeof file !== 'string') continue;
    const folder = dirname(join(directory, file));
    const into = join(support, 'plugins', id, 'ambient');
    mkdirSync(into, { recursive: true });
    for (const name of readdirSync(folder).filter((name) => name.endsWith('.d.ts'))) cpSync(join(folder, name), join(into, name));
    references.push(`/// <reference path="../../../plugins/${id}/ambient/${basename(file)}" />\n`);
  }
  if (references.length > 0) {
    writeFileSync(join(support, 'node_modules', '@types', 'celesta-plugins', 'index.d.ts'), references.join(''));
  }

  console.log(`examples/${name}`);
  const { status } = spawnSync(process.execPath, [tsc, '--noEmit', '-p', project], { stdio: 'inherit' });
  if (status !== 0) failed++;
}
if (failed) {
  console.error(`${failed} of ${targets.length} examples failed the type check.`);
  process.exit(1);
}
