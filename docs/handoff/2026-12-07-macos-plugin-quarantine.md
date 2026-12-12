# macOS: plugins downloaded from the internet (quarantine)

Issue: celesta-studio/Celesta#804 (option B: detect and explain, do not
clear quarantine).

## Intent

A plugin that a user downloads with a browser and installs by hand on macOS
carries `com.apple.quarantine` on its files. Gatekeeper is expected to block
its program when Celesta starts it, unless the program is notarized.
Celesta's own **Allow** does not lift that block. Today the user gets no hint:
the approval dialog says nothing on macOS, and a blocked start shows the
generic `could not start …` or `… is unavailable` error. This change makes
Celesta say what is going on and documents what users and plugin authors can
do about it.

## Goals

1. On macOS, `from_the_internet` (`crates/plugin-host/src/approval.rs`) reports
   `true` for a file that carries `com.apple.quarantine`. The existing UI then
   works on macOS unchanged: the plugin approval rows say "Downloaded from the
   internet." and the project trust dialog says "This project was downloaded
   from the internet."
2. When a plugin program fails to start, or exits before it answers, and that
   program carries `com.apple.quarantine`, the error adds one sentence: macOS
   may have blocked it because it was downloaded from the internet and is not
   notarized, with a pointer to the plugins guide section below.
3. Documentation in `packages/website/content/{en,ja}/docs/05-(more)/05-plugins.md`
   and `skills/celesta/references/plugins.md`:
   - Users: what quarantine is; that registry plugins are downloaded by
     Celesta and do not carry it; what `xattr -dr com.apple.quarantine <folder>`
     does, and that it replaces Gatekeeper's check with the user's own trust in
     the plugin's author.
   - Plugin authors (under "Write a plugin"): a plain `cargo build` on a Mac is
     ad-hoc signed and runs; rewriting load paths or stripping (`install_name_tool`,
     `dylibbundler`, `strip`) invalidates signatures, so re-sign with
     `codesign --force --sign -`, inner dylibs first; cross-compiled binaries
     may need `rcodesign`; to distribute a plugin that runs after a browser
     download without extra steps, sign it with a Developer ID and notarize it.
   - Native addons (`.node`) in a plugin's JS module are not supported on
     macOS: the bundled Node runs with library validation, so an addon signed
     by another team is refused. Pure JS works.
   - The "(Windows)" note on project trust becomes "(Windows and macOS)".

## Non-goals

- Celesta clearing quarantine itself (option C). It would replace Gatekeeper's
  check with Celesta's approval and needs the fingerprint to cover bundled
  dylibs. Decide it in a separate issue after the verification below.
- Changing what the approval fingerprint covers.
- Supporting native addons.
- A CI mode that signs and notarizes without publishing a release.

## Anti-goals

- Saved fingerprints must not change: no user is asked again because of this.
- The error message does not print the `xattr` command. It points to the
  guide, which explains when removing quarantine is safe.

## Approaches considered

- A. Docs only: no risk, but the app still gives no hint when a plugin is
  blocked.
- **B. Docs plus detection (chosen):** reuses `from_the_internet` and the
  existing dialogs, and improves the failure message; no security trade-off.
- C. B plus clearing quarantine on Allow: least friction, but it is a security
  decision and needs a wider fingerprint. Deferred.

## Design

- Detection: on macOS, `getxattr(path, "com.apple.quarantine", NULL, 0, 0, 0)`
  through `libc` (already a unix dependency of `celesta-plugin-host`). The
  file is quarantined when the attribute exists, whatever its flags. Other
  platforms are unchanged (Windows keeps the Mark of the Web check).
- Failure hint: `Child` keeps the program's path. Both the spawn error
  (`could not start …`) and `explain` (process gone) check the program with
  `from_the_internet` and append the sentence when it is `true`. Only the
  program is checked, not bundled dylibs.

## Checks

- `cargo test -p celesta-plugin-host`: on macOS, a test sets the attribute on
  a temporary file with `setxattr` and checks `from_the_internet`; a test
  checks that the failure message gets the sentence for a quarantined program
  and not for one without the attribute.
- Manual, on a Mac: put a locally built sample plugin in a folder, mark its
  program with `xattr -w com.apple.quarantine "0081;$(printf %x $(date +%s));Safari;" <program>`,
  run it with the `celesta` command and `--plugin-dir`, and record what macOS
  does (spawn error, kill, or a Gatekeeper dialog) and the message Celesta
  prints. Repeat after `xattr -d`. Record the result here.
- Manual, in the app (the user takes the screenshot): the approval row for the
  quarantined plugin says "Downloaded from the internet."
- The full check with a notarized DMG in #804 stays open.

### Results (2026-12-07, macOS 26, Apple Silicon, Gatekeeper on)

The exporter was not built for this. A throwaway harness called
`PluginChild::start` and `hello` on `celesta-plugin-flag` (a debug
`cargo build`, linker-signed ad hoc). That is the code path that every
plugin start in Celesta goes through. Each copy was re-signed ad hoc with a
new identifier, so macOS had not seen its code before.

