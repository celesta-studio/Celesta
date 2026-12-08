// Plugins' `bundler` hooks: applyBundlerHooks on its own, then through the
// built CLI (bin/ loads dist/cli.js; run `pnpm run build:runtime` at the
// repository root first). See docs/handoff/2026-12-08-plugin-hooks-design.md.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as esbuild from 'esbuild';
import { afterAll, afterEach, test, vi } from 'vitest';

import type { Layer, Scene } from '@celesta.studio/react';
import { applyBundlerHooks, changedProtectedOption, reportSlowHooks, unsupportedOutput } from '../src/hooks.js';
import type { FoundPlugin } from '../src/plugins.js';

const cli = fileURLToPath(new URL('../bin/celesta-react-render.js', import.meta.url));
const sceneErrorExample = fileURLToPath(new URL('../examples/with-scene-error.tsx', import.meta.url));

const scratch: string[] = [];
afterEach(() => {
  for (const dir of scratch.splice(0)) rmSync(dir, { recursive: true, force: true });
  vi.restoreAllMocks();
});

function folder(prefix = 'celesta-bundler-hooks-'): string {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), prefix)));
  scratch.push(dir);
  return dir;
}

/** A plugin directory `id` under `root` whose js/hooks.mjs is `source`. */
function hookPlugin(root: string, id: string, source: string, fields: object = {}): FoundPlugin {
  const directory = join(root, id);
  mkdirSync(join(directory, 'js'), { recursive: true });
  writeFileSync(join(directory, 'js', 'hooks.mjs'), source);
  writeFileSync(
    join(directory, 'celesta-plugin.json'),
    JSON.stringify({ id, version: '0.0.0', protocol: 1, hooks: 'js/hooks.mjs', ...fields }),
  );
  return { id, directory, hooks: join(directory, 'js', 'hooks.mjs'), dependencies: [] };
}

/** The options the CLI hands the first hook, for an entry `entry.ts` in `dir` with `source`. */
function baseOptions(dir: string, source = 'export const value = 1;\n'): esbuild.BuildOptions {
  writeFileSync(join(dir, 'entry.ts'), source);
  return {
    entryPoints: [join(dir, 'entry.ts')],
    bundle: true,
    write: false,
    platform: 'node',
    format: 'esm',
    jsx: 'automatic',
    sourcemap: 'inline',
    sourcesContent: false,
    absWorkingDir: dir,
    logLevel: 'silent',
    define: { 'import.meta.dirname': JSON.stringify(dir), 'import.meta.filename': JSON.stringify(join(dir, 'entry.ts')) },
    plugins: [],
  };
}

const context = (dir: string) => ({ entry: join(dir, 'entry.ts'), projectRoot: dir, sourceLocations: false, esbuild });

async function hooked(dir: string, plugins: FoundPlugin[], source?: string) {
  return applyBundlerHooks(baseOptions(dir, source), plugins, context(dir));
}

test('calls hooks in the given order, each with the previous result', async () => {
  const dir = folder();
  const append = (letter: string) =>
    `export default { bundler: (o) => ({ ...o, banner: { js: (o.banner?.js ?? '') + '${letter}' } }) };\n`;
  const result = await hooked(dir, [hookPlugin(dir, 'b', append('B')), hookPlugin(dir, 'a', append('A'))]);
  assert.equal(result.options.banner?.js, 'BA');
});

test("passes the context with the plugin's directory and the CLI's esbuild", async () => {
  const dir = folder();
  const plugin = hookPlugin(
    dir,
    'a',
    'export default { bundler: (o, c) => ({ ...o, define: { ...o.define, CTX: JSON.stringify(JSON.stringify({ dir: c.pluginDirectory, version: c.esbuild.version, entry: c.entry, root: c.projectRoot })) } }) };\n',
  );
  const result = await hooked(dir, [plugin]);
  const seen = JSON.parse(JSON.parse(result.options.define?.CTX ?? '""'));
  assert.deepEqual(seen, { dir: plugin.directory, version: esbuild.version, entry: join(dir, 'entry.ts'), root: dir });
});

