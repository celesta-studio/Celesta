# npm packages run from their installed folders (2026-12-09)

Follows [`2026-12-06-cli-entry-require.md`](2026-12-06-cli-entry-require.md).

## Problem

The CLI bundled an entry and every npm package it imported into one ES
module, written to a temporary directory. A package copied into that file
lost its location, so after #960 these still failed:

| Package does | Error |
| --- | --- |
| CommonJS `__dirname` | `__dirname is not defined in ES module scope` |
| `new URL('./x', import.meta.url)` | `ENOENT` under the temporary directory |
| `createRequire(import.meta.url)('./x.cjs')` | `Cannot find module './x.cjs'` |
| `require(computedName)`, `require.resolve('pkg')` | `Cannot find module`, from the temporary file |
| `new Worker(new URL('./worker.js', import.meta.url))` | `Cannot find module …/worker.js` |
| `require('./addon.node')` (fsevents, sharp) | esbuild: `No loader is configured for ".node" files` |
| CommonJS `require('react')` | `Cannot find module 'file:///…/react/index.js'` |

The last one was the shared-runtime plugin returning a file URL for a
`require` call; `require` takes a path.

## Change

`packages/cli/src/node-packages.ts` and `loadEntry` in `packages/cli/src/cli.ts`:

- An import from the entry's files (or a plugin module) that resolves to a
  `.js`/`.mjs`/`.cjs`/`.node` file under a `node_modules` directory is
  left out of the bundle. Node.js loads it from its real path:
  - an ES module is an external `import` of its file URL;
  - a CommonJS module, a native addon, or an ES module reached by
    `require()` goes through a small bundled module,
    `module.exports = require("<absolute path>")`, in the
    `celesta-node-require` namespace. The entry's imports of it keep
    esbuild's CommonJS interop, so `import { debounce } from 'lodash'`
    (named imports of `module.exports` properties that Node's own
    CommonJS lexer would not find) still works.
  - ES-module detection follows Node.js: `.mjs`/`.cjs`, else the nearest
    package.json `type`, else module syntax in the file (`import`,
    `export`, `import.meta`, top-level `await`), which esbuild parses
    (`metafile.inputs[…].format`), so comments and strings do not count.
  - The build sets `conditions: []` and `mainFields: ['main']`: esbuild
    otherwise adds the `module` condition and field, which Node.js does
    not read. The entry and the packages Node.js loads then get the same
    file of a package, so one instance, and a `module` file is never
    `require`d as CommonJS.
  - Everything else is bundled as before: the entry's own files, a
    package's TypeScript sources, JSON, text, and packages linked from
    outside a `node_modules` (workspace links resolve to real paths).
- `module.registerHooks` redirects `react`, `react/jsx-runtime`,
  `react/jsx-dev-runtime` (to Celesta's), and `@celesta.studio/*` (and the
  legacy `@celesta/*`) from any module Node.js loads to the CLI's own
  files, so a package's hooks run on the reconciler's React even when the
  project has its own `react` installed (npm installs peer dependencies).
  Node.js 22.15+ has `registerHooks`; the app bundles 26. Without it,
  nothing is externalized and packages are bundled as before.
- The banner's `require` resolves from the entry file, not the temporary
  bundle, and `import.meta.url` in the entry's files is the entry file's
  URL, matching the existing `import.meta.dirname`/`filename` defines.
- The shared-runtime plugin returns a path, not a URL, for `require` calls.
- Clock reads from the externalized packages' folders are still reported
  as the entry's (`setNondeterminismSource`). A package's own
  dependencies are not, whether installed in its own `node_modules`
  (npm's nesting) or elsewhere (hoisted, pnpm's `.pnpm`).
- `process.stdout.write` goes to stderr. A worker's `console` writes to
  the worker's stdout, which Node.js pipes into the parent's
  `process.stdout`; the protocol writes to file descriptor 1 directly.
  `process.stdout` is replaced by a getter returning `process.stderr`
  rather than patched: creating the real stream puts a pipe's descriptor 1
  in non-blocking mode, and `writeLine`'s synchronous writes of a message
  over the pipe's 64 KiB buffer then fail with EAGAIN. A stray write to
  descriptor 1 itself (`fs.writeSync(1, …)`) is still a protocol error.
- `packaging/macos/node-entitlements.plist` adds
  `com.apple.security.cs.disable-library-validation` to the bundled
  Node.js. A Developer ID build signs it with the Hardened Runtime, whose
  library validation refused npm's native addons (another team's
  signature, or none). The Node.js process already runs a project's code
  with full file access, so validation protected little.

The CLI process loads an entry once, so Node's module cache holding the
packages has no reload concern.

## Checks

- `packages/cli/test/node-packages.test.mts` (12 tests): `__dirname`,
  `import.meta.url`, `createRequire`, a computed `require`, a worker that
  logs, CommonJS and ES module hooks on the runtime's React, named imports
  of CommonJS exports, the `module` condition, `type`-less packages
  (top-level `await`, `export` in a comment), nondeterminism reports from
  a package and not from its dependency, and the entry's own
  `import.meta.url` and `require`.
- `packages/cli`: `pnpm test` passes (29 files, 154 tests, 1 skipped).
- By hand (macOS), one entry importing lodash, d3-scale, sharp (native,
  used in `prepare()`), ag-psd, use-debounce (with a local `react`
  installed beside it), date-fns, zod, and nanoid renders with the
  expected values. The fsevents native addon loads too. Native addons are
  not in the Vitest suite because none is portable across CI's systems.
- Library validation, with a copy of Node.js signed ad hoc with
  `--options runtime` and each plist: with the old one, `require` of
  fsevents' `.node` fails with `not valid for use in process: mapping
  process and mapped file …`; with the new one it loads. A Developer ID
  build was not made here.
