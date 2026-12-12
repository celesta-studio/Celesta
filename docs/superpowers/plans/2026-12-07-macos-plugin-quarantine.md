# macOS plugin quarantine Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** On macOS, say when a plugin or project was downloaded from the internet (`com.apple.quarantine`), explain a plugin program that fails to start because of it, and document what users and plugin authors can do.

**Architecture:** `from_the_internet` in `celesta-plugin-host` gains a macOS branch that checks the quarantine extended attribute, so the editor's existing dialogs work unchanged. `PluginChild` keeps its program's path and adds one sentence to its start and gone errors when that program is quarantined. Guides (en/ja) and the Skill get the user and author guidance.

**Tech Stack:** Rust (`libc::getxattr`/`setxattr`, already a unix dependency of `celesta-plugin-host`), Markdown docs.

**Spec:** `docs/handoff/2026-12-07-macos-plugin-quarantine.md`

## Global Constraints

- Saved fingerprints must not change: `fingerprint()` is not touched.
- The failure message does not print the `xattr` command; it points to the guide.
- Quarantined means the `com.apple.quarantine` attribute exists, whatever its flags.
- Only the plugin's program is checked for the failure hint, not bundled dylibs.
- Windows (Mark of the Web) and Linux behavior unchanged.
- Rust tests stay in Rust (`cargo test`); `cargo clippy --workspace --all-targets --features runtime-tests -- -D warnings` and `cargo fmt --all -- --check` pass.
- Docs change in both `packages/website/content/en/` and `packages/website/content/ja/`, and in `skills/celesta/references/plugins.md`.

## Review Focus

- A path that does not exist, or a directory: `from_the_internet` returns `false`, no panic (test in Task 1).
- A path with a non-UTF-8 or NUL-free but odd name: `CString` conversion of a path containing NUL returns `false` instead of panicking (test in Task 1).
- A program that is not quarantined and exits at once: the error has no quarantine sentence (test in Task 2).
- A quarantined program that is never executed by the tests: tests must not exec a quarantined file, which could raise a Gatekeeper dialog on the developer's Mac (Task 2 tests the message helper, not a spawn).
- The quarantine sentence appears once, even when `explain` adds the stderr tail (Task 2 test).

---

### Task 1: Detect quarantine on macOS

**Files:**
- Modify: `crates/plugin-host/src/approval.rs:77-93` (`from_the_internet` and its doc comment, module doc lines 8-10)
- Test: same file, `mod tests`

**Interfaces:**
- Produces: `pub fn from_the_internet(path: &Path) -> bool` (unchanged signature; now `true` on macOS for a file with `com.apple.quarantine`).
- Produces: `#[cfg(all(test, target_os = "macos"))] pub(crate) fn set_quarantine(path: &Path)` in `approval.rs`, outside `mod tests`, so `child.rs` tests can use it.

- [ ] **Step 1: Write the failing tests** (`#[cfg(target_os = "macos")]`)

```rust
#[test]
#[cfg(target_os = "macos")]
fn a_quarantined_file_came_from_the_internet() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("program");
    std::fs::write(&file, b"x").unwrap();
    assert!(!from_the_internet(&file));
    set_quarantine(&file); // libc::setxattr with "0081;00000000;Safari;"
    assert!(from_the_internet(&file));
}

#[test]
#[cfg(target_os = "macos")]
fn a_missing_file_did_not_come_from_the_internet() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!from_the_internet(&dir.path().join("missing")));
}
```

- [ ] **Step 2: Run** `cargo test -p celesta-plugin-host a_quarantined_file` — expected FAIL (assertion after `set_quarantine`).

- [ ] **Step 3: Implement** the macOS branch: `#[cfg(target_os = "macos")]` converts the path with `CString::new(path.as_os_str().as_bytes())` (returns `false` on error) and checks `libc::getxattr(path, c"com.apple.quarantine".as_ptr(), null_mut(), 0, 0, 0) >= 0`. The fallback branch becomes `#[cfg(not(any(windows, target_os = "macos")))]`. Update the doc comments to name macOS's quarantine attribute.

- [ ] **Step 4: Run** `cargo test -p celesta-plugin-host` — expected PASS.

- [ ] **Step 5: Commit** `feat(plugin-host): treat macOS quarantine as downloaded from the internet`

### Task 2: Explain a quarantined program that fails

**Files:**
- Modify: `crates/plugin-host/src/child.rs` (`PluginChild` gets `program: PathBuf`; `start_with_stderr` spawn error at ~line 151 and started error at ~line 200; `explain` at ~line 426)
- Test: same file, `mod tests`

