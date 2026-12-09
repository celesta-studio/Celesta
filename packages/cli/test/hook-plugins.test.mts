// Which plugins' hooks a bundle runs: the plugins the entry's project
// declares (plugins.dependencies, or a folder in plugins.paths), and the
// plugins those depend on, ordered dependencies first, then by id. See
// docs/handoff/2026-12-08-plugin-hooks-design.md.

import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { afterEach, test } from 'vitest';

import { findPlugins, hookPlugins, readProjectPlugins, undeclaredRunHints, waitingHookPlugins } from '../src/plugins.js';

const scratch: string[] = [];
afterEach(() => {
  for (const dir of scratch.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function folder(prefix = 'celesta-hook-plugins-'): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  scratch.push(dir);
  return dir;
}

interface Fields {
  id: string;
  module?: string;
  hooks?: string;
  dependencies?: Record<string, string>;
}

function writeManifest(directory: string, fields: Fields): void {
  mkdirSync(directory, { recursive: true });
  writeFileSync(join(directory, 'celesta-plugin.json'), JSON.stringify({ version: '0.0.0', protocol: 1, ...fields }));
}

/** A directory of plugin directories, one per manifest, each with hooks unless it says `hooks: undefined`. */
function plugins(manifests: Fields[], into = folder()): string {
  for (const manifest of manifests) writeManifest(join(into, manifest.id), { hooks: 'js/hooks.mjs', ...manifest });
  return into;
}

function project(config: object): string {
  const root = folder('celesta-hook-project-');
  writeFileSync(join(root, 'celesta.config.json'), JSON.stringify(config));
  return root;
}

async function ids(pluginPath: string, root: string | undefined): Promise<string[]> {
  const found = await findPlugins(pluginPath);
  const declared = root === undefined ? undefined : await readProjectPlugins(root);
  return (await hookPlugins(found, declared)).map((plugin) => plugin.id);
}

test('reads hooks and dependencies from the manifest', async () => {
  const dir = plugins([{ id: 'a', dependencies: { b: '1', '../bad': '1' } }]);
  const [a] = (await findPlugins(dir)).found;
  assert.equal(a?.hooks, join(dir, 'a', 'js', 'hooks.mjs'));
  assert.deepEqual(a?.dependencies, ['b']);
});

test('a plugin with hooks and no module is found', async () => {
  const dir = plugins([{ id: 'a' }]);
  const { found, skipped } = await findPlugins(dir);
  assert.deepEqual(skipped, []);
  assert.equal(found[0]?.module, undefined);
  assert.equal(found[0]?.hooks, join(dir, 'a', 'js', 'hooks.mjs'));
});

test('rejects a hooks path that leaves the plugin', async () => {
  const dir = plugins([{ id: 'a', hooks: '../hooks.mjs' }]);
  const { found, skipped } = await findPlugins(dir);
  assert.deepEqual(found, []);
  assert.deepEqual(
    skipped.map((plugin) => [plugin.id, plugin.reason]),
    [['a', '"../hooks.mjs" is not a relative path inside the plugin directory']],
  );
});

test('reads a backslash hooks path', async () => {
  const dir = plugins([{ id: 'a', hooks: 'js\\hooks.mjs' }]);
  assert.equal((await findPlugins(dir)).found[0]?.hooks, join(dir, 'a', 'js', 'hooks.mjs'));
});

test('selects declared plugins and their dependencies', async () => {
  const dir = plugins([{ id: 'a', dependencies: { b: '1' } }, { id: 'b', dependencies: { c: '1' } }, { id: 'c' }, { id: 'd' }]);
  const root = project({ plugins: { dependencies: { a: '1' } } });
  assert.deepEqual(await ids(dir, root), ['c', 'b', 'a']);
});

test('leaves out plugins the project does not declare', async () => {
  const dir = plugins([{ id: 'a' }, { id: 'b' }]);
  assert.deepEqual(await ids(dir, project({ plugins: { dependencies: { b: '1' } } })), ['b']);
});

test('leaves out declared plugins without hooks', async () => {
  const dir = plugins([{ id: 'a', hooks: undefined, module: 'js/index.js' }, { id: 'b' }]);
  assert.deepEqual(await ids(dir, project({ plugins: { dependencies: { a: '1', b: '1' } } })), ['b']);
});

test('selects none without a project', async () => {
  const dir = plugins([{ id: 'a' }]);
  assert.deepEqual(await ids(dir, undefined), []);
});

test('selects plugins in a plugins.paths folder', async () => {
  const root = project({ plugins: { paths: ['./plugins'] } });
  const inside = plugins([{ id: 'local' }], join(root, 'plugins'));
  const outside = plugins([{ id: 'other' }]);
  assert.deepEqual(await ids([inside, outside].join(delimiter), root), ['local']);
});

test('selects a plugins.paths plugin reached through a symbolic link', async (context) => {
  const root = project({ plugins: { paths: ['./plugins'] } });
  plugins([{ id: 'local' }], join(root, 'plugins'));
  const link = join(folder(), 'linked');
  try {
    // Windows creates symbolic links only in developer mode or as an administrator.
    symlinkSync(join(root, 'plugins'), link, 'dir');
  } catch {
    context.skip();
  }
  assert.deepEqual(await ids(link, root), ['local']);
  // macOS's temporary folder is /var/…, a link to /private/var/…: either spelling is the same folder.
  assert.deepEqual(await ids(realpathSync(join(root, 'plugins')), root), ['local']);
});

test('does not take plugins-extra/ for plugins/', async () => {
  const root = project({ plugins: { paths: ['./plugins'] } });
  const extra = plugins([{ id: 'extra' }], join(root, 'plugins-extra'));
  assert.deepEqual(await ids(extra, root), []);
});

test('drops plugins.paths entries outside the project', async () => {
  const outside = plugins([{ id: 'other' }]);
  const root = project({ plugins: { paths: ['../', outside, '../other'] } });
  const declared = await readProjectPlugins(root);
  assert.deepEqual(declared?.paths, []);
  assert.deepEqual(await ids(outside, root), []);
});

test('orders dependencies first, then by id', async () => {
  const dir = plugins([{ id: 'z' }, { id: 'm', dependencies: { z: '1' } }, { id: 'a' }]);
  assert.deepEqual(await ids(dir, project({ plugins: { dependencies: { a: '1', m: '1' } } })), ['a', 'z', 'm']);
});

test('ends a dependency cycle in id order', async () => {
  const dir = plugins([
    { id: 'a', dependencies: { b: '1' } },
    { id: 'b', dependencies: { a: '1' } },
  ]);
  assert.deepEqual(await ids(dir, project({ plugins: { dependencies: { a: '1', b: '1' } } })), ['a', 'b']);
  // Whichever of the cycle the project names.
  assert.deepEqual(await ids(dir, project({ plugins: { dependencies: { b: '1' } } })), ['a', 'b']);
});

test('runs a plugin as soon as its dependencies have, by id among those ready', async () => {
  const dir = plugins([{ id: 'b', dependencies: { d: '1' } }, { id: 'c' }, { id: 'd' }]);
  assert.deepEqual(await ids(dir, project({ plugins: { dependencies: { b: '1', c: '1' } } })), ['c', 'd', 'b']);
});

test('a config that is not JSON selects none', async () => {
  const dir = plugins([{ id: 'a' }]);
  const root = folder('celesta-hook-project-');
  writeFileSync(join(root, 'celesta.config.json'), '{');
  assert.deepEqual(await ids(dir, root), []);
});

test('hints at a declared plugin that is missing', async () => {
  const root = project({ plugins: { dependencies: { gone: '1', here: '1' } } });
  const found = await findPlugins(plugins([{ id: 'here' }]));
  const hints = await undeclaredRunHints(found, await findPlugins(''), await readProjectPlugins(root));
  assert.equal(hints.length, 1);
  assert.match(hints[0] ?? '', /^no plugin "gone" is installed: celesta.config.json declares it, but the project has no celesta.lock/);
});

test('hints at a waiting declared plugin with hooks', async () => {
  const root = project({ plugins: { dependencies: { slow: '1', quiet: '1' } } });
  const waiting = await findPlugins(plugins([{ id: 'slow' }, { id: 'quiet', hooks: undefined, module: 'js/index.js' }]));
  const declared = await readProjectPlugins(root);
  assert.deepEqual(
    (await waitingHookPlugins(waiting, declared)).map((plugin) => plugin.id),
    ['slow'],
  );
  assert.deepEqual(await undeclaredRunHints(await findPlugins(''), waiting, declared), [
    'plugin "slow" has bundler hooks but waits for approval in the Celesta app',
  ]);
});
