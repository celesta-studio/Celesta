# twinkleplop as one Renovate group (2026-12-13)

## Specification and implementation

Renovate opened one pull request per `@twinkleplop/*` package (#932 bash,
#933 json, #1003 tsx, #1004 typescript, each to 0.1.10). Every one failed the
Test and Plugins jobs on all three systems with:

```
Error: Cannot flatten conflicting versions of @twinkleplop/typescript
  at copyPackage (scripts/stage-react-runtime.mjs:21)
```

The language packages pin exact versions of their siblings:
`@twinkleplop/tsx@0.1.10` needs `@twinkleplop/core@0.4.1` and
`@twinkleplop/typescript@0.1.10`, while `plugins/code/js` pinned
`@twinkleplop/core@0.3.1` and the other languages at 0.1.7. Bumping one
package puts two versions of another in the CLI's runtime closure, which
`stage-react-runtime.mjs` refuses to flatten.

- `renovate.json` adds a `twinkleplop` group for `@twinkleplop/**` with
  `separateMajorMinor: false`, so core and every language move in one pull
  request, as the other lockstep families (oxc, wgpu, Remotion) do.
- `plugins/code/js/package.json` moves to `@twinkleplop/core@0.4.1` (still an
  exact pin, since `syntax.ts` rewrites the bash grammar through
  `@twinkleplop/core/compile`) and `^0.1.10` for bash, json, tsx and
  typescript. The lockfile changes only those entries. The four languages are
  now pinned exactly too; see
  [`2026-12-13-code-bash-heredoc-words.md`](2026-12-13-code-bash-heredoc-words.md).

core 0.4 adds open (streaming) input, `range` rendering and `stable_end`;
Celesta tokenizes the complete source, so none of it is used. `wordBash`'s
assumptions about the bash grammar's rules still hold in 0.1.10, but since
0.1.7 the grammar has also gained the `heredoc_rest` state with its own copy of
the rules, which this change missed; see
[`2026-12-13-code-bash-heredoc-words.md`](2026-12-13-code-bash-heredoc-words.md).

Whether to keep twinkleplop was weighed at the same time. It stays: its
published comparison (Node 22, 2026-10) tokenizes TypeScript at 9 to 19 MB/s,
JSON at 72 to 109 MB/s and bash at 16 to 47 MB/s, well ahead of Shiki and
Prism, and `Code` memoizes tokens per source. A tree-sitter tokenizer would run
in the Node bridge as WASM or an N-API addon for no speed gain on code of this
size; its case is accuracy and more languages. Zed's queries in
`crates/languages` are GPL-3.0-or-later and cannot ship in this MIT OR
Apache-2.0 plugin; arborium (MIT OR Apache-2.0) is the candidate if more
languages are needed.

## Checks

- `pnpm test` in `plugins/code/js`: 21 tests pass, including the source and
  packaged CLI tests that stage the runtime with `stage-react-runtime.mjs`
  (after `pnpm run build:runtime`) and the license test over every bundled
  `@twinkleplop` package.
- `pnpm test` in `externals/aivis-speech/js`, the test that failed in the
  Renovate pull requests: 16 pass.
- Tokenized every tracked `.ts`, `.mts`, `.tsx`, `.json` and `.sh` file (1,476
  files, 6.2 MB) with the old (core 0.3.1, languages 0.1.7) and new builds of
  `syntax.js`: 1,472 give identical tokens. The other four are TypeScript
  arrow parameters inside `if (...)`, such as `(plugin) =>`, which 0.1.7 read
  as `plug` plus the keyword `in` and 0.1.10 reads as one `parameter`. The
  same parameter outside an `if` condition, such as
  `xs.some((plugin) => plugin.id)`, still splits in 0.1.10; that is an
  upstream bug, so no test pins either behaviour. Tokenizing time is the same
  within noise.
- `renovate.json` parses as JSON.