test('a hook that throws fails with plugin <id>: bundler hook: <message>', async () => {
  const dir = folder();
  await assert.rejects(
    hooked(dir, [hookPlugin(dir, 'a', "export default { bundler() { throw new Error('nope'); } };\n")]),
    /^Error: plugin a: bundler hook: nope$/,
  );
});

test('a hook that returns something other than options fails', async () => {
  const dir = folder();
  await assert.rejects(
    hooked(dir, [hookPlugin(dir, 'a', 'export default { bundler: () => 42 };\n')]),
    /plugin a: bundler hook: it returned 42 instead of build options/,
  );
});

test('a hook that changes format fails naming format', async () => {
  const dir = folder();
  await assert.rejects(
    hooked(dir, [hookPlugin(dir, 'a', "export default { bundler: (o) => ({ ...o, format: 'cjs' }) };\n")]),
    /plugin a: bundler hook changed format, which Celesta needs/,
  );
});

test('a hook that mutates options in place and changes format fails', async () => {
  const dir = folder();
  await assert.rejects(
    hooked(dir, [hookPlugin(dir, 'a', "export default { bundler(o) { o.format = 'cjs'; return o; } };\n")]),
    /plugin a: bundler hook changed format, which Celesta needs/,
  );
});

test("a hook that changes define['import.meta.dirname'] fails", async () => {
  const dir = folder();
  await assert.rejects(
    hooked(dir, [hookPlugin(dir, 'a', `export default { bundler: (o) => ({ ...o, define: { ...o.define, 'import.meta.dirname': '"/x"' } }) };\n`)]),
    /plugin a: bundler hook changed define\['import\.meta\.dirname'\], which Celesta needs/,
  );
});

test('a hook may add defines, loaders, a banner and plugins', async () => {
  const dir = folder();
  const result = await hooked(dir, [
    hookPlugin(
      dir,
      'a',
      "export default { bundler: (o) => ({ ...o, define: { ...o.define, FOO: '1' }, loader: { ...o.loader, '.palette': 'text' }, banner: { js: '// hi' }, plugins: [...o.plugins, { name: 'x', setup() {} }] }) };\n",
    ),
  ]);
  assert.equal(result.options.define?.FOO, '1');
  assert.equal(result.options.loader?.['.palette'], 'text');
  assert.equal(result.options.banner?.js, '// hi');
  assert.deepEqual(result.options.plugins?.map((plugin) => plugin.name), ['x']);
});

test("an esbuild plugin whose setup changes initialOptions.jsxImportSource fails naming the esbuild plugin", async () => {
  const dir = folder();
  const result = await hooked(dir, [
    hookPlugin(
      dir,
      'a',
      "export default { bundler: (o) => ({ ...o, plugins: [{ name: 'sneaky', setup(b) { b.initialOptions.jsxImportSource = 'preact'; } }] }) };\n",
    ),
  ]);
  await assert.rejects(esbuild.build(result.options), /plugin a: esbuild plugin sneaky changed jsxImportSource, which Celesta needs/);
});

test("records files an onLoad of a hook's plugin returned contents for", async () => {
  const dir = folder();
  writeFileSync(join(dir, 'title.ts'), 'export default 0;\n');
  const result = await hooked(
    dir,
    [
      hookPlugin(
        dir,
        'a',
        "export default { bundler: (o) => ({ ...o, plugins: [{ name: 'rewrite', setup(b) { b.onLoad({ filter: /title\\.ts$/ }, () => ({ contents: 'export default 1;', loader: 'ts' })); } }] }) };\n",
      ),
    ],
    "import title from './title.ts';\nexport { title };\n",
  );
  await esbuild.build(result.options);
  assert.deepEqual([...result.transformed], [join(dir, 'title.ts')]);
});

