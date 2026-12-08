# @celesta.studio/plugin-kit

Types and helpers for writing the hooks of a [Celesta](https://github.com/celesta-studio/Celesta) plugin.

A plugin's hooks take part in how Celesta bundles a video's entry with
[esbuild](https://esbuild.github.io/): with a `bundler` hook, an entry can
import the plugin's own file formats or virtual modules it generates.

```sh
npm install --save-dev @celesta.studio/plugin-kit esbuild
```

```ts
import { definePlugin } from '@celesta.studio/plugin-kit';
import type { EsbuildPlugin } from '@celesta.studio/plugin-kit';

const palettes: EsbuildPlugin = {
  name: 'palette',
  setup(build) {
    build.onLoad({ filter: /\.palette$/ }, async (args) => ({ contents: '…', loader: 'js' }));
  },
};

export default definePlugin({
  bundler: (options, context) => ({ ...options, plugins: [...(options.plugins ?? []), palettes] }),
});
```

The package gives `definePlugin`, the hook types (`PluginHooks`,
`BundlerHook`, `BundlerContext`), and the esbuild types a hook needs
(`BuildOptions`, `EsbuildPlugin`, `OnLoadResult`, …). `esbuild` is a peer
dependency for its types only: at run time a hook gets Celesta's own esbuild
as `context.esbuild`. Its version follows Celesta's, and a plugin built for a
Celesta minor release gets that release's esbuild.

Which plugins' hooks run, what a hook may not change, and how to ship
declarations for a file format are described in
[Write a plugin](https://celesta.natsuneko.cat/en/docs/plugin-development/#hooks).

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
