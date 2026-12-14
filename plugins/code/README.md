# code

The `code` plugin: syntax-highlighted code components, imported as `@celesta-plugin/code`. It is
component-only (no process) and is made from the workspace package
[`@celesta-plugin/code`](./js/), whose `src/index.ts` is the
plugin's module. `scripts/plugins/build.mts` bundles that module into one
ES module, `react` and `@celesta.studio/*` left as imports the runtime
serves, and `plugin-release.yml` publishes it to registry.celesta.studio as
the target `any`, at Celesta's version.

The `@celesta.studio/code` import still works: Celesta keeps the package
bundled and warns, naming this plugin. See
[`docs/handoff/2026-11-16-package-plugins.md`](../../docs/handoff/2026-11-16-package-plugins.md).

The package is also published to npm with each release, for the types and
tests of code kept outside Celesta; [`js/README.md`](./js/README.md) is its
npm page.

## Build and try

Building `@celesta.studio/cli` as described in
[CONTRIBUTING.md](../../CONTRIBUTING.md) also builds `@celesta-plugin/code`
and stages its TypeScript support. From the repository root:

```sh
pnpm install
pnpm --dir plugins/code/js run test
pnpm --dir plugins/code/js run check:examples
cargo run -p celesta-editor --release -- plugins/code/js/examples/highlight.tsx
cargo run -p celesta-editor --release -- plugins/code/js/examples/lines.tsx
```

Compositions in the repository, such as those under `examples/<name>`,
import `@celesta-plugin/code` without a dependency too. Other external
packages still need dependencies in the composition's project; general
example dependency setup and a possible `celesta-editor --init` command are
tracked in [#107](https://github.com/celesta-studio/Celesta/issues/107).
