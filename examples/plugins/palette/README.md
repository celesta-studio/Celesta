# palette

A sample plugin with hooks only: its `bundler` hook lets an entry import
its own file format. A `.palette` file names colors, one per line:

```text
# Brand colors
accent #ff8800
calm #4aa3df
```

```tsx
import colors from './brand.palette';

<Rect width={100} height={100} fill={colors.accent} />
```

Importing one gives each name's color as `#rrggbb` in lowercase. Blank
lines and lines starting with `# ` are left out; any other line that is not
`name #rrggbb` fails the bundle, pointing at the line.

## How it works

- `plugin.json` names the hooks module (`"hooks": "js/hooks.ts"`), which
  `scripts/plugins/build.mts` builds into `js/hooks.mjs`. Its default export,
  made with `definePlugin` from `@celesta.studio/plugin-kit`, has a `bundler`
  hook that adds an esbuild plugin loading `.palette` files.
- `plugin.json` also names ambient declarations
  (`"ambientTypes": "types/ambient.d.ts"`): `declare module '*.palette'`.
  Celesta puts them in the TypeScript support of every project that declares
  the plugin, so the import above is typed.
- Hooks run only for a plugin the entry's project declares, in
  `celesta.config.json`'s `plugins.dependencies` or by being in one of its
  `plugins.paths` folders. [`demo/`](demo/) is such a project: it takes the
  plugin from `demo/plugins`.

## Try it

```sh
pnpm install && pnpm run build:runtime   # once, at the repository root
node scripts/plugins/build.mts examples/plugins/palette --out examples/plugins/palette/demo/plugins
node scripts/plugins/build.mts plugins/ffmpeg   # the codec plugin, which writes the MP4
cargo run -p celesta-exporter -- --react examples/plugins/palette/demo/demo.tsx palette.mp4 --plugin-dir examples/plugins/palette/demo/plugins --plugin-dir plugins/dist
```

In the Celesta app, open `demo/demo.tsx`, trust the project, and allow the
plugin in the Plugins tab, which says it runs code while bundling.
