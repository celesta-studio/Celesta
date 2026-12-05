# `require` in the CLI's entry bundle (2026-12-06)

## Problem

The CLI bundles an entry, the npm packages it imports, and the plugin
modules it imports into one ES module with esbuild. An ES module has no
`require`. When a CommonJS package in the bundle `require`s one of Node's
modules, esbuild's stand-in throws
`Dynamic require of "node:path" is not supported` as the bundle loads.
undici is one such package, and the OpenAI-compatible speech plugin
(`celesta-studio/celesta-plugin-openai-speech`) bundles it. Its module
failed in `prepare()` with `Dynamic require of "node:assert"`.

## Change

`packages/cli/src/cli.ts` gives the entry's esbuild build a banner that
defines `require` with `createRequire(import.meta.url)`. esbuild's stand-in
uses a `require` when one is in scope. An entry's own top-level `require`
is renamed by esbuild out of the way of the global it references, so the
two do not collide.

Plugin builds (`scripts/plugins/build.mts`) need no banner. Their output is
bundled again into the entry, and it runs only there.

## Checks

- `packages/cli/test/commonjs-require.test.mts`:
  - A CommonJS package in the entry's `node_modules` that `require`s
    `node:path` loads. It failed before the change with the error above.
  - An entry that declares its own `const require = createRequire(…)`
    still loads.
- `packages/cli`: `pnpm test` passes (28 files, 141 tests, 1 skipped).
- The speech plugin's integration test, which builds the plugin with
  `build.mts` and runs a request through its bundled undici in
  `prepare()`, passes with the changed CLI.
