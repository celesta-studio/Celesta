# Plugin Agent Skills (2026-12-06)

A plugin can ship Agent Skills. Celesta copies those of a project's locked
plugins into the project's `.claude/skills/` and `.agents/skills/`, and the
MCP `read_docs` tool serves them. The design is
[`2026-12-06-plugin-agent-skills-design.md`](2026-12-06-plugin-agent-skills-design.md);
this note records what was built, what was decided while building it, and
what is left. Only phase 1 of the design is done (see "Phase 2").

## Specification

- Manifest: `"skills": ["skills/<name>", …]` in `celesta-plugin.json`, each
  a folder (relative to the manifest) with a `SKILL.md`. Source `plugin.json`
  lists them the same way.
- `SKILL.md` front matter: `name` and `description`, each a single-line value
  (a `>-` or `|` block is an error; this keeps the parser small). The build
  (`scripts/plugins/skills.mts`) and `read_skill` reject the same block
  scalar headers, `[>|][+-]?\d*[+-]?`, so a hand-written manifest cannot
  get `>-` read as a description. `name` is
  lowercase ASCII letters, digits, and `-`, at most 64 characters, and equals
  the folder's name. First-party names are `celesta-<id>`.
- Copies carry `.celesta-skill.json`: `{"plugin", "version", "hash", "name"}`.
  The hash covers the copied files, with path separators and `\r\n`
  normalized so a Windows checkout with `core.autocrlf` still reads as
  unmodified. The marker is excluded. `name` is the folder the copy was
  written to: a marker whose `name` is missing or differs from its folder's
  name (a user's `cp -r` of a copy) does not make the folder Celesta's.
- Targets, in this order: `.claude/skills`, `.agents/skills`, under
  `celesta_plugin_host::project_root`. Automatic sync writes into a target
  only when `.claude/` or `.agents/` exists; `celesta skills sync` creates
  `.claude/skills` when neither does. `"agentSkills": false` in
  `celesta.config.json` turns off automatic sync only. `celesta skills list`
  with neither folder reports each skill as `not synced` in
  `.claude/skills`, the target `celesta skills sync` would create.
- Change lines: `added <name> (<id> <version>) to <target>`,
  `updated <name> (<id> <version>) in <target>`, `removed <name> from <target>`.
- A failed automatic sync prints `could not sync agent skills: <reason>` as a
  warning and never changes the command's exit status.

## What was built

- `crates/plugin-host`:
  - `manifest.rs`: `Manifest::skills` (default empty), `Manifest::skill_dirs`
    (also on `PluginEntry`); discovery reports a missing skill or one that
    leaves the plugin folder as a problem for that skill, not for the plugin.
    `skills` is read leniently, as Celesta before skills ignored it: a value
    that is not a list of strings (`"skills": "skills/x"`) reads as no
    skills, discovery reports `BadSkill` (`plugin p: skill "skills/x" is not
    a list of folders`) and keeps the plugin, and `read_project_skills`
    warns the same way. `null` counts as absent.
  - `skills.rs`: `read_skill` (front matter; a `SKILL.md` that is a symbolic
    link or not a file is `SkillError::NotAFile`, as the build refuses
    links, so such a skill never becomes a `PluginSkill`), `skill_hash`, `SkillMarker`, and
    `read_project_skills`, which gives `ProjectSkills { wanted, kept, warnings }`
    from `celesta.lock` alone: registry plugins from the store (only a folder
    that passes the `tree_hash` build check), local plugins from the project's
    folders. It does not go through `InstalledPlugins::find_for_project`, so a
    plugin turned off in the app keeps its skills and per-machine state never
    decides the committed copies. A plugin with no copy here, an unreadable
    manifest, a local folder whose manifest names another id (`acme.charts:
    plugins/charts holds acme.charts-next, not acme.charts; …`, as discovery
    treats it as another plugin), or an advisory against it goes in `kept`:
    its existing copies stay and sync warns. Without a lock there are no plugin skills.
    `agentSkills` is read leniently: a mistyped value does not make
    `celesta.config.json` unreadable for other readers.
  - `skill_sync.rs`: `sync_skills` (`SyncOptions { mode, force, dry_run }`,
    `SyncReport { changes, warnings }`) and `list_skills`. Rules per target: a
    wanted skill with no folder is copied; a folder without a marker is not
    Celesta's and is skipped with a warning; an unmodified copy is replaced
    when the plugin's version or content differs; a modified copy is kept with
    a warning (`--force` replaces or removes it); a marked copy nobody wants is
    removed when unmodified; of two plugins with one skill name, the first
    wins: registry plugins come before the project's own (`local`) plugins,
    each group by id, as `celesta.lock` lists them. Writes go through `.celesta-tmp-<name>` renamed into place; a
    swap renames the old copy aside to `.celesta-tmp-old-<name>`, renames the
    new one in, then deletes the old one, and removal renames then deletes.
    The next sync deletes stale `.celesta-tmp-*` folders; one it cannot
    delete is a warning (`could not remove .claude/skills/.celesta-tmp-x:
    <error>`), and the sync goes on. A target reached
    twice (`.claude/skills` a link to `.agents/skills`) is synced once, under
    its first name: `targets` drops a folder whose canonical path it has
    already seen, so the second name is never looked at. A target is used
    only when its canonical path (or, when it does not exist yet, its
    parent's) is inside the canonical project root; one that leads outside
    (`.claude` a link to `~/.claude`) is skipped with a warning (`.claude/skills
    leads outside the project; skipped`) by both `sync_skills` and
    `list_skills` (which returns `SkillList { statuses, warnings }`), and an
    explicit sync then creates no `.claude/skills` either. A target that
    exists but cannot be canonicalized (a dangling link) is skipped.
- `crates/cli`: `celesta skills sync [--force] [--dry-run]` and
  `celesta skills list`, with the global `--project`; `plugin add`, `remove`,
  `install` (not `--global`), and `update` call `sync_after_change`. With
  `install --json`, change lines go to stderr so stdout stays one report.
- `crates/editor/src/registry/`: the registry job thread syncs after Add,
  Download, Update, Update Plugins, and Remove for a trusted project. Warnings
  go to Problems under "Agent skills" ("Agent skills were not all synced"),
  carried across a plugin reload for the same project root, cleared when the
  open project changes; no toast, no dialog.
- `crates/mcp`: `read_docs` takes an optional `project` (folder or a file in
  it; the working directory by default). With a project, its locked plugins'
  skills are topics `<name>` and `<name>/<path>` (other Markdown files), or
  `plugin:<name>` when the name is a core topic, served from the plugin's
  folder. Both `<name>` and `<name>/<path>` read through `read_inside`, which
  canonicalizes the file and refuses one outside the skill's folder (an
  unknown topic), so a `SKILL.md` linked out of the skill is never served.
  An unreadable lock does not fail the tool: core topics still read.
- `scripts/plugins/build.mts`: copies each listed skill folder to
  `<out>/skills/<name>/`, replaces `<out>/skills/` on each run, writes the
  list into `celesta-plugin.json`, and fails on a missing `SKILL.md`, missing
  or multi-line `name`/`description`, a name that differs from the folder or
  breaks the name rule, duplicate names, symbolic links, paths that leave
  the plugin, and an `<out>/skills` that overlaps a listed skill folder
  (`--out plugins` for `plugins/voicevox`, compared by real path), all before
  anything is built or removed. OS junk files (`.DS_Store` and the like) are not copied.
- `plugins/<id>/skills/celesta-<id>/` for `voicevox`, `aivis-speech`,
  `sharevox`, `coeiroink`, `code`, `score`, `lottie`, and `vrm`, written from
  the core skill's sections. The SHAREVOX and COEIROINK skills each carry
  their own `references/narration.md`, so a project that has only one of them
  does not need the `celesta-voicevox` skill.
- Docs: the user guide (en and ja) "Agent skills" in
  `06-(more)/05-(plugins)/02-plugin-registry.md` and the `skills` field in
  `05-plugin-development.md` (main split the old `05-(more)/05-plugins.md`
  into these pages while this branch was open);
  `skills/celesta/references/plugins.md` ("Agent skills from plugins" and an
  authoring bullet) and `setup.md`; `README.md`; `HANDOFF.md`.

## Decisions

- Copies, not links: links need Developer Mode on Windows, name store paths
  that cannot be committed, and `celesta plugin gc` can leave them dangling.
- Without a lock a project has no plugin skills, so a sync with an empty
  `ProjectSkills` deletes unmodified Celesta copies. Callers sync only after
  `read_project_skills` returned `Ok`.
- A modified copy that is no longer wanted warns `… (use --force to remove
  it)`; one that is still wanted warns `… (use --force to replace it)`.
- An automatic sync with no target (neither `.claude/` nor `.agents/`) returns
  an empty report and drops the `ProjectSkills` warnings: there is nothing for
  an agent to read, so there is nothing to warn about.
- A folder is not Celesta's when its marker does not parse, names no valid
  plugin, or names a skill other than the folder (`name` missing or
  different); it is skipped, never deleted. The `name` check keeps a user's
  fork of a copy (`cp -r .claude/skills/celesta-voicevox .claude/skills/my-voice`)
  from being deleted as an unwanted copy, or overwritten by `--force`.
  Markers had not been released, so there is no migration for markers
  without `name`.
- Case-variant rule: a folder whose lowercased name equals a skill's name is
  treated as not Celesta's, so a case-insensitive file system cannot make a
  sync replace a user's `Chart-Help` with `chart-help`. This also applies on
  case-sensitive file systems, which is conservative.
- The MCP serves skills from the plugin's folder, not the project copy, so an
  agent in a project with no agent folders can still read them.
- The app does not toast for agent-skill warnings; Problems is enough.

## Known limitations

- Only links out of the project are refused: a target that links to a
  folder inside it, such as a nested project's `.claude/skills`, is synced,
  so that project's Celesta copies can still be replaced or deleted.
- A user's symbolic link inside a Celesta copy is removed with the copy when
  the copy is updated or deleted.
- Syncs that run at the same time (the app and the CLI) can fail, because one
  deletes the other's temporary folder. A failed sync reports an error and
  loses nothing; run it again.
- A sync that fails partway does not report the changes it already made. When
  the last delete of an old copy fails after a successful swap, sync returns
  an error without reporting the update.
- A target is skipped silently when it cannot be canonicalized.
- `celesta plugin install` with no lock and no dependencies returns before the
  sync, so stale copies stay until `celesta skills sync`.
- A local plugin's manifest version that is not semver falls back to the
  lock's version without a warning. A registry manifest's id is not compared
  with the lock's id (the build check covers it).
- In the app, the warning for a project that is not open is lost until the
  next job syncs it, and Reload Plugins can keep a stale warning until then.
- A `skills` entry whose letter case differs from the folder's is rejected by
  the build with a misleading message (it fails closed).
- The first-party `vrm` and `score` skills still carry build-from-checkout
  instructions.

## Checks

- `cargo test -p celesta-plugin-host`, `-p celesta-cli`, `-p celesta-editor`,
  `-p celesta-mcp`; `pnpm --dir scripts/plugins test` (the build's skill
  validation and a repository test over the first-party skills);
  `pnpm --dir packages/website test` (en/ja parity and chapter counts).
- `cargo test --workspace` and `cargo clippy --workspace --all-targets --
  -D warnings` pass (exit 0), at 464f01f1 and again after the review fixes
  (3661 tests passed, 0 failed, 2 ignored); `cargo fmt --check` passes.
- Two problems show up only when `celesta-mcp` is built on its own
  (`-p celesta-mcp`), not in the workspace run: four of its integration tests
  fail without the codec test plugin built, and clippy reports an unfulfilled
  `clippy::result_large_err` expectation at `crates/mcp/src/inspect.rs:279`.
  Neither comes from this change.
- By hand, end to end (macOS, the debug `celesta` from this branch, a scratch
  `HOME`): `node scripts/plugins/build.mts plugins/voicevox`, then a scratch
  project with `.claude/`, a copy of `plugins/dist/voicevox` in
  `plugins/voicevox`, and `celesta.config.json` declaring
  `"plugins": {"dependencies": {"voicevox": "0.11.0"}, "paths": ["./plugins"]}`.
  - `celesta plugin install` (`--offline` refuses a project with no lock, so
    it ran online and only warned that the advisory list had not arrived)
    wrote `celesta.lock` with `voicevox` under `local` and printed
    `added celesta-voicevox (voicevox 0.11.0) to .claude/skills`. The copy
    has `SKILL.md`, `references/`, and `.celesta-skill.json` with `plugin`,
    `version`, `hash`, and `"name": "celesta-voicevox"`.
  - After editing its `SKILL.md`, `celesta skills sync` warned
    `.claude/skills/celesta-voicevox was changed after Celesta wrote it;
    skipped (use --force to replace it)` and kept the edit; `celesta skills
    list` showed `.claude/skills/celesta-voicevox  voicevox 0.11.0  modified`.
  - `celesta skills sync --force` printed `updated celesta-voicevox (voicevox
    0.11.0) in .claude/skills` and restored the plugin's file; `list` then
    showed `current`.
  - `cp -R` of the copy to `.claude/skills/my-voice`: `celesta skills sync`
    and, after editing it, `celesta skills sync --force` left it alone and
    printed nothing.
  - `celesta plugin remove voicevox` printed `removed voicevox` and
    `removed celesta-voicevox from .claude/skills`; only `my-voice` was left.
- `crates/cli/tests/skills.rs` covers `plugin install --json`: the skill
  change lines go to stderr and stdout stays one JSON report.
- Tests that were not written: the update trigger, `skills sync --force` in
  the CLI (the unit tests cover `--force`), the `agentSkills: false` opt-out in
  the CLI, the app's view handler for the warning, a store build with an
  unreadable manifest, `docs_project_root`, and the marker's exclusion from a
  build copy.

## Phase 2

A follow-up PR after the release that publishes the first-party plugins with
their skills (registry versions up to 0.11.0 have none) removes the plugin
sections from the core skill so each lives only in its plugin's skill:

- `speech-plugins.md`: the VOICEVOX, SHAREVOX, COEIROINK, and AivisSpeech
  sections; keep the engine-neutral parts (choosing a pipeline,
  `SpeechTiming`, voice folders, level matching) with one line per engine
  pointing to its skill.
- `code.md`, `score.md`, and `vrm.md` (whole), and the Lottie part of
  `shapes.md`.
- `SKILL.md`'s "First-party registry plugins" table says each plugin's skill arrives
  with `celesta plugin add` and `celesta skills sync`, and tells the agent
  what to do when a project imports `@celesta-plugin/<id>` and no
  `celesta-<id>` skill is present: read it with the MCP `docs` tool passing
  `project`, or run `celesta skills sync` once the user agrees.
- `crates/mcp/src/docs.rs` drops the `code`, `score`, and `vrm` topics; its test that
  every reference is a topic keeps passing.