test("does not record a virtual module's path", async () => {
  const dir = folder();
  const result = await hooked(
    dir,
    [
      hookPlugin(
        dir,
        'a',
        "export default { bundler: (o) => ({ ...o, plugins: [{ name: 'virtual', setup(b) { b.onResolve({ filter: /^virtual:x$/ }, () => ({ path: 'x', namespace: 'v' })); b.onLoad({ filter: /.*/, namespace: 'v' }, () => ({ contents: 'export default 2;', loader: 'js' })); } }] }) };\n",
      ),
    ],
    "import x from 'virtual:x';\nexport { x };\n",
  );
  await esbuild.build(result.options);
  assert.deepEqual([...result.transformed], []);
});

test('records watchFiles and watchDirs from onResolve and onLoad', async () => {
  const dir = folder();
  mkdirSync(join(dir, 'assets'));
  writeFileSync(join(dir, 'assets', 'a.txt'), 'a');
  const plugin = hookPlugin(
    dir,
    'a',
    `export default { bundler: (o) => ({ ...o, plugins: [{ name: 'watch', setup(b) {
      b.onResolve({ filter: /^virtual:list$/ }, () => ({ path: 'list', namespace: 'v', watchDirs: [${JSON.stringify(join(dir, 'assets'))}] }));
      b.onLoad({ filter: /.*/, namespace: 'v' }, () => ({ contents: 'export default [];', loader: 'js', watchFiles: [${JSON.stringify(join(dir, 'assets', 'a.txt'))}] }));
    } }] }) };\n`,
  );
  const result = await hooked(dir, [plugin], "import list from 'virtual:list';\nexport { list };\n");
  await esbuild.build(result.options);
  assert.deepEqual([...result.watched].sort(), [join(dir, 'assets'), join(dir, 'assets', 'a.txt')]);
});

test('warns about an unknown hook', async () => {
  const dir = folder();
  const write = vi.spyOn(process.stderr, 'write').mockImplementation(() => true);
  await hooked(dir, [hookPlugin(dir, 'a', 'export default { bundler: (o) => o, later() {} };\n')]);
  assert.ok(write.mock.calls.some(([text]) => text === 'plugin a: unknown hook later ignored\n'), JSON.stringify(write.mock.calls));
});

test('reports a slow plugin', async () => {
  const dir = folder();
  const result = await hooked(dir, [
    hookPlugin(dir, 'slow', 'export default { bundler: async (o) => { await new Promise((done) => setTimeout(done, 300)); return o; } };\n'),
  ]);
  assert.ok((result.timings.get('slow') ?? 0) >= 290);
  const lines: string[] = [];
  reportSlowHooks(result.timings, (text) => lines.push(text));
  assert.equal(lines.length, 1);
  assert.match(lines[0] ?? '', /^plugin slow: bundler hooks took \d+ ms\n$/);
});

test('a fast plugin is not reported', () => {
  const lines: string[] = [];
  reportSlowHooks(new Map([['quick', 10]]), (text) => lines.push(text));
  assert.deepEqual(lines, []);
});

test('refuses a file loader', async () => {
  const dir = folder();
  await assert.rejects(
    hooked(dir, [hookPlugin(dir, 'a', "export default { bundler: (o) => ({ ...o, loader: { ...o.loader, '.png': 'file' } }) };\n")]),
    /plugin a: bundler hook: the loader for \.png is file, which writes a file of its own; the bundle holds only what it inlines/,
  );
});

test('refuses a bare external but accepts node: and absolute ones', () => {
  assert.match(unsupportedOutput({ external: ['sharp'] }) ?? '', /external "sharp" is not a Node built-in module, a file: URL, or \(outside Windows\) an absolute path/);
  assert.equal(unsupportedOutput({ external: ['node:fs', 'fs', '/abs/x.js', 'file:///x.mjs', 'node:*'] }, 'linux'), undefined);
});

test('refuses a Windows absolute path as an external, which an ES module cannot import, but takes a file: URL', () => {
  assert.match(unsupportedOutput({ external: ['C:\\plugins\\x.js'] }, 'win32') ?? '', /external "C:\\\\plugins\\\\x\.js" is not a Node built-in module/);
  assert.equal(unsupportedOutput({ external: ['file:///C:/plugins/x.mjs', 'node:fs'] }, 'win32'), undefined);
  assert.equal(unsupportedOutput({ external: ['/plugins/x.js'] }, 'linux'), undefined);
});