| Copy | Result |
| --- | --- |
| Not quarantined | `hello` answered in 0.4 s (0.02 s on the second run). |
| Quarantined (`0081;…;Safari;`) | `spawn` succeeded, then the process sat in exec. One run hit the 30 s `hello` deadline (`… did not answer \`hello\` within 30 s, so it was stopped; macOS may have stopped it …`). Another was killed after about 30 s (`… its process exited; macOS may have stopped it …`). |
| Quarantine removed again | `hello` answered. |

- Celesta's Allow is not involved here, and `spawn` itself does not fail.
  The block shows up as a hang and then an exit or a timeout. That is why
  the note is on `explain`, which covers both, and not only on the spawn
  error.
- One earlier run behaved differently. It ran from the scratch volume
  (`nosuid`, `noowners`) and used the linker's original signature. There,
  the unquarantined first run timed out, and the quarantined run then
  answered after 16.6 s. It was not repeated on the home volume. Whether
  that copy was approved in a Gatekeeper dialog on screen is not known.
- After review, the note is added only while the program has never
  answered and Celesta did not stop it through its kill handle. The
  attribute stays on a program macOS let run, so a later crash or timeout
  says nothing about Gatekeeper. Tests:
  `a_quarantined_plugin_that_answered_gets_no_note` and
  `a_quarantined_plugin_stopped_through_its_switch_gets_no_note`.
- `cargo test --workspace --no-fail-fast` (3727 passed), `cargo clippy
  --workspace --all-targets --features runtime-tests -- -D warnings` and
  `cargo fmt --all -- --check` pass. The `media::tests::sibling` timing tests
  failed while other builds loaded the machine, and passed when run alone and
  in the full run.
- `pnpm --filter @celesta.studio/website check`: no issues.

### Still open

- The approval row in the app ("Downloaded from the internet.") for a
  quarantined plugin in the user plugin folder. This needs a screenshot
  from a person, because the dev editor GUI does not start from an agent
  shell.
- No real install has confirmed that registry plugins do not carry the
  mark. The claim rests on the code: Celesta writes those files itself,
  and its Info.plist does not set `LSFileQuarantineEnabled`.

## Left to the builder

- Exact wording of the failure sentence and of the guide section, in en and ja.
- Where the new guide section sits (a subsection of "Trust and approval" is
  the likely place).

### Rebase onto main (2026-12-07)

`main` split the plugins guide into pages under
`packages/website/content/{en,ja}/docs/06-(more)/05-(plugins)/`, and
rewrote `skills/celesta/references/plugins.md`. The user-facing part
("Plugins downloaded on macOS", the "(Windows and macOS)" notes) is now in
`01-plugins.md`; the author paragraph on signing and native addons is in
`05-plugin-development.md`. Links to the registry and to the macOS section
now use the new page paths (`/en/docs/plugin-registry/`,
`/en/docs/plugins/#plugins-downloaded-on-macos`, and the `ja` equivalents).
The Skill keeps the same three additions in its new bullet form. The Rust
commits did not change. `pnpm --filter @celesta.studio/website check`
passes; `cargo clippy -p celesta-plugin-host --all-targets -- -D warnings`
passes. `cargo test -p celesta-plugin-host` hit 5 s spawn timeouts in
`media::tests::sibling` (and, on one run, in `child` and `host` tests)
while other builds loaded the machine; the sibling tests pass alone.

### Second rebase onto main (2026-12-10)

`main` added plugin hooks to the "Trust and approval" list in
`01-plugins.md` (en and ja), which conflicted with this branch's edits to
the same two bullets. The resolution keeps main's hooks wording and adds
this branch's two changes to it: "(Windows and macOS)" for projects, and
the sentence that a plugin downloaded from the internet is marked as such
in the question. The other files merged without conflicts. Website check and
clippy pass; `cargo test -p celesta-plugin-host` passes 298/298 (one run
before that failed the timing assertion in
`a_process_left_holding_stderr_does_not_delay_the_diagnostic` under load;
`media.rs` is identical to `main`, and the test passes alone).

### Third rebase onto main (2026-12-12)

`main` added a "3D scene layers can share a space" bullet to
`skills/celesta/references/plugins.md` right where this branch adds the
"macOS signing" bullet. The resolution keeps both, main's first, with
the signing bullet in its final wording (from the review fix). Website
check and clippy pass; `cargo test -p celesta-plugin-host` passes 299/299.
As in the second rebase, the first full run failed only the timing
assertion in `a_process_left_holding_stderr_does_not_delay_the_diagnostic`
(3.0 s against a limit of half `MANIFEST_TIMEOUT`); `media.rs` is identical
to `main`. It has failed once in each of the last two full runs here, never
alone, so it may be load-sensitive when the whole crate runs in parallel.
