# Plugin Agent Skills Implementation Plan (phase 1)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plugins ship Agent Skills; `celesta skills sync` and every project plugin change copy the skills of a project's locked plugins into its `.claude/skills/` and `.agents/skills/`; `Celesta-mcp` serves them; the first-party plugins get their own skills.

**Architecture:** A new `skills` module in `celesta-plugin-host` reads `celesta.lock`, finds each locked plugin's folder (store or project folder), reads the skills its manifest lists, and plans and applies the copy into the agent folders, marking each copy with `.celesta-skill.json`. `celesta-cli`, `celesta-editor`, and `celesta-mcp` call it. `scripts/plugins/build.mts` copies a plugin's skills into its built folder.

**Tech Stack:** Rust (serde, sha2, semver, tempfile in tests), clap, GPUI (editor), rmcp (MCP), TypeScript run by Node with Vitest (build scripts).

**Spec:** `docs/handoff/2026-12-06-plugin-agent-skills-design.md`. This plan is **phase 1** only: the core skill keeps every section it has; phase 2 is a later PR.

## Global Constraints

- Marker file name: `.celesta-skill.json`, content `{"plugin": "<id>", "version": "<semver>", "hash": "<hex>"}`.
- Targets, relative to the project root: `.claude/skills`, `.agents/skills`, in that order.
- Automatic sync writes into a target only when `.claude/` or `.agents/` exists; explicit sync creates `.claude/skills` when neither does.
- `celesta.config.json` `"agentSkills": false` turns off automatic sync only.
- Skill names: lowercase ASCII letters, digits, `-`; at most 64 characters; equal to the folder name; first-party names are `celesta-<id>`.
- A failed automatic sync never changes the triggering command's exit status; it prints `could not sync agent skills: <reason>` as a warning.
- Change lines: `added <name> (<id> <version>) to <target>`, `updated <name> (<id> <version>) in <target>`, `removed <name> from <target>`.
- Rust tests in Rust (`cargo test`), script tests in Vitest written in TypeScript. Never amend commits.
- User guide changes go into both `packages/website/content/en/` and `content/ja/`.

## Review Focus

1. **Line endings on Windows checkouts.** With `core.autocrlf=true`, a committed copy's `SKILL.md` comes back with CRLF; it must still count as unmodified, so the hash normalizes `\r\n` to `\n` (test in Task 2).
2. **An interrupted sync.** A crash between writing the temporary folder and renaming it must not leave a folder agents load as a skill forever; the next sync removes stale `.celesta-tmp-*` folders in each target (test in Task 4).
3. **A corrupt or foreign marker.** A `.celesta-skill.json` that does not parse, or names no plugin, makes the folder "not Celesta's": skipped with a warning, never deleted (test in Task 4).
4. **A manifest `skills` entry that leaves the plugin folder** (`../x`, absolute, a symbolic link): never read or copied (test in Task 1 and Task 3).
5. **The same folder reached twice** (`.claude/skills` a symbolic link to `.agents/skills`): the second target sees an up-to-date marker and does nothing; no error (test in Task 4).

---

### Task 1: Manifest `skills` field

**Files:**
- Modify: `crates/plugin-host/src/manifest.rs` (the `Manifest` struct, `PluginEntry`, `DiscoveryError`, `read_manifest`)
- Test: same file's `#[cfg(test)]` module

**Interfaces:**
- Produces: `Manifest::skills: Vec<String>` (serde default empty); `PluginEntry::skill_dirs(&self) -> Vec<PathBuf>` returning each entry joined to the plugin folder, only those `is_contained_path` accepts; `DiscoveryError::BadSkill { id: String, path: String, reason: String }`, displayed as `plugin <id>: skill <path> <reason>`.

