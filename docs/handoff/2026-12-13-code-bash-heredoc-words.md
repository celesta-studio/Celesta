# Code: bash words on heredoc opener lines (2026-12-13)

## Specification and implementation

Issue #1047. Since the move to `@twinkleplop/bash` 0.1.10 (#1040, from
0.1.7), `Code` split bash words
again on a heredoc opener line, after the delimiter:
`cat <<'EOF' | Celesta-export --bit-depth 10 file#1` gave `Celesta` `-`
`export` (a builtin), `--` `bit` `-` `depth`, and `file` plus a `#1` comment.
That contradicts what the plugin documents for bash (words stay whole, a word
starting with `-` is one `parameter` token).

bash 0.1.10 tokenizes the rest of an opener line in the `heredoc_rest` state,
which 0.1.7 did not have (review of #1050: it is already in 0.1.8). It has its
own copy of the identifier-range rule and the `-` operator rule. `wordBash` in `plugins/code/js/src/syntax.ts` rewrote those two
rules only in `main`, `cmd_sub` and `conditional`. It happened only for the
delimiters bash 0.1.10 recognizes (`EOF`, `EOT`, `END`, `EOL`, `EOM`,
`HEREDOC`, `_EOF_`, `eof`, bare or quoted) when the line goes on after the
delimiter.

- `syntax.ts` lists the rewritten states in an exported `bashWordStates`
  (`main`, `cmd_sub`, `conditional`, `heredoc_rest`) and builds the grammar
  from it. `heredoc_rest` gets the same treatment as `main`: the word rule
  enters the `word` state, and `-` starts a `flag`. The heredoc body stays
  `string` and the delimiters `keyword`. `bashWordStates` is not exported
  from the package entry. A state missing from the grammar reports
  `Unexpected twinkleplop bash grammar in <state>` instead of a `TypeError`.
- Bash reads a flag only at the start of a word, but the grammar cannot look
  behind, so a `-` right after a quote, a variable, `}` or `=` started a
  `parameter` too: `"$name"-backup.txt` gave a `-backup.txt` flag, as did
  `${dir}-old`, `'a'-b`, `a=-1` and `--o=-x`. This was already so in `main`
  outside heredoc lines (found by Devin's review of #1050). `tokenizeCode` now
  retypes a bash `parameter` token starting with `-` as `identifier` unless the
  character before it is whitespace or one of `|&;()<>`.
- `plugins/code/js/package.json` pins `@twinkleplop/bash`, `json`, `tsx` and
  `typescript` exactly at 0.1.10, as `core` already was. Each language
  release pins an exact core, so a `^` range let weekly lock file maintenance,
  outside the `twinkleplop` Renovate group, move one language alone and leave
  two cores in the runtime closure, which `stage-react-runtime.mjs` refuses
  to flatten. Now only the group pull request moves them.

## Tests

`plugins/code/js/test/code.test.mts`:

- `bash keeps words whole on heredoc opener lines` covers a quoted delimiter
  with a pipe, flag and `#` in a word, a redirect to a hyphenated file name,
  and `<<-` with a flag and a trailing comment.
- `bash reads a flag only at the start of a word` covers the cases above,
  with `|`, `;` and a space still starting flags (`-v`, `cd -`).
- `every bash grammar state with a word rule is either rewritten or left on
  purpose` lists every state of `@twinkleplop/bash`'s raw grammar with any
  `identifier` rule or a rule matching `-` (broader than what `wordBash` looks
  for, so a state with only one of the two rules is caught too) and compares it with `bashWordStates` plus the states
  where upstream's rules stay (`arith`, `arith_group`, `param_exp`); on 0.1.10
  that is the same seven states. The next upstream state with its own copy of
  the word rule fails this test instead of slipping past `wordBash`'s checks,
  which look only at the states it is given.

## Checks

- `pnpm test` in `plugins/code/js` (after `pnpm run build:runtime`): 24 tests
  pass. The heredoc test fails on `main`'s `syntax.ts`.
- `pnpm build` and `pnpm check:examples` in `plugins/code/js`.
- Tokenized, with the fix: a heredoc inside `$(...)` followed by `-` (now a
  `parameter`, as `cd -` is), and `<<JSON` (a delimiter 0.1.10 does not
  recognize; unchanged).
- Rendered one frame of a `Code` block with the three opener lines from the
  test through a source-built `celesta-exporter --frame 0`, with the plugin
  built by `scripts/plugins/build.mts` from `main`'s and this branch's
  `syntax.ts`; the screenshots are in the pull request.