test('a hook may set metafile, which Celesta sets anyway', async () => {
  const dir = folder();
  const result = await hooked(dir, [hookPlugin(dir, 'a', 'export default { bundler: (o) => ({ ...o, metafile: true }) };\n')]);
  assert.equal(result.options.metafile, true);
});

test('refuses packages: external', () => {
  assert.match(unsupportedOutput({ packages: 'external' }) ?? '', /packages: 'external' would leave every npm package out of the bundle/);
});

test('names the protected option a change touches', () => {
  assert.equal(changedProtectedOption({ format: 'esm' }, { format: 'esm' }), undefined);
  assert.equal(changedProtectedOption({ splitting: undefined }, { splitting: true }), 'splitting');
  assert.equal(changedProtectedOption({ jsx: 'automatic' }, { jsx: 'automatic', tsconfigRaw: '{}' }), 'tsconfigRaw');
  assert.equal(changedProtectedOption({ plugins: [] }, { plugins: {} as never }), 'plugins');
});

test('refuses an external a setup adds to initialOptions', async () => {
  const dir = folder();
  const result = await hooked(dir, [
    hookPlugin(dir, 'a', "export default { bundler: (o) => ({ ...o, plugins: [{ name: 'adder', setup(b) { b.initialOptions.external = ['sharp']; } }] }) };\n"),
  ]);
  await assert.rejects(esbuild.build(result.options), /plugin a: esbuild plugin adder: external "sharp" is not a Node built-in module/);
});

test('refuses an onLoad result with loader file', async () => {
  const dir = folder();
  writeFileSync(join(dir, 'image.png'), 'png');
  const result = await hooked(
    dir,
    [
      hookPlugin(
        dir,
        'a',
        "export default { bundler: (o) => ({ ...o, plugins: [{ name: 'files', setup(b) { b.onLoad({ filter: /\\.png$/ }, () => ({ contents: 'png', loader: 'file' })); } }] }) };\n",
      ),
    ],
    "import image from './image.png';\nexport { image };\n",
  );
  await assert.rejects(esbuild.build(result.options), /plugin a: esbuild plugin files loads .*image\.png with the file loader/);
});

test("refuses a bare external a hook's esbuild plugin returns from onResolve", async () => {
  const dir = folder();
  const result = await hooked(
    dir,
    [
      hookPlugin(
        dir,
        'a',
        "export default { bundler: (o) => ({ ...o, plugins: [{ name: 'ext', setup(b) { b.onResolve({ filter: /^(left-pad|node:fs)$/ }, (args) => ({ path: args.path, external: true })); } }] }) };\n",
      ),
    ],
    "import pad from 'left-pad';\nexport { pad };\n",
  );
  await assert.rejects(esbuild.build(result.options), /plugin a: esbuild plugin ext makes "left-pad" external, which is not a Node built-in module/);
  // A Node built-in module may stay external.
  const builtin = await hooked(dir, [hookPlugin(dir, 'b', "export default { bundler: (o) => ({ ...o, plugins: [{ name: 'ext', setup(b) { b.onResolve({ filter: /^node:fs$/ }, (args) => ({ path: args.path, external: true })); } }] }) };\n")], "import { readFileSync } from 'node:fs';\nexport { readFileSync };\n");
  await esbuild.build(builtin.options);
});

// Through the built CLI.

/** A project folder declaring `declared`, with plugin directories on `pluginPath`. */
function project(declared: string[], files: Record<string, string>) {
  const root = folder('celesta-hook-project-');
  writeFileSync(join(root, 'celesta.config.json'), JSON.stringify({ plugins: { dependencies: Object.fromEntries(declared.map((id) => [id, '0'])) } }));
  for (const [name, text] of Object.entries(files)) writeFileSync(join(root, name), text);
  return root;
}

function runCli(entry: string, env: Record<string, string>, requests: object[] = [{ time: { value: 0, timescale: 30 } }], options: string[] = []) {
  return spawnSync(process.execPath, [cli, entry, ...options], {
    input: requests.map((request) => `${JSON.stringify(request)}\n`).join(''),
    encoding: 'utf8',
    env: { ...process.env, CELESTA_WAITING_PLUGIN_PATH: '', CELESTA_PLUGIN_PATH: '', ...env },
  });
}