- [ ] **Step 1: Write the failing tests** `manifest_reads_skills`, `skill_dirs_keep_only_contained_paths` (a manifest with `"skills": ["skills/a", "../b", "/abs"]` gives one dir, `<plugin>/skills/a`), and `discovery_reports_a_missing_skill_folder` (listed `skills/gone` that does not exist: the plugin is still found, and one `BadSkill` with reason `is not a folder` is reported).
- [ ] **Step 2: Run** `cargo test -p celesta-plugin-host manifest` — expected FAIL (no field).
- [ ] **Step 3: Implement** the field, `skill_dirs`, and the check in `read_manifest` (a listed path that leaves the folder: reason `leaves the plugin folder`; one that is not a directory: `is not a folder`). The plugin is never skipped for a skill problem.
- [ ] **Step 4: Run** the tests — expected PASS; then `cargo test -p celesta-plugin-host` — all PASS.
- [ ] **Step 5: Commit** `Read the skills a plugin manifest lists`.

### Task 2: Reading and hashing a skill

**Files:**
- Create: `crates/plugin-host/src/skills.rs` (reading, hashing, the marker); register `mod skills;` and re-export in `lib.rs`
- Test: `crates/plugin-host/src/skills.rs` tests

**Interfaces:**
- Produces:
  - `pub const SKILL_MARKER: &str = ".celesta-skill.json";`
  - `pub const SKILL_TARGETS: [&str; 2] = [".claude/skills", ".agents/skills"];`
  - `pub struct SkillInfo { pub name: String, pub description: String }`
  - `pub fn read_skill(dir: &Path) -> Result<SkillInfo, SkillError>` — parses `SKILL.md`'s YAML front matter (between the first two `---` lines) for `name:` and `description:`; only those two keys are read, values may be quoted.
  - `pub fn is_skill_name(name: &str) -> bool`
  - `pub fn skill_hash(dir: &Path) -> Result<String, SkillError>` — lowercase hex SHA-256 with the tree-hash layout of `celesta_registry_format::tree` (`"celesta-skill-v1\n"` prefix, keys joined with `/`, sorted), skipping `SKILL_MARKER` at the top level, OS junk names (`is_os_junk_name`), and symbolic links, and hashing each file's bytes with every `\r\n` replaced by `\n`.
  - `#[derive(Serialize, Deserialize)] pub struct SkillMarker { pub plugin: String, pub version: semver::Version, pub hash: String }` with `SkillMarker::read(dir: &Path) -> Option<SkillMarker>` (None when missing, unparsable, or with an invalid plugin id) and `write(&self, dir: &Path) -> io::Result<()>`.
  - `#[derive(Debug, thiserror::Error)] pub enum SkillError { Missing { dir: PathBuf }, FrontMatter { dir: PathBuf, reason: String }, BadName { dir: PathBuf, name: String }, Io { path: PathBuf, source: io::Error } }`. `BadName` covers a name that fails `is_skill_name` or differs from the folder name.

- [ ] **Step 1: Write the failing tests**: `reads_name_and_description`; `rejects_a_name_unlike_its_folder`; `rejects_uppercase_and_long_names` (65 chars); `hash_ignores_the_marker_and_junk`; `hash_is_the_same_for_crlf_and_lf` (same content written with `\r\n` and `\n` hash equal); `hash_changes_with_content`; `marker_round_trips`; `corrupt_marker_reads_as_none`.
- [ ] **Step 2: Run** `cargo test -p celesta-plugin-host skills` — FAIL.
- [ ] **Step 3: Implement** as specified above.
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `Read, hash, and mark plugin skills`.

### Task 3: The skills a project's lock brings

**Files:**
- Modify: `crates/plugin-host/src/skills.rs`
- Modify: `crates/plugin-host/src/project.rs` (read `agentSkills`)
- Test: `crates/plugin-host/src/skills.rs` tests (use `tempfile` and write a lock with `Lockfile::save`)

