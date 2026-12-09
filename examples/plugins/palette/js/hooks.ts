// The palette plugin's hooks: its `bundler` hook adds an esbuild plugin that
// loads `.palette` files, so an entry of a project that declares the plugin
// can `import colors from './brand.palette'`.
import { readFile } from 'node:fs/promises';

import { definePlugin } from '@celesta.studio/plugin-kit';
import type { EsbuildPlugin, OnLoadResult } from '@celesta.studio/plugin-kit';

/** A `name #rrggbb` line. */
const LINE = /^([A-Za-z_$][\w$-]*)\s+(#[0-9a-fA-F]{6})$/;

/**
 * A `.palette` file as a module whose default export maps each name to its
 * color, in lowercase: one `name #rrggbb` per line, blank lines and lines
 * starting with `# ` left out. A line that is neither fails the bundle,
 * pointing at it.
 */
export function loadPalette(text: string, file: string): OnLoadResult {
  const colors: Record<string, string> = {};
  for (const [index, raw] of text.split(/\r?\n/).entries()) {
    const line = raw.trim();
    if (line === '' || line.startsWith('# ')) continue;
    const match = LINE.exec(line);
    if (match === null) {
      return {
        errors: [
          {
            text: `a palette line is "name #rrggbb", not ${JSON.stringify(line)}`,
            location: { file, line: index + 1, column: raw.indexOf(line), lineText: raw, length: line.length },
          },
        ],
      };
    }
    colors[match[1]!] = match[2]!.toLowerCase();
  }
  return { contents: `export default Object.freeze(${JSON.stringify(colors)});\n`, loader: 'js' };
}

const palettes: EsbuildPlugin = {
  name: 'palette',
  setup(build) {
    // The file an entry imports, as esbuild found it.
    build.onLoad({ filter: /\.palette$/ }, async (args) => loadPalette(await readFile(args.path, 'utf8'), args.path));
  },
};

export default definePlugin({
  bundler: (options) => ({ ...options, plugins: [...(options.plugins ?? []), palettes] }),
});