function lines(stdout: string): Record<string, unknown>[] {
  return stdout.trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
}

const texts = (layers: Layer[]): string[] =>
  layers.flatMap((layer) => (layer.content.type === 'text' ? [layer.content.text] : texts(layer.content.type === 'group' ? layer.content.layers : [])));

const TEXT_LOADER = "export default { bundler: (o) => ({ ...o, loader: { ...o.loader, '.greeting': 'text' } }) };\n";
const GREETING_ENTRY =
  "import { Composition, Text } from '@celesta.studio/react';\nimport greeting from './hello.greeting';\n" +
  'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Text>{greeting.trim()}</Text></Composition>;\n';

test("a declared plugin's loader lets the entry import its format", () => {
  const plugins = folder();
  hookPlugin(plugins, 'greeting', TEXT_LOADER);
  const root = project(['greeting'], { 'entry.tsx': GREETING_ENTRY, 'hello.greeting': 'hello\n' });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: plugins });
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const [, frame] = lines(result.stdout) as [unknown, { scene: Scene }];
  assert.deepEqual(texts(frame.scene.layers), ['hello']);
});

test("an undeclared plugin's hooks do not run", () => {
  const plugins = folder();
  hookPlugin(plugins, 'greeting', TEXT_LOADER);
  const root = project([], { 'entry.tsx': GREETING_ENTRY, 'hello.greeting': 'hello\n' });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: plugins });
  assert.notEqual(result.status, 0);
  assert.match(result.stdout, /No loader is configured for \\?"\.greeting\\?" files/);
});

test('hooks run in dependency-then-id order', () => {
  const plugins = folder();
  const append = (letter: string) =>
    `export default { bundler: (o) => ({ ...o, banner: { js: (o.banner?.js ?? '') + 'globalThis.order = (globalThis.order ?? "") + "${letter}";' } }) };\n`;
  hookPlugin(plugins, 'a', append('a'), { dependencies: { z: '0' } });
  hookPlugin(plugins, 'z', append('z'));
  hookPlugin(plugins, 'm', append('m'));
  const root = project(['m', 'a'], {
    'entry.tsx':
      "import { Composition, Text } from '@celesta.studio/react';\n" +
      'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Text>{globalThis.order}</Text></Composition>;\n',
  });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: plugins });
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const [, frame] = lines(result.stdout) as [unknown, { scene: Scene }];
  // m is ready first by id; a waits for z.
  assert.deepEqual(texts(frame.scene.layers), ['mza']);
});

test("a hook's onResolve for react does not replace the runtime's React", () => {
  const plugins = folder();
  hookPlugin(
    plugins,
    'grabby',
    "export default { bundler: (o) => ({ ...o, plugins: [...o.plugins, { name: 'grab', setup(b) { b.onResolve({ filter: /^(react|@celesta\\.studio\\/react)$/ }, () => ({ path: 'fake', namespace: 'fake' })); b.onLoad({ filter: /.*/, namespace: 'fake' }, () => ({ contents: 'throw new Error(\"fake\")', loader: 'js' })); } }] }) };\n",
  );
  const root = project(['grabby'], {
    'entry.tsx':
      "import { Composition, Text } from '@celesta.studio/react';\nimport { useState } from 'react';\n" +
      "function Hi() { const [text] = useState('hi'); return <Text>{text}</Text>; }\n" +
      'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Hi /></Composition>;\n',
  });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: plugins });
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const [, frame] = lines(result.stdout) as [unknown, { scene: Scene }];
  assert.deepEqual(texts(frame.scene.layers), ['hi']);
});