**Interfaces:**
- Consumes: `Lockfile::load`, `LocalPlugin::directory`, `Lockfile::artifact(id, &Target::host())`, `is_build`, `Manifest`, `PluginEntry::skill_dirs` logic (Task 1), `read_skill` (Task 2), `AdvisoryList::blocking(id, &version)`.
- Produces:
  - `pub struct PluginSkill { pub plugin: String, pub version: semver::Version, pub info: SkillInfo, pub dir: PathBuf }`
  - `pub struct ProjectSkills { pub wanted: Vec<PluginSkill>, pub kept: BTreeSet<String>, pub warnings: Vec<String> }` — `kept` holds plugin ids whose existing copies must be left as they are (not on this computer, or blocked by an advisory).
  - `pub fn project_skills(root: &Path, store: Option<&Path>, advisories: Option<&AdvisoryList>) -> Result<ProjectSkills, LockError>` — no lock: empty. Order: `lock.plugins` then `lock.local`, each by id. A registry plugin's folder is `<store>/<id>/<version>` and counts only when `is_build` with the host artifact's tree hash; otherwise its id goes to `kept` with a warning `<id> <version> is not downloaded; its skills were left as they are`. A blocked plugin goes to `kept` with `<id> <version> is stopped by a security advisory; its skills were not updated`. A skill that fails `read_skill` is a warning naming the error; the second skill with a name already taken is a warning `<name> from <id> was skipped: <other id> has a skill of that name`.
  - `pub fn agent_skills_enabled(root: &Path) -> bool` in `project.rs` — false only when `celesta.config.json` has `"agentSkills": false`; a missing or unreadable file is true.
  - `pub fn read_project_skills(root: &Path) -> Result<ProjectSkills, LockError>` — `project_skills` with `registry_store_dir()` and `cached_advisories().0`.

- [ ] **Step 1: Write the failing tests**: `no_lock_no_skills`; `registry_plugin_skills_come_from_the_store`; `a_store_copy_with_other_files_is_kept_not_read` (tree hash mismatch → `kept`); `local_plugin_skills_come_from_the_project`; `blocked_plugins_are_kept`; `duplicate_names_keep_the_first`; `a_skill_entry_outside_the_plugin_is_never_read`; `agent_skills_false_disables_automatic_sync`.
- [ ] **Step 2: Run** `cargo test -p celesta-plugin-host skills` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `Find the skills a project's locked plugins bring`.

### Task 4: Planning, applying, and listing a sync

**Files:**
- Create: `crates/plugin-host/src/skill_sync.rs`; re-export from `lib.rs`
- Test: same file

**Interfaces:**
- Consumes: Task 2 and Task 3.
- Produces:
  - `#[derive(Clone, Copy)] pub enum SyncMode { Automatic, Explicit }`
  - `#[derive(Clone, Copy)] pub struct SyncOptions { pub mode: SyncMode, pub force: bool, pub dry_run: bool }`
  - `pub enum SkillChange { Added { target: String, name: String, plugin: String, version: Version }, Updated { … same }, Removed { target: String, name: String } }` with `Display` giving the Global Constraints lines (target as written in `SKILL_TARGETS`).
  - `pub struct SyncReport { pub changes: Vec<SkillChange>, pub warnings: Vec<String> }`
  - `pub fn sync_skills(root: &Path, skills: &ProjectSkills, options: SyncOptions) -> io::Result<SyncReport>` — `Automatic` with `!agent_skills_enabled(root)` returns an empty report. Targets: those whose parent folder exists; `Explicit` with none creates `.claude/skills`. Per target, the rules of the spec's "Sync rules", with warnings `<target>/<name> exists and was not written by Celesta; skipped` and `<target>/<name> was changed after Celesta wrote it; skipped (use --force to replace it)`. A copy is written to `<target>/.celesta-tmp-<name>` (every file, links skipped, then the marker), the old folder removed, and the temporary renamed into place. Stale `.celesta-tmp-*` folders are removed first. `dry_run` reports the changes and writes nothing.
  - `pub enum SkillState { Current, Outdated, Modified, NotSynced, Skipped }` and `pub struct SkillStatus { pub target: String, pub name: String, pub plugin: String, pub version: Version, pub state: SkillState }`
  - `pub fn list_skills(root: &Path, skills: &ProjectSkills) -> Vec<SkillStatus>` — for each wanted skill and each existing target.

