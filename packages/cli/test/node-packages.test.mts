// Exercises the built CLI (bin/ loads dist/cli.js): run `pnpm run
// build:runtime` (repository root) first.
//
// The npm packages an entry imports run as Node.js loads them, from their
// own folders: `__dirname`, `import.meta.url`, `require` and workers find
// the package's files, and React is still the runtime's.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'vitest';

const cli = fileURLToPath(new URL('../bin/celesta-react-render.js', import.meta.url));

type Line = { error?: string; config?: { width: number }; nondeterministic?: string[] };

/** Writes `files` (paths relative to a new project folder) and runs `entry.tsx` there. */
function run(files: Record<string, string>, input = ''): Line[] {
  const dir = mkdtempSync(join(tmpdir(), 'celesta-node-packages-'));
  try {
    for (const [file, contents] of Object.entries(files)) {
      mkdirSync(join(dir, file, '..'), { recursive: true });
      writeFileSync(join(dir, file), contents);
    }
    const result = spawnSync(process.execPath, [cli, join(dir, 'entry.tsx')], { input, encoding: 'utf8' });
    return result.stdout.trim().split(/\r?\n/).map((line) => JSON.parse(line) as Line);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** The package `name` with the given files, beside a package.json with `manifest`. */
function pkg(name: string, files: Record<string, string>, manifest: object = {}): Record<string, string> {
  const entries = Object.entries(files).map(([file, contents]) => [`node_modules/${name}/${file}`, contents]);
  return Object.fromEntries([[`node_modules/${name}/package.json`, JSON.stringify({ name, main: 'index.js', ...manifest })], ...entries]);
}

/** An entry whose composition is `width` (an expression) wide. */
function entry(imports: string, width: string): Record<string, string> {
  return {
    'entry.tsx':
      `import { Composition } from '@celesta.studio/react';\n${imports}\n` +
      `export default () => <Composition width={${width}} height={10} fps={1} durationInFrames={1} />;\n`,
  };
}

function width(files: Record<string, string>): number | undefined {
  const [response] = run(files);
  assert.equal(response.error, undefined);
  return response.config?.width;
}

test("a CommonJS package reads its own files through __dirname", () => {
  assert.equal(width({
    ...pkg('reads-dirname', {
      'data.txt': 'abc',
      'index.js': "module.exports = require('node:fs').readFileSync(require('node:path').join(__dirname, 'data.txt'), 'utf8').length;",
    }),
    ...entry("import length from 'reads-dirname';", 'length'),
  }), 3);
});

test('an ES module package reads its own files through import.meta.url', () => {
  assert.equal(width({
    ...pkg('reads-url', {
      'data.txt': 'abcd',
      'index.js': "import fs from 'node:fs';\nexport default fs.readFileSync(new URL('./data.txt', import.meta.url), 'utf8').length;",
    }, { type: 'module' }),
    ...entry("import length from 'reads-url';", 'length'),
  }), 4);
});

test('an ES module package requires its own files through createRequire', () => {
  assert.equal(width({
    ...pkg('creates-require', {
      'side.cjs': 'module.exports = 5;',
      'index.js': "import { createRequire } from 'node:module';\nexport default createRequire(import.meta.url)('./side.cjs');",
    }, { type: 'module' }),
    ...entry("import five from 'creates-require';", 'five'),
  }), 5);
});

test('a CommonJS package requires a package by a computed name', () => {
  assert.equal(width({
    ...pkg('six', { 'index.js': 'module.exports = 6;' }),
    ...pkg('computed-require', { 'index.js': "const name = ['s', 'i', 'x'].join('');\nmodule.exports = require(name);" }),
    ...entry("import six from 'computed-require';", 'six'),
  }), 6);
});

test("a package starts a worker from its own folder, and the worker's logs stay off the protocol", () => {
  assert.equal(width({
    ...pkg('starts-worker', {
      'worker.js': "import { parentPort } from 'node:worker_threads';\nconsole.log('worker diagnostic');\nparentPort.postMessage(7);",
      'index.js':
        "import { Worker } from 'node:worker_threads';\n" +
        "export default await new Promise((resolve, reject) => {\n" +
        "  const worker = new Worker(new URL('./worker.js', import.meta.url));\n" +
        "  worker.on('message', (value) => { resolve(value); worker.terminate(); });\n" +
        "  worker.on('error', reject);\n" +
        "});",
    }, { type: 'module' }),
    ...entry("import seven from 'starts-worker';", 'seven'),
  }), 7);
});

test("packages' hooks run on the runtime's React, from CommonJS and ES modules", () => {
  assert.equal(width({
    ...pkg('commonjs-hook', { 'index.js': "const { useMemo } = require('react');\nmodule.exports = () => useMemo(() => 4, []);" }),
    ...pkg('module-hook', { 'index.js': "import { useState } from 'react';\nexport default () => useState(5)[0];" }, { type: 'module' }),
    'entry.tsx':
      "import { Composition } from '@celesta.studio/react';\nimport useFour from 'commonjs-hook';\nimport useFive from 'module-hook';\n" +
      'export default () => <Composition width={useFour() + useFive()} height={10} fps={1} durationInFrames={1} />;\n',
  }), 9);
});

test("named imports of a CommonJS package's exports still work", () => {
  assert.equal(width({
    ...pkg('named-exports', { 'index.js': "module.exports = { twice: (value) => value * 2, [['ten'][0]]: 10 };" }),
    ...entry("import { twice, ten } from 'named-exports';", 'twice(ten)'),
  }), 20);
});

test('the entry gets the file Node.js would, not the `module` condition', () => {
  assert.equal(width({
    ...pkg('conditional', {
      'esm/index.js': 'export default 1;',
      'index.cjs': 'module.exports = 2;',
    }, { type: 'commonjs', exports: { module: './esm/index.js', default: './index.cjs' } }),
    ...pkg('requires-conditional', { 'index.js': "module.exports = require('conditional');" }),
    ...entry(
      "import direct from 'conditional';\nimport indirect from 'requires-conditional';",
      'direct === indirect ? direct : 0',
    ),
  }), 2);
});

test('a package without `type` is an ES module when Node.js parses one', () => {
  assert.equal(width({
    ...pkg('awaits', { 'index.js': 'const value = await Promise.resolve(3); export default value;' }),
    ...pkg('commented', { 'index.js': '/*\nexport default 0;\n*/\nmodule.exports = { four: 4 };' }),
    ...entry("import three from 'awaits';\nimport { four } from 'commented';", 'three + four'),
  }), 7);
});

test("a package's clock reads in a frame are reported as the entry's", () => {
  const [ready] = run({
    ...pkg('random', { 'index.js': 'module.exports = () => Math.random();' }),
    'entry.tsx':
      "import { Composition, Text } from '@celesta.studio/react';\nimport random from 'random';\n" +
      'const Value = () => <Text>{String(random())}</Text>;\n' +
      'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Value /></Composition>;\n',
  });
  assert.equal(ready.error, undefined);
  assert.deepEqual(ready.nondeterministic, ['Math.random()']);
});

test("a package's own dependency's clock reads are not reported", () => {
  const [ready] = run({
    ...pkg('outer', { 'index.js': "module.exports = require('inner');" }),
    ...pkg('outer/node_modules/inner', { 'index.js': 'module.exports = () => Math.random();' }),
    'entry.tsx':
      "import { Composition, Text } from '@celesta.studio/react';\nimport random from 'outer';\n" +
      'const Value = () => <Text>{String(random())}</Text>;\n' +
      'export default () => <Composition width={8} height={8} fps={30} durationInFrames={9}><Value /></Composition>;\n',
  });
  assert.equal(ready.error, undefined);
  assert.equal(ready.nondeterministic, undefined);
});

test("the entry's import.meta.url and require name its own folder", () => {
  assert.equal(width({
    'data.txt': 'abcdefghijk',
    ...pkg('eleven', { 'index.js': 'module.exports = 11;' }),
    ...entry(
      "import { readFileSync } from 'node:fs';\nconst name = ['ele', 'ven'].join('');",
      "readFileSync(new URL('./data.txt', import.meta.url), 'utf8').length + require(name) - 11",
    ),
  }), 11);
});