**Interfaces:**
- Consumes: `crate::approval::from_the_internet(path: &Path) -> bool`
- Produces: `fn quarantine_note(program: &Path) -> &'static str` (private): `""` when not quarantined, otherwise the sentence with a leading `"; "`:
  `"; macOS may have stopped it because it was downloaded from the internet and is not notarized (see \"Plugins downloaded on macOS\" in Celesta's plugins guide)"`

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_program_that_is_not_quarantined_gets_no_note() {
    let dir = tempfile::tempdir().unwrap();
    let program = script(dir.path(), "exit 0");
    assert_eq!(quarantine_note(&program), "");
}

#[test]
#[cfg(target_os = "macos")]
fn a_quarantined_program_gets_the_note() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("program");
    std::fs::write(&program, b"never run").unwrap();
    crate::approval::set_quarantine(&program);
    assert!(quarantine_note(&program).contains("downloaded from the internet"));
}
```

Plus: the existing test for a script that exits before answering still matches its message exactly, with no note.

- [ ] **Step 2: Run** `cargo test -p celesta-plugin-host quarantine` — expected FAIL (`quarantine_note` not defined).

- [ ] **Step 3: Implement** `quarantine_note`, store `program: executable.to_path_buf()` in `PluginChild`, and append the note to: `could not start {name}: {error}` (both places) and the `"{name} is unavailable: {reason}"` text in `explain`, before the `; it last printed:` tail so it appears once.

- [ ] **Step 4: Run** `cargo test -p celesta-plugin-host` and `cargo clippy -p celesta-plugin-host --all-targets -- -D warnings` — expected PASS, no warnings.

- [ ] **Step 5: Commit** `feat(plugin-host): say when macOS quarantine may have stopped a plugin`

### Task 3: Guides and Skill

**Files:**
- Modify: `packages/website/content/en/docs/05-(more)/05-plugins.md` (line 38 "(Windows)"; new `### Plugins downloaded on macOS` under "Trust and approval", after the `celesta-exporter` example; macOS paragraph in "Write a plugin")
- Modify: `packages/website/content/ja/docs/05-(more)/05-plugins.md` (same places; heading `### macOS でダウンロードしたプラグイン`)
- Modify: `skills/celesta/references/plugins.md` ("Using one" bullet, an Errors row for the new sentence, "Writing one" bullet)

**Content (from the spec, Goals 3):**
- "(Windows)" → "(Windows and macOS)"; the plugin approval note also applies on macOS.
- Users: what `com.apple.quarantine` is; Celesta's Allow does not lift Gatekeeper; registry plugins are downloaded by Celesta and do not carry it; `xattr -dr com.apple.quarantine <folder>` removes it and replaces Gatekeeper's check with the user's trust in the author; the new error sentence.
- Authors: plain `cargo build` on a Mac is ad-hoc signed; `install_name_tool`/`dylibbundler`/`strip` invalidate signatures, re-sign with `codesign --force --sign -`, inner dylibs first, check with `codesign --verify --strict`; cross-compiled binaries may need `rcodesign`; Developer ID signing and notarization for distribution.
- Native `.node` addons in a plugin's module are not supported on macOS (library validation in the bundled Node); pure JS works.

- [ ] **Step 1:** Write the en section and edits.
- [ ] **Step 2:** Write the ja section and edits with the same content.
- [ ] **Step 3:** Update the Skill reference.
- [ ] **Step 4: Run** `pnpm --filter @celesta.studio/website check` — expected success (links and anchors, including `#plugins-downloaded-on-macos`, resolve).
- [ ] **Step 5: Commit** `docs: explain macOS quarantine for plugins`

### Task 4: Verify on this Mac and record

- [ ] **Step 1:** Build a sample plugin, copy it to a temporary folder, mark its program with `xattr -w com.apple.quarantine "0081;$(printf %x $(date +%s));Safari;" <program>`, render a small entry that imports it with `Celesta-export --plugin-dir <folder>`, and record what macOS does and Celesta's message.
- [ ] **Step 2:** Repeat after `xattr -d com.apple.quarantine <program>`; it renders.
- [ ] **Step 3:** Ask the user for a screenshot of the Plugins tab row for a quarantined plugin in the user plugin folder ("Downloaded from the internet.").
- [ ] **Step 4:** Write the results into the handoff note's Checks section; run `cargo test --workspace`, clippy and fmt as in `HANDOFF.md`.
- [ ] **Step 5: Commit** `docs(handoff): record macOS quarantine checks`