- [ ] **Step 1: Write the failing tests**: `automatic_writes_nothing_without_agent_folders`; `explicit_creates_claude_skills`; `writes_into_both_existing_targets`; `copies_carry_a_marker_with_the_hash`; `unchanged_copies_are_left_alone` (second sync: no changes); `a_new_version_updates_the_copy`; `a_removed_plugin_s_copy_is_deleted`; `kept_plugins_keep_their_copies`; `an_unmarked_folder_is_never_touched`; `an_edited_copy_is_kept_without_force` and `force_replaces_an_edited_copy`; `a_corrupt_marker_is_not_celesta_s`; `stale_temporary_folders_are_removed`; `a_linked_target_is_synced_once` (unix only, `.claude/skills` → `.agents/skills`); `dry_run_writes_nothing`; `agent_skills_false_skips_automatic_only`; `list_reports_each_state`.
- [ ] **Step 2: Run** `cargo test -p celesta-plugin-host skill_sync` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — PASS; `cargo clippy -p celesta-plugin-host --all-targets -- -D warnings` clean.
- [ ] **Step 5: Commit** `Sync plugin skills into a project's agent folders`.

### Task 5: `celesta skills` and automatic sync in `celesta plugin`

**Files:**
- Modify: `crates/cli/src/args.rs` (`Command::Skills(SkillsArgs)`), `crates/cli/src/lib.rs` (dispatch), `crates/cli/src/commands/mod.rs`
- Create: `crates/cli/src/commands/skills.rs`
- Modify: `crates/cli/src/commands/project.rs` (`add`, `remove`, `install` (project), `update`)
- Modify: `crates/registry-client/src/testing.rs` (`TestRegistry::publish_with_files`)
- Test: `crates/cli/tests/skills.rs`

**Interfaces:**
- Consumes: `read_project_skills`, `sync_skills`, `list_skills` (Tasks 3–4).
- Produces:
  - `SkillsArgs { project: Option<PathBuf> (global), command: SkillsCommand }`, `SkillsCommand::Sync { force: bool, dry_run: bool }`, `SkillsCommand::List`.
  - `pub fn sync(root: &Path, force: bool, dry_run: bool) -> ExitCode` (prints each change on stdout, each warning via `report::warn`; exit 1 only when the lock cannot be read or a write fails) and `pub fn list(root: &Path) -> ExitCode` (one line per status: `<target>/<name>  <id> <version>  <state>`, states `current`, `outdated`, `modified`, `not synced`, `skipped`; `no plugin skills` when empty).
  - `pub(crate) fn sync_after_change(root: &Path)` in `skills.rs`: automatic sync whose errors become the warning `could not sync agent skills: …`; called at the end of a successful `add`, `remove`, project `install`, and `update` (never after `--global` or a failure). Change lines go to stdout, except with `install --json`, where they go to stderr so stdout stays one JSON report.
  - `TestRegistry::publish_with_files(&self, id: &str, version: &str, targets: &[&str], manifest: Value, extra: &[(String, Vec<u8>)])` — `manifest` merged over `plugin_files`'s manifest; `extra` added to each build. `publish` keeps its behavior.