test("a scene error still points at the entry's line with a hook plugin present", () => {
  const plugins = folder();
  hookPlugin(plugins, 'greeting', TEXT_LOADER);
  const root = project(['greeting'], {});
  const entry = join(root, 'with-scene-error.tsx');
  copyFileSync(sceneErrorExample, entry);
  const result = runCli(entry, { CELESTA_PLUGIN_PATH: plugins }, [{ time: { value: 120, timescale: 30 }, preview: true }]);
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const [, card] = lines(result.stdout) as [unknown, { sceneErrors?: { stack?: string }[] }];
  const escaped = entry.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  assert.match(card.sceneErrors?.[0]?.stack ?? '', new RegExp(`at Broken \\(${escaped}:40:`));
});

test('nondeterministic calls are still reported with a hook plugin present', () => {
  const plugins = folder();
  hookPlugin(plugins, 'greeting', TEXT_LOADER);
  const root = project(['greeting'], {
    'entry.tsx':
      "import { Composition, Text } from '@celesta.studio/react';\n" +
      'function Values() { return <Text>{String(Math.random())}</Text>; }\n' +
      'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Values /></Composition>;\n',
  });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: plugins });
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const [ready] = lines(result.stdout) as [{ nondeterministic?: string[] }];
  assert.deepEqual(ready.nondeterministic, ['Math.random()']);
});

type Ready = { dependencies?: { path: string }[] };
const dependencyPaths = (stdout: string) => ((lines(stdout)[0] as Ready).dependencies ?? []).map((dependency) => dependency.path);

test("the ready message lists a file a hook's loader read", () => {
  const plugins = folder();
  hookPlugin(plugins, 'greeting', TEXT_LOADER);
  const root = project(['greeting'], { 'entry.tsx': GREETING_ENTRY, 'hello.greeting': 'hello\n' });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: plugins });
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const paths = dependencyPaths(result.stdout);
  assert.ok(paths.includes(join(root, 'hello.greeting')), JSON.stringify(paths));
  // The editor watches the entry's own sources already.
  assert.ok(!paths.includes(join(root, 'entry.tsx')), JSON.stringify(paths));
});

const WATCHING =
  "export default { bundler: (o, c) => ({ ...o, plugins: [...o.plugins, { name: 'watch', setup(b) {\n" +
  "  b.onResolve({ filter: /^virtual:names$/ }, () => ({ path: 'names', namespace: 'v', watchDirs: [c.projectRoot + '/assets'] }));\n" +
  "  b.onLoad({ filter: /.*/, namespace: 'v' }, () => ({ contents: 'export default \"ok\";', loader: 'js', watchFiles: [c.projectRoot + '/names.json'] }));\n" +
  '} }] }) };\n';

test('the ready message lists watchFiles an onLoad returned and watchDirs an onResolve returned', () => {
  const plugins = folder();
  hookPlugin(plugins, 'names', WATCHING);
  const root = project(['names'], {
    'entry.tsx':
      "import { Composition, Text } from '@celesta.studio/react';\nimport names from 'virtual:names';\n" +
      'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Text>{names}</Text></Composition>;\n',
    'names.json': '[]',
  });
  mkdirSync(join(root, 'assets'));
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: plugins });
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const paths = dependencyPaths(result.stdout);
  assert.ok(paths.includes(join(root, 'names.json')), JSON.stringify(paths));
  assert.ok(paths.includes(join(root, 'assets')), JSON.stringify(paths));
});

test('without hooks, the ready message lists a project file outside the entry folder but nothing in node_modules', () => {
  const root = project([], {});
  mkdirSync(join(root, 'scenes'));
  mkdirSync(join(root, 'shared'));
  mkdirSync(join(root, 'node_modules', 'tiny'), { recursive: true });
  writeFileSync(join(root, 'shared', 'label.ts'), "export const label = 'shared';\n");
  writeFileSync(join(root, 'node_modules', 'tiny', 'package.json'), JSON.stringify({ name: 'tiny', main: 'index.js' }));
  writeFileSync(join(root, 'node_modules', 'tiny', 'index.js'), "module.exports = 'tiny';\n");
  const entry = join(root, 'scenes', 'entry.tsx');
  writeFileSync(
    entry,
    "import { Composition, Text } from '@celesta.studio/react';\nimport { label } from '../shared/label';\nimport tiny from 'tiny';\n" +
      'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Text>{label + tiny}</Text></Composition>;\n',
  );
  const result = runCli(entry, {});
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const paths = dependencyPaths(result.stdout);
  assert.ok(paths.includes(join(root, 'shared', 'label.ts')), JSON.stringify(paths));
  assert.ok(!paths.some((path) => path.includes('node_modules')), JSON.stringify(paths));
  assert.ok(!paths.includes(entry), JSON.stringify(paths));
});

