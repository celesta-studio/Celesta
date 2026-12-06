// Exercises the built CLI (bin/ loads dist/cli.js): run `pnpm run
// build:runtime` (repository root) first.
//
// The entry is bundled as an ES module with the npm packages and plugin
// modules it imports. A CommonJS package among them that `require`s Node's
// modules (undici, for one) must still find `require` there.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'vitest';

const cli = fileURLToPath(new URL('../bin/celesta-react-render.js', import.meta.url));

test('an entry that declares its own `require` still loads', () => {
  const dir = mkdtempSync(join(tmpdir(), 'celesta-commonjs-'));
  try {
    const entry = join(dir, 'entry.tsx');
    writeFileSync(
      entry,
      `import { createRequire } from 'node:module';\nimport { Composition } from '@celesta.studio/react';\n` +
        `const require = createRequire(import.meta.url);\nconst width = require('node:path').posix.join('a', 'b').length * 4;\n` +
        `export default () => <Composition width={width} height={10} fps={1} durationInFrames={1} />;\n`,
    );
    const result = spawnSync(process.execPath, [cli, entry], { input: '', encoding: 'utf8' });
    const response = JSON.parse(result.stdout.split(/\r?\n/)[0]) as { error?: string; config?: { width: number } };
    assert.equal(response.error, undefined);
    assert.equal(response.config?.width, 12);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a CommonJS package that requires Node's modules runs in the entry's bundle", () => {
  const dir = mkdtempSync(join(tmpdir(), 'celesta-commonjs-'));
  try {
    const dependency = join(dir, 'node_modules', 'commonjs-dependency');
    mkdirSync(dependency, { recursive: true });
    writeFileSync(join(dependency, 'package.json'), JSON.stringify({ name: 'commonjs-dependency', main: 'index.js' }));
    writeFileSync(
      join(dependency, 'index.js'),
      "const path = require('node:path');\nmodule.exports = { width: path.posix.join('a', 'b').length * 4 };\n",
    );
    const entry = join(dir, 'entry.tsx');
    writeFileSync(
      entry,
      `import { Composition } from '@celesta.studio/react';\nimport { width } from 'commonjs-dependency';\n` +
        `export default () => <Composition width={width} height={10} fps={1} durationInFrames={1} />;\n`,
    );
    const result = spawnSync(process.execPath, [cli, entry], { input: '', encoding: 'utf8' });
    const response = JSON.parse(result.stdout.split(/\r?\n/)[0]) as { error?: string; config?: { width: number } };
    assert.equal(response.error, undefined);
    assert.equal(response.config?.width, 12);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
