// The first-party plugins the runtime bundles (`@celesta-plugin/code`,
// `@celesta-plugin/components`) through the built CLI (bin/ loads
// dist/cli.js): run `pnpm run build:runtime` (repository root) first. An
// import no plugin answers is the bundled package; an installed or waiting
// plugin, or one the project declares, is not.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, test } from 'vitest';

const cli = fileURLToPath(new URL('../bin/celesta-react-render.js', import.meta.url));

const scratch: string[] = [];
afterEach(() => {
  for (const dir of scratch.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function temporary(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  scratch.push(dir);
  return dir;
}

/** A directory of plugin directories, each `id` with `module` as its js/index.ts. */
function pluginPath(modules: Record<string, string>): string {
  const dir = temporary('celesta-bundled-plugins-');
  for (const [id, module] of Object.entries(modules)) {
    mkdirSync(join(dir, id, 'js'), { recursive: true });
    writeFileSync(join(dir, id, 'js', 'index.ts'), module);
    writeFileSync(join(dir, id, 'celesta-plugin.json'), JSON.stringify({ id, version: '0.0.0', protocol: 1, module: 'js/index.ts' }));
  }
  return dir;
}

interface Response {
  error?: string;
  config?: { width: number };
  legacyImports?: unknown;
}

/** The CLI's first response for `source`, written to `entry.tsx` in `dir` (a new folder by default). */
function load(source: string, options: { plugins?: string; waiting?: string; dir?: string } = {}): Response {
  const dir = options.dir ?? temporary('celesta-bundled-entry-');
  const entry = join(dir, 'entry.tsx');
  writeFileSync(entry, source);
  const { CELESTA_WAITING_PLUGIN_IMPORTS: _, ...env } = process.env;
  const result = spawnSync(process.execPath, [cli, entry], {
    input: '',
    encoding: 'utf8',
    env: { ...env, CELESTA_PLUGIN_PATH: options.plugins ?? pluginPath({}), CELESTA_WAITING_PLUGIN_PATH: options.waiting ?? '' },
  });
  return JSON.parse(result.stdout.split(/\r?\n/)[0]!) as Response;
}

test('the old names of a bundled plugin run its package and warn with the plugin import only', () => {
  const response = load(
    `import { Composition } from '@celesta.studio/react';\n` +
      `import { Badge } from '@celesta.studio/components';\nimport { Code } from '@celesta/code';\n` +
      `export default () => <Composition width={Badge && Code ? 10 : 0} height={10} fps={1} durationInFrames={1} />;\n`,
  );
  assert.equal(response.error, undefined);
  assert.equal(response.config?.width, 10);
  // No `plugin`: nothing needs installing.
  assert.deepEqual(response.legacyImports, [
    { file: 'entry.tsx', specifier: '@celesta.studio/components', current: '@celesta-plugin/components' },
    { file: 'entry.tsx', specifier: '@celesta/code', current: '@celesta-plugin/code' },
  ]);
});

test('an installed plugin with the id of a bundled one is used instead of the bundled package', () => {
  const plugins = pluginPath({ code: `export const Code = () => null;\nexport const marker = 'installed';\n` });
  const response = load(
    `import { Composition } from '@celesta.studio/react';\nimport { marker } from '@celesta-plugin/code';\n` +
      `export default () => <Composition width={marker === 'installed' ? 11 : 10} height={10} fps={1} durationInFrames={1} />;\n`,
    { plugins },
  );
  assert.equal(response.error, undefined);
  assert.equal(response.config?.width, 11);
});

test('a waiting plugin with the id of a bundled one is not replaced by the bundled package', () => {
  const waiting = pluginPath({ components: `export const Badge = () => null;\n` });
  const response = load(
    `import { Composition } from '@celesta.studio/react';\nimport { Badge } from '@celesta-plugin/components';\n` +
      `export default () => <Composition width={Badge ? 10 : 0} height={10} fps={1} durationInFrames={1} />;\n`,
    { waiting: join(waiting, 'components') },
  );
  assert.match(String(response.error), /plugin "components" waits for your approval/);
});

test('a bundled plugin the project declares but has not installed keeps the project hint', () => {
  const root = temporary('celesta-bundled-project-');
  writeFileSync(join(root, 'celesta.config.json'), JSON.stringify({ plugins: { dependencies: { code: '0.1' } } }));
  const response = load(
    `import { Composition } from '@celesta.studio/react';\nimport { Code } from '@celesta-plugin/code';\n` +
      `export default () => <Composition width={Code ? 10 : 0} height={10} fps={1} durationInFrames={1} />;\n`,
    { dir: root },
  );
  assert.match(String(response.error), /no plugin "code" is installed: celesta.config.json declares it/);
});

test('an installed plugin importing an old name is not reported as the project’s legacy import', () => {
  const plugins = pluginPath({
    labels: `import { Badge } from '@celesta.studio/components';\nexport const hasBadge = Badge !== undefined;\n`,
  });
  const response = load(
    `import { Composition } from '@celesta.studio/react';\nimport { hasBadge } from '@celesta-plugin/labels';\n` +
      `export default () => <Composition width={hasBadge ? 10 : 0} height={10} fps={1} durationInFrames={1} />;\n`,
    { plugins },
  );
  assert.equal(response.error, undefined);
  assert.equal(response.config?.width, 10);
  assert.equal(response.legacyImports, undefined);
});

test('a file an installed plugin imports, through a linked plugin folder, is the plugin’s too', () => {
  const plugins = pluginPath({
    labels: `export { hasBadge } from './helper';\n`,
  });
  writeFileSync(join(plugins, 'labels', 'js', 'helper.ts'), `import { Badge } from '@celesta.studio/components';\nexport const hasBadge = Badge !== undefined;\n`);
  // The plugin path names the folder through a link, and with a trailing separator.
  const linked = join(temporary('celesta-bundled-link-'), 'plugins');
  symlinkSync(plugins, linked, 'dir');
  const response = load(
    `import { Composition } from '@celesta.studio/react';\nimport { hasBadge } from '@celesta-plugin/labels';\n` +
      `export default () => <Composition width={hasBadge ? 10 : 0} height={10} fps={1} durationInFrames={1} />;\n`,
    { plugins: `${linked}${sep}` },
  );
  assert.equal(response.error, undefined);
  assert.equal(response.config?.width, 10);
  assert.equal(response.legacyImports, undefined);
});