- [ ] **Step 1: Write the failing tests** in `crates/cli/tests/skills.rs`: `add_syncs_skills_into_existing_claude_folder` (project with `.claude/`; publish `acme.charts` with `"skills": ["skills/acme-charts"]` and a `SKILL.md`; `add` → `.claude/skills/acme-charts/SKILL.md` and its marker exist; stdout has `added acme-charts (acme.charts 1.2.3) to .claude/skills`); `add_without_agent_folders_writes_none`; `remove_deletes_the_copy`; `skills_sync_creates_claude_skills`; `skills_sync_dry_run`; `skills_list_states`; `a_sync_failure_does_not_fail_add` (make `.claude/skills` a file: exit 0, stderr has `could not sync agent skills:`).
- [ ] **Step 2: Run** `cargo test -p celesta-cli --test skills` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p celesta-cli` — PASS.
- [ ] **Step 5: Commit** `Add celesta skills and sync skills after plugin changes`.

### Task 6: Automatic sync in the desktop app

**Files:**
- Modify: `crates/editor/src/registry/state.rs` (`start`, `Done`, `RegistryEvent`), `crates/editor/src/registry/mod.rs` (event handling), `crates/editor/src/problems.rs` (`Source::AgentSkills`, label `Agent skills`)
- Test: `crates/editor/src/registry/state.rs` tests (gpui `TestAppContext`, as `install_global_records_the_version_and_emits`)

**Interfaces:**
- Consumes: `read_project_skills`, `sync_skills` with `SyncMode::Automatic`.
- Produces: `RegistryEvent::SkillWarnings { project: PathBuf, warnings: Vec<String> }`, emitted after a successful project job (`job.project` is `Some`, work `Add`, `Pin`, `Update`, `Remove`, `Download`) when the sync gave warnings or failed. The sync runs inside the background task after `run` returns `Ok`. The view sets `Source::AgentSkills` to one `Problem` titled `Agent skills were not all synced` with the warnings as its detail, and clears it after a sync with none.

- [ ] **Step 1: Write the failing test** `a_project_job_syncs_agent_skills` (project with `.claude/`, local plugin locked with a skill; a `download_locked` job → copy exists) and `skill_warnings_are_emitted` (an unmarked folder of the same name → `SkillWarnings` event).
- [ ] **Step 2: Run** `cargo test -p celesta-editor registry::state` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — PASS; `cargo clippy -p celesta-editor --all-targets -- -D warnings` clean.
- [ ] **Step 5: Commit** `Sync agent skills after plugin work in the app`.

### Task 7: Plugin skills in `Celesta-mcp`'s `read_docs`

**Files:**
- Modify: `crates/mcp/src/server.rs` (`ReadDocsArgs`, `topic_schema`, `read_docs`), `crates/mcp/src/docs.rs` (`read`)
- Test: `crates/mcp/src/docs.rs` tests

**Interfaces:**
- Consumes: `read_project_skills`, `project_root_of_dir`, `project_root`.
- Produces: `ReadDocsArgs { topic: Option<String>, project: Option<PathBuf> }`; `pub fn read(topic: Option<&str>, plugins: &[PluginSkill]) -> Result<String, String>`. The index lists core topics, then `## Plugin skills` with `- \`<name>\` — <description>` per skill. A topic equal to a skill name returns its `SKILL.md` without front matter; `<name>/<relative path>` returns that `.md` file inside the skill folder (paths leaving it are an unknown topic). A skill named like a core topic is listed and read as `plugin:<name>`. `topic_schema` becomes a plain string whose description names the core topics and says plugin topics need `project`. The project is `project` (a folder, or a file whose folder is used) or the server's working directory; no lock means no plugin topics.

- [ ] **Step 1: Write the failing tests** `index_lists_plugin_skills`, `reads_a_plugin_skill_without_front_matter`, `reads_a_file_inside_a_skill`, `a_path_leaving_the_skill_is_unknown`, `a_skill_named_like_a_core_topic_is_prefixed`.
- [ ] **Step 2: Run** `cargo test -p celesta-mcp docs` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p celesta-mcp` — PASS.
- [ ] **Step 5: Commit** `Serve a project's plugin skills from read_docs`.

### Task 8: Building plugins with skills

**Files:**
- Create: `scripts/plugins/skills.mts`
- Modify: `scripts/plugins/manifest.mts` (`PluginSource.skills?: string[]`, `PluginManifest.skills?: string[]`, `PLUGIN_SOURCE_KEYS`), `scripts/plugins/build.mts` (copy into `<out>/skills/`, replace on each run)
- Test: `scripts/plugins/test/skills.test.mts`, `scripts/plugins/test/manifest.test.mts`, `scripts/plugins/test/build.test.mts`

