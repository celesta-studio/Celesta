import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { afterAll, beforeAll, expect, it } from 'vitest';

const scripts = resolve(dirname(fileURLToPath(import.meta.url)), '..');
let folder: string;
let hooks: string;

// Refuses every package import, leaving Node's modules and files.
beforeAll(() => {
  folder = mkdtempSync(join(tmpdir(), 'celesta-loading-'));
  hooks = join(folder, 'hooks.mjs');
  writeFileSync(
    hooks,
    `import { registerHooks } from 'node:module';
registerHooks({
  resolve(specifier, context, next) {
    if (!/^(node:|\\.|\\/|file:)/.test(specifier)) throw new Error('resolved the package ' + specifier);
    return next(specifier, context);
  },
});
`,
  );
});

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

function load(script: string, args: string[]) {
  return spawnSync(process.execPath, ['--import', pathToFileURL(hooks).href, join(scripts, script), ...args], { encoding: 'utf8' });
}

// CI runs affected.mts before it installs the packages, and the Linux image's
// x264 stage runs build.mts with none installed, so neither may import one.
it('runs build.mts without any package', () => {
  const result = load('build.mts', ['--help']);
  expect(result.stderr).toBe('');
  expect(result.status).toBe(0);
});

it('loads affected.mts without any package', () => {
  // An unknown option stops it once its modules are loaded and it runs.
  const result = load('affected.mts', ['--no-such-option']);
  expect(result.stderr).not.toContain('resolved the package');
  expect(result.stderr).toContain('no-such-option');
});