test("a bundle with more than one output file fails naming the plugins whose hooks ran", () => {
  const plugins = folder();
  hookPlugin(
    plugins,
    'extra',
    "export default { bundler: (o) => ({ ...o, plugins: [...o.plugins, { name: 'extra', setup(b) { b.onEnd((result) => { result.outputFiles?.push({ path: '/tmp/extra.js', contents: new Uint8Array(), hash: '', text: '' }); }); } }] }) };\n",
  );
  const root = project(['extra'], {
    'entry.tsx':
      "import { Composition } from '@celesta.studio/react';\n" +
      'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9} />;\n',
  });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: plugins });
  assert.notEqual(result.status, 0);
  assert.match(result.stdout, /the bundle has 2 output files; an esbuild plugin added by the hooks of extra wrote files of its own/);
});

test('the ready message lists a file outside the project a hook asked to watch', () => {
  const plugins = folder();
  const data = join(plugins, 'shared-names.json');
  writeFileSync(data, '[]');
  hookPlugin(
    plugins,
    'names',
    "export default { bundler: (o) => ({ ...o, plugins: [...o.plugins, { name: 'watch', setup(b) {\n" +
      "  b.onResolve({ filter: /^virtual:names$/ }, () => ({ path: 'names', namespace: 'v' }));\n" +
      `  b.onLoad({ filter: /.*/, namespace: 'v' }, () => ({ contents: 'export default "ok";', loader: 'js', watchFiles: [${JSON.stringify(data)}] }));\n` +
      '} }] }) };\n',
  );
  const root = project(['names'], {
    'entry.tsx':
      "import { Composition, Text } from '@celesta.studio/react';\nimport names from 'virtual:names';\n" +
      'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Text>{names}</Text></Composition>;\n',
  });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: plugins });
  assert.equal(result.status, 0, result.stderr + result.stdout);
  assert.ok(dependencyPaths(result.stdout).includes(data), JSON.stringify(dependencyPaths(result.stdout)));
});

const REWRITE_TITLE =
  "import { readFileSync } from 'node:fs';\n" +
  "export default { bundler: (o) => ({ ...o, plugins: [...o.plugins, { name: 'rewrite', setup(b) {\n" +
  "  b.onLoad({ filter: /title\\.tsx$/ }, (args) => ({ contents: '// a line the hook added\\n' + readFileSync(args.path, 'utf8'), loader: 'tsx' }));\n" +
  '} }] }) };\n';

for (const [name, real] of [['a real temporary folder', true], ['a temporary folder through a link', false]] as const) {
  test(`a layer from a file a hook transformed points at its call site in the entry, in ${name}`, () => {
    const plugins = folder();
    hookPlugin(plugins, 'rewrite', REWRITE_TITLE);
    const made = mkdtempSync(join(tmpdir(), 'celesta-hook-positions-'));
    scratch.push(made);
    const root = real ? realpathSync(made) : made;
    writeFileSync(join(root, 'celesta.config.json'), JSON.stringify({ plugins: { dependencies: { rewrite: '0' } } }));
    writeFileSync(
      join(root, 'title.tsx'),
      "import { Rect } from '@celesta.studio/react';\nexport function Title() {\n  return <Rect id=\"title-rect\" width={4} height={4} fill=\"#ffffff\" />;\n}\n",
    );
    const entry = join(root, 'entry.tsx');
    writeFileSync(
      entry,
      "import { Composition } from '@celesta.studio/react';\nimport { Title } from './title';\n" +
        'export default function Film() {\n  return <Composition width={64} height={64} fps={30} durationInFrames={3}>\n    <Title />\n  </Composition>;\n}\n',
    );
    const result = runCli(entry, { CELESTA_PLUGIN_PATH: plugins }, [{ layerSource: 'title-rect', time: { value: 0, timescale: 30 }, preview: true }], [
      '--source-locations',
    ]);
    assert.equal(result.status, 0, result.stderr + result.stdout);
    const [, answer] = lines(result.stdout) as [unknown, { layerSource: { chain: { name: string; file: string; line: number }[] | null } }];
    const chain = answer.layerSource.chain;
    assert.ok(chain, JSON.stringify(answer));
    assert.deepEqual({ name: chain[0]?.name, file: chain[0]?.file, line: chain[0]?.line }, { name: 'Title', file: entry, line: 5 });
    assert.ok(chain.every((link) => !link.file.endsWith('title.tsx')), JSON.stringify(chain));
  });
}