**Interfaces:**
- Produces: `export function skillFolders(source: string, plugin: PluginSource, sourcePath: string): { from: string; name: string }[]` — each entry resolved against `source`; fails (Error naming `sourcePath`) for a folder without `SKILL.md`, front matter without `name` or `description`, `name` unlike the folder name or breaking the name rule, two equal names (case-insensitive), or a symbolic link anywhere inside. The manifest writes `"skills": ["skills/<name>", …]` only when there is at least one.

- [ ] **Step 1: Write the failing tests** for each failure above and `copies_skills_into_the_plugin_folder` in `build.test.mts`.
- [ ] **Step 2: Run** `pnpm --dir scripts/plugins test` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `Build plugin skills into the plugin folder`.

### Task 9: First-party plugin skills

**Files:**
- Create: `plugins/<id>/skills/celesta-<id>/SKILL.md` (and `references/*.md` where a skill is long) for `voicevox`, `aivis-speech`, `sharevox`, `coeiroink`, `code`, `score`, `lottie`, `vrm`
- Modify: each `plugins/<id>/plugin.json` (`"skills": ["skills/celesta-<id>"]`)
- Test: `scripts/plugins/test/repository.test.mts` (every first-party plugin lists a skill, and each passes `skillFolders`)

Each skill's content comes from the core skill sections the spec's "First-party content move" table names, rewritten to stand alone: front matter `name: celesta-<id>` and a `description` that says when to use it (the plugin's import and engine name, so an agent's skill matcher finds it); the body keeps the examples and API lists verbatim where possible and links back to the core `celesta` skill for engine-neutral topics (characters, subtitles, timing). Core skill files are **not** changed in this task.

- [ ] **Step 1: Write the failing test** `every_first_party_content_plugin_ships_a_skill`.
- [ ] **Step 2: Run** `pnpm --dir scripts/plugins test` — FAIL.
- [ ] **Step 3: Write the eight skills and update the `plugin.json` files.**
- [ ] **Step 4: Run** the test — PASS; then `node scripts/plugins/build.mts plugins/voicevox` (after `pnpm install`) and check that `plugins/dist/voicevox/skills/celesta-voicevox/SKILL.md` and the manifest's `"skills"` exist.
- [ ] **Step 5: Commit** `Give each first-party plugin its own Agent Skill`.

### Task 10: Documentation and handoff

**Files:**
- Modify: `packages/website/content/en/docs/05-(more)/05-plugins.md` and `content/ja/docs/05-(more)/05-plugins.md` (new "Agent skills" section after "Clean up downloads"; `skills` in "Write a plugin"), `skills/celesta/references/plugins.md` ("Agent skills" in brief; `skills` under "Writing one"), `skills/celesta/references/setup.md` (`celesta skills sync` beside the MCP section), `README.md` ("Use with AI agents": one sentence), `HANDOFF.md` (`celesta-cli` and `celesta-plugin-host` rows)
- Create: `docs/handoff/2026-12-06-plugin-agent-skills.md` (what was built, decisions taken while building, checks run, phase 2 left to do)
- Test: `pnpm --dir packages/website test` (the content test counts chapters and checks en/ja parity)

- [ ] **Step 1: Write the docs.**
- [ ] **Step 2: Run** `pnpm --dir packages/website test` and `cargo test -p celesta-mcp` (the topic list test) — PASS.
- [ ] **Step 3: Commit** `Document plugin Agent Skills`.

### Final check

- [ ] `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` (with `PKG_CONFIG_PATH` set for FFmpeg 8).
- [ ] `pnpm --dir scripts/plugins test`.
- [ ] By hand: a scratch project with `.claude/` whose `celesta.config.json` lists `plugins/dist/voicevox`'s folder copied under the project in `plugins.paths` and declares `voicevox` in `plugins.dependencies`; `celesta plugin install` → `.claude/skills/celesta-voicevox/` with its marker; edit the copy, `celesta skills sync` warns; `--force` replaces it; `celesta plugin remove voicevox` deletes it.
