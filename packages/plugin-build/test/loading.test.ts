import { spawnSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { expect, it } from 'vitest';

const source = join(resolve(dirname(fileURLToPath(import.meta.url)), '..'), 'src');

// The repository runs these before it installs its packages: CI's list of
// the plugins a change affects reads plugin.json files with manifest.ts, and
// the Linux image builds the FFmpeg plugin with build.ts. So loading them
// may resolve Node's modules and the package's own files, and no package.
it.each(['build.ts', 'manifest.ts'])('loads %s without any package', (file) => {
  const hooks = `
    import { registerHooks } from 'node:module';
    registerHooks({
      resolve(specifier, context, next) {
        if (!/^(node:|\\.|\\/|file:)/.test(specifier)) throw new Error('resolved the package ' + specifier);
        return next(specifier, context);
      },
    });
    await import(${JSON.stringify(pathToFileURL(join(source, file)).href)});
  `;
  const result = spawnSync(process.execPath, ['--input-type=module', '--eval', hooks], { encoding: 'utf8' });
  expect(result.stderr).toBe('');
  expect(result.status).toBe(0);
});