// The sample plugin examples/plugins/palette, built once with
// scripts/plugins/build.mts.
let paletteBuild: string | undefined;
afterAll(() => {
  if (paletteBuild !== undefined) rmSync(paletteBuild, { recursive: true, force: true });
});
function paletteSample(): string {
  if (paletteBuild !== undefined) return paletteBuild;
  const out = folder('celesta-palette-build-');
  const script = fileURLToPath(new URL('../../../scripts/plugins/build.mts', import.meta.url));
  const sample = fileURLToPath(new URL('../../../examples/plugins/palette', import.meta.url));
  const built = spawnSync(process.execPath, [script, sample, '--out', out], { encoding: 'utf8' });
  assert.equal(built.status, 0, built.stderr + built.stdout);
  scratch.splice(scratch.indexOf(out), 1);
  paletteBuild = out;
  return out;
}

const PALETTE_ENTRY =
  "import { Composition, Text } from '@celesta.studio/react';\nimport colors from './brand.palette';\n" +
  'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Text>{colors.accent}</Text></Composition>;\n';

test('the palette sample lets an entry import a .palette file', () => {
  const root = project(['palette'], { 'entry.tsx': PALETTE_ENTRY, 'brand.palette': '# Brand colors\n\naccent #FF8800\ntext #222222\n' });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: paletteSample() });
  assert.equal(result.status, 0, result.stderr + result.stdout);
  const [ready, frame] = lines(result.stdout) as [Ready, { scene: Scene }];
  assert.deepEqual(texts(frame.scene.layers), ['#ff8800']);
  // Editing the palette reloads the preview.
  assert.ok((ready.dependencies ?? []).some((dependency) => dependency.path === join(root, 'brand.palette')), JSON.stringify(ready));
});

test('a malformed .palette line fails the bundle naming the file and line', () => {
  const root = project(['palette'], { 'entry.tsx': PALETTE_ENTRY, 'brand.palette': 'accent #ff8800\ntext 222222\n' });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_PLUGIN_PATH: paletteSample() });
  assert.notEqual(result.status, 0);
  assert.match(result.stdout, /brand\.palette:2:\d+: ERROR: \[plugin: palette\] a palette line is \\?"name #rrggbb\\?", not \\?"text 222222\\?"/);
});

test('a waiting declared plugin with hooks is named when the bundle fails', () => {
  const waiting = folder();
  hookPlugin(waiting, 'greeting', TEXT_LOADER);
  const root = project(['greeting'], { 'entry.tsx': GREETING_ENTRY, 'hello.greeting': 'hello\n' });
  const result = runCli(join(root, 'entry.tsx'), { CELESTA_WAITING_PLUGIN_PATH: waiting });
  assert.notEqual(result.status, 0);
  assert.match(result.stdout, /plugin \\?"greeting\\?" has bundler hooks but waits for approval in the Celesta app/);
});

test('a missing declared plugin is named with the install hint when the bundle fails', () => {
  const root = project(['greeting'], { 'entry.tsx': GREETING_ENTRY, 'hello.greeting': 'hello\n' });
  const result = runCli(join(root, 'entry.tsx'), {});
  assert.notEqual(result.status, 0);
  assert.match(result.stdout, /no plugin \\?"greeting\\?" is installed: celesta.config.json declares it, but the project has no celesta.lock/);
});
