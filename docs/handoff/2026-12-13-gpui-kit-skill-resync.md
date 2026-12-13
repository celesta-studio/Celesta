# gpui-kit Agent Skill resync to v0.13.0 (2026-12-13)

## Specification

PR #1041 raises `gpui-kit` from 0.11 to 0.13 and `gpui-pre` to 0.3.16
(`2026-12-13-gpui-kit-0.13.md`). A review of that PR noted that the vendored
`gpui-kit` Agent Skill under `.agents/skills/gpui-kit/` still documented the
old synchronous `open_window`:

```rust
gpui_kit::open_window(options, cx, |window, cx| { /* ... */ })
    .expect("failed to open window");
```

In 0.13, `gpui_kit::open_window` returns
`Task<Result<(AnyWindowHandle, Entity<V>)>>` (`gpui-pre`'s `App::open_window`
returns `Task<anyhow::Result<WindowHandle<V>>>`). The root view builder must
be `'static`, and dropping the task before it finishes cancels the window, so
the old examples no longer compile.

## Implementation

The skills are vendored with the `skills` CLI (vercel-labs/skills), recorded
in `skills-lock.json`: canonical files in `.agents/skills/<name>/`, with
`.claude/skills/<name>` symlinks to them. Earlier syncs (`d7a8ab8d`,
`b853581b`) took upstream `main` with no pinned commit.

Upstream `longbridge/gpui-kit` updated the skill in its `v0.13.0` release
(commit `24bbe05a83`, "chore: Bump v0.13.0"). `main` has since added
`gpui_kit::driver` and other APIs that 0.13.0 does not have, so this sync
pins the tag instead of following `main`:

```sh
npx -y skills@1.10.1 add longbridge/gpui-kit@v0.13.0 \
  --skill gpui-kit --skill gpui-kit-design-guides -a universal claude-code -y
```

`-a universal` writes `.agents/skills/`, and `claude-code` keeps the
`.claude/skills` symlinks. Passing only `-a claude-code` replaces the
symlinks with copies and leaves `.agents/skills/` as it was; do not do that.

Both skills from the same source were synced together, as before. The lock
entries now record `ref: v0.13.0` and `commit`, so `npx skills update` will
not move them to upstream `main`. To follow a later gpui-kit release, run the
command above with the new tag. CLI 1.10.1 also writes the lock file's keys in
alphabetical order. That reorders every entry, but the other skills' values
are unchanged.

What changed in the skills:

- `gpui-kit`: `open_window` examples in `SKILL.md`, `references/usage.md`,
  `references/coding-guides.md` and `references/gpui/context.md` call
  `.detach_and_log_err(cx)`. `usage.md` states the task return type and the
  cancellation-on-drop rule. Test references open windows with
  `TestAppContext::add_window` or by awaiting `gpui_kit::open_window`. New
  entries: `ResizeHandle`, the `Diff` component, focus-lost restoration, and
  more UI test queries (`find_all`, `click_with_options`, accessibility-label
  queries). Coding-guide links now point to gpui-kit.com.
- `gpui-kit-design-guides`: wording, link and image-cache changes, and new
  rules on English names: link text uses the exact English name of an API,
  component, file or guide, and cross-locale comparison tables keep their
  technical labels in English. Accessibility names and labels may also stay
  in English.

The editor needed only the `open_window` change for 0.13 (`main.rs` and
`about.rs` in #1041). The synced skill covers that change, `detach_and_log_err`
for detaching, and `run_until_parked` before using a window opened in a test.

### Known stale text upstream

Upstream ships these at `v0.13.0`. The vendored files stay as upstream ships
them; fix them upstream, then resync.

Already fixed on upstream `main`, so a later tag picks it up:

- `references/gpui/test-reference.md` (`open_picker`) calls
  `cx.executor().block_test(opening)`. `TestAppContext::executor()` returns a
  `BackgroundExecutor`, and `block_test` is only on `ForegroundExecutor`, so
  it fails with E0599. Upstream `baa7c52a22` (#4414) changed it to
  `cx.foreground_executor()`.

Upstream `main` has the same text:

- `references/usage.md` (Cargo.toml step) still says `gpui-kit = "0.12"`.
  With 0.12, the examples below it (`open_window(..).detach_and_log_err(cx)`
  and the task return type) do not match the API. Use `gpui-kit = "0.13"`.
- `references/gpui/element-best-practices.md` has two test examples that call
  `cx.open_window(Default::default(), ..).unwrap()` inside `cx.update`:
  `test_element_layout` (whose builder `|_, _| ()` also returns no `Entity`)
  and `test_element_click`. Neither compiles on 0.13: `App::open_window`
  returns a task.
- `references/gpui/test-reference.md` (`MyComponent` async examples) awaits
  the `Result` that `WeakEntity::update` returns (`this.update(..).await`),
  which does not compile.
- `references/gpui/test.md` still names "GPUI 0.3.8" for the missing Windows
  headless renderer.

## Checks

- `diff -r` of `.agents/skills/gpui-kit` and
  `.agents/skills/gpui-kit-design-guides` against `skills/` at upstream tag
  `v0.13.0`: identical.
- No `gpui_kit::open_window(..).expect(..)` remains in the skill.
- Signatures compared with the crate sources: `gpui-kit-0.13.0/src/lib.rs`
  (`open_window`) and `gpui-pre-0.3.16/src/app.rs` (`App::open_window`).
- `.claude/skills/gpui-kit` and `.claude/skills/gpui-kit-design-guides` are
  still symlinks into `.agents/skills/`.
