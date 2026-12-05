# Plugin dependencies Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A plugin declares `dependencies` (plugin id to Cargo requirement); Celesta resolves, locks, installs, and checks them transitively, for projects and for global installs, and the repository's plugin scripts build and publish first-party plugins that depend on each other.

**Architecture:** The requirement map lives in four places that share one shape (`BTreeMap<String, semver::VersionReq>`): the manifest (`celesta_plugin_host::Manifest`), the index (`celesta_registry_format::VersionEntry`), the lock (`LockedPlugin`, `LocalPlugin`), and the resolver's input. The resolver becomes a bounded depth-first search over one version per id that asks its caller for indexes it lacks (`ResolveError::IndexNeeded`), so it stays free of I/O. Discovery checks each running plugin's dependencies after approval sorts plugins.

**Tech Stack:** Rust 2024 (semver, serde, thiserror), TypeScript run by Node (scripts/plugins, Vitest), Python 3 (publish script, unittest).

**Spec:** `docs/superpowers/specs/2026-12-05-plugin-dependencies-design.md`. The registry service's half has its own plan in that service's repository; nothing here may name it or describe its internals (this repository is public).

## Global Constraints

- Requirements use Rust `semver::VersionReq` (Cargo semantics: `"0.2"` is `^0.2`); no `||`, no hyphen ranges, no build metadata.
- Ids: the host rule (`is_valid_id` / `is_plugin_id`) in manifests and the lock; the registry rule (`is_registry_id`, at most one `.`) in the index.
- One version per id per project.
- `celesta.lock`: `format` 2 when any entry has `dependencies`, else 1, written byte-identical to today for locks without them. This build reads 1 and 2.
- Index `format` stays 1; `dependencies` is left out when empty.
- Dependencies on `@celesta.studio/*` keys, `builtin`, the plugin itself, or a media plugin are refused.
- Message for an `@`-key: `runtime packages ship with Celesta; the manifest's celesta range covers them`.
- `"workspace"` as a dependency value is allowed only in `plugin.json` of a `FOLLOWS_CELESTA` plugin, for another `FOLLOWS_CELESTA` plugin; the build replaces it with `celestaRange(celestaVersion)`.
- Never amend commits; one commit per task (AGENTS.md). Commits are signed through 1Password: on `failed to fill whole buffer`, ask the user to unlock; never bypass signing.
- Rust tests stay in Rust; script tests in Vitest (TypeScript) or the existing Python unittest files.
- Before building on macOS: `export PKG_CONFIG_PATH="$(brew --prefix ffmpeg@8)/lib/pkgconfig"`.

## Review Focus

- A lock written by Celesta 0.11.0 (format 1, no `dependencies`) for a plugin whose index now lists dependencies: `install --locked` must not call it satisfied while discovery then skips the plugin. Expect `check_lock` to stay satisfied (it trusts the lock) and discovery to report `UnmetDependency` naming `celesta plugin update <id>`. Test in Task 3.
- A diamond: the project needs `a` and `b`; `a 1.0` needs `c ^1`, `b 2.0` needs `c ^2`, `b 1.0` needs `c ^1`. Expect `b 1.0` and `c 1.x`, by backtracking. Test in Task 4.
- A dependency that only a project folder satisfies, at a version outside a plugin's requirement while the registry has one inside: expect the registry version (a folder takes an id only within every requirement). Test in Task 4.
- `celesta plugin remove sharevox` when nothing else needs `voicevox`: `voicevox` must leave the lock too, or `check_lock` reports an orphan forever. Test in Task 5.
- Uninstalling a global `sharevox` that pulled in `voicevox` the user also asked for by name: `voicevox` must stay. Test in Task 6.

---

### Task 1: The index format carries dependencies

**Files:**
- Modify: `crates/registry-format/schema/v1/index.schema.json`, `crates/registry-format/src/files.rs` (`VersionEntry`, a `dependencies` deserializer module beside `mod license`), `crates/registry-format/src/error.rs`, `crates/registry-format/README.md`
- Modify: `crates/registry-format/fixtures/valid/index-third-party.json`
- Create: `crates/registry-format/fixtures/invalid/index-dependency-not-an-id.json`, `crates/registry-format/fixtures/invalid/index-dependency-bad-requirement.json`
- Test: `crates/registry-format/tests/parse.rs`

**Interfaces:**
- Produces: `VersionEntry::dependencies: BTreeMap<String, semver::VersionReq>` (`#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]`), `FormatError::InvalidDependency(String)` (`"invalid dependency: {0}"`, carrying the key, or `key: requirement`).

- [ ] **Step 1: Write the failing tests.** In `tests/parse.rs`, `a_version_lists_its_dependencies`: parse `fixtures/valid/index-third-party.json`; its newest version has `dependencies == {"voicevox": VersionReq::parse("^0.12.0")}`, an older one has none. `a_dependency_that_is_not_an_id_is_refused` and `a_dependency_requirement_that_is_not_cargo_syntax_is_refused`: the two new invalid fixtures give `FormatError::InvalidDependency`. Add the version to the valid fixture and write the two invalid fixtures (`"@celesta.studio/character": "^0.11"`; `"voicevox": "^0.11 || ^0.12"`).
- [ ] **Step 2: Run** `cargo test -p celesta-registry-format --locked` — the new tests fail; `schema.rs` and `invalid.rs` still pass or fail only on the new fixtures.
- [ ] **Step 3: Implement.** Schema: `$defs.requirement` with the same `pattern` and `description` as `versions.items.properties.celesta` (leave `celesta` as it is; the service compiles that path), and `versions.items.properties.dependencies`: `{"type":"object","propertyNames":{"$ref":"#/$defs/id"},"additionalProperties":{"$ref":"#/$defs/requirement"}}`. Rust: keys must pass `is_registry_id`, values parse as `VersionReq`, else `InvalidDependency`. README: the field, and in the publish contract what the registry checks (every key a registry id other than the plugin's own; the requirement grammar; every id registered, not a media plugin, with a published, not withdrawn version the requirement matches; the graph is not checked).
- [ ] **Step 4: Regenerate signed fixtures** with `cargo run -p celesta-registry-format --example sign-fixtures` and keep whatever it changes.
- [ ] **Step 5: Run** `cargo test -p celesta-registry-format --locked` and `cargo clippy -p celesta-registry-format --all-targets --locked -- -D warnings` — pass.
- [ ] **Step 6: Commit** `Carry plugin dependencies in the registry index`.

### Task 2: Manifest and lock know dependencies

**Files:**
- Modify: `crates/plugin-host/src/manifest.rs` (`Manifest`, `read_manifest`, `DiscoveryError`), `crates/plugin-host/src/lock.rs`, `crates/plugin-host/src/lock_check.rs`, `crates/plugin-host/src/settings.rs` (`RegistryPlugin`), `crates/plugin-host/src/lib.rs` (exports)
- Test: the same files' `mod tests`

**Interfaces:**
- Produces:
  - `Manifest::dependencies: BTreeMap<String, VersionReq>`, read leniently; `DiscoveryError::BadDependency { path: PathBuf, reason: String }` (`"{path}: a dependency was left out: {reason}"`) for each entry left out, found by `fn dependency_problems(text: &str, own_id: &str) -> Vec<String>` (the sibling of `media_problems`).
  - `LockedPlugin::dependencies` and `LocalPlugin::dependencies: BTreeMap<String, VersionReq>`, both `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]`, placed so keys stay alphabetical.
  - `pub enum Requirer { Project, Plugin { id: String, version: semver::Version } }` with `Display` (`the project`, `sharevox 0.12.0`).
  - `Lockfile::requirements(&self, project: &BTreeMap<String, VersionReq>) -> BTreeMap<String, Vec<(Requirer, VersionReq)>>`: every id reached from `project` through locked entries' `dependencies`, with each requirement on it.
  - `Lockfile::needed_by(&self, id: &str) -> Vec<String>`: sorted ids of locked entries whose `dependencies` name `id`.
  - `Lockfile::retain_needed(&mut self, project: &BTreeMap<String, VersionReq>)`: drops `plugins` and `local` entries not in `requirements(project)`.
  - `RegistryPlugin::needed_for: Vec<String>` (JSON `for`, `skip_serializing_if = "Vec::is_empty"`) and `#[serde(flatten)] other: Map<String, Value>`.

- [ ] **Step 1: Write the failing tests.**
  - manifest: `dependencies_are_read_and_bad_entries_left_out` — a manifest with `{"voicevox":"^0.12","@celesta.studio/character":"^0.11","builtin":"1","self-id":"1","other":"^1 || ^2"}` loads with only `voicevox`, and discovery reports four `BadDependency`, the `@` one containing the Global Constraints message.
  - lock: `a_lock_without_dependencies_keeps_format_1_and_its_bytes` (an existing test lock's bytes are unchanged); `a_lock_with_dependencies_is_format_2` (`"format": 2` and `"dependencies": {"voicevox": "^0.12.0"}` inside the entry); `format_2_is_read` and `format_3_is_refused`.
  - lock: `requirements_follow_locked_dependencies` (project `{sharevox: ^0.12}`, lock `sharevox 0.12.0 -> {voicevox: ^0.12}`, `voicevox 0.12.1`; gives both ids, voicevox's requirer `Plugin{sharevox, 0.12.0}`); `needed_by_names_dependents`; `retain_needed_drops_what_nothing_needs`.
  - lock_check: `a_transitive_entry_is_not_an_orphan`; `a_transitive_entry_outside_its_requirement_is_out_of_date` (`OutOfDate { ids: ["voicevox"] }`); `an_unneeded_transitive_entry_is_an_orphan`.
  - settings: `registry_plugins_keep_for_and_unknown_keys` (round trip of `{"id":…,"for":["sharevox"],"extra":1}`).
- [ ] **Step 2: Run** `cargo test -p celesta-plugin-host --locked` — the new tests fail.
- [ ] **Step 3: Implement.** `LOCK_FORMAT` becomes the set `{1, 2}` for reading (`LockError::Format` for others); `to_bytes` writes 2 exactly when an entry in `plugins` or `local` has dependencies. `check_lock` uses `requirements`: stale when an id in it is unlocked or its locked version misses any requirement; orphan when a locked id is not in it. Messages unchanged.
- [ ] **Step 4: Run** `cargo test -p celesta-plugin-host --locked` — pass.
- [ ] **Step 5: Commit** `Read plugin dependencies in manifests and the lock`.

### Task 3: Discovery stops a plugin whose dependency cannot run

**Files:**
- Modify: `crates/plugin-host/src/approval.rs` (`Allowed`, `allowed_allowing`), `crates/plugin-host/src/manifest.rs` (`DiscoveryError`, `find_allowed_in`, `find_for_project_with`), `crates/editor/src/plugins.rs:254`
- Test: `approval.rs` and `manifest.rs` tests

**Interfaces:**
- Consumes: `Manifest::dependencies` (Task 2).
- Produces: `Allowed::unmet: Vec<UnmetDependency>`; `pub struct UnmetDependency { pub entry: PluginEntry, pub dependency: String, pub requirement: VersionReq, pub found: DependencyState }`; `pub enum DependencyState { Missing, Version(String), Waiting }`; `DiscoveryError::UnmetDependency { path, id, dependency, requirement, found: DependencyState }` with the three messages of the spec (`… and no plugin voicevox can run`, `… and voicevox 0.11.0 is the one that runs`, `… and voicevox waits for your approval`). For a dependent that the project locks, the message ends `; run \`celesta plugin update <id>\``.

- [ ] **Step 1: Write the failing tests** in `approval.rs`: `a_plugin_whose_dependency_is_missing_does_not_run`; `a_dependency_outside_the_requirement_stops_the_dependent` (found `Version("0.11.0")`); `a_waiting_dependency_stops_the_dependent` (`Waiting`); `a_chain_stops_together` (`c` missing stops `b`, which stops `a`); `a_turned_off_dependency_counts_as_missing`. In `manifest.rs`: `a_locked_plugin_whose_dependency_cannot_run_stops_the_project` — `find_for_project` gives `LockProblem::Unsatisfied` naming the dependent and the reason; and `a_format_1_lock_without_the_dependency_reports_the_update` (lock has `sharevox` only, its manifest needs `voicevox`: lock check passes, discovery reports `UnmetDependency` with `celesta plugin update sharevox`).
- [ ] **Step 2: Run** `cargo test -p celesta-plugin-host --locked` — fail.
- [ ] **Step 3: Implement** at the end of `allowed_allowing`: repeat until nothing moves — for each plugin in `plugins.plugins`, check each dependency against `plugins.plugins` by id; move a failing one to `unmet`. A dependency in `pending` is `Waiting`. `find_allowed_in` turns `unmet` into errors; `find_for_project_with` treats a locked id moved to `unmet` like other locked plugins that cannot run. The editor appends each `unmet` error's text to `skipped`, as it does `unreadable`.
- [ ] **Step 4: Run** `cargo test -p celesta-plugin-host -p celesta-editor --locked` — pass.
- [ ] **Step 5: Commit** `Stop a plugin whose dependency cannot run`.

### Task 4: The resolver follows dependencies

**Files:**
- Modify: `crates/registry-client/src/resolve.rs` (rewrite of `resolve`, `choose`, `keep`; `refusal` and `newest_pre_release` kept)
- Test: `crates/registry-client/src/resolve.rs` tests (and helpers in `testing.rs` if indexes are built there)

**Interfaces:**
- Consumes: `VersionEntry::dependencies` (Task 1), `Requirer`, `LockedPlugin::dependencies`, `LocalPlugin` (Task 2).
- Produces:
  - `ResolveInput` gains `local: &'a BTreeMap<String, LocalCandidate>` (project folder plugins that take each id, and kept unbuilt `local` entries), `absent: &'a BTreeSet<String>` (ids the registry does not have), `prefer: &'a BTreeMap<String, Version>` (versions to try first, for global installs).
  - `pub struct LocalCandidate { pub path: String, pub version: Version, pub dependencies: BTreeMap<String, VersionReq> }`.
  - `ResolveError` gains `IndexNeeded(String)` (the caller fetches it, or adds it to `absent`, and calls again), `Conflict { id: String, requirements: Vec<(Requirer, VersionReq)>, reason: String }` (`"no version of {id} meets every requirement: {requirer} asks for {req}, …"`, then `: {reason}` when one version was refused for another reason), `MediaDependency { id: String, needed_by: String }` (`"{needed_by} depends on {id}, which is a media plugin; a plugin cannot depend on one"`), `TooComplex` (`"the plugins' requirements are too tangled to resolve within {STEPS} steps"`), and `NotFound { id, needed_by: Vec<Requirer> }` for an id in `absent` with no local candidate. `NotInIndex` stays for the project's own ids (its callers map it to `ProjectError::NotFound`).
  - `Resolution.lock` now fills `local` as well as `plugins`, each entry with its `dependencies`.

- [ ] **Step 1: Write the failing tests** (each a `resolve` call over hand-built indexes):
  - `a_dependency_is_locked_with_what_needs_it` (project `sharevox`; lock has `sharevox` and `voicevox`, `sharevox`'s entry carries `dependencies`).
  - `an_unknown_index_is_asked_for` (`IndexNeeded("voicevox")` when only `sharevox`'s index is given).
  - `the_newest_version_meeting_every_requirement_wins` (project `voicevox =0.12.0`, `sharevox` needs `^0.12`; registry has 0.12.3: locks 0.12.0).
  - `a_conflict_names_every_requirement` (project `=0.11.0`, `sharevox 0.12.0` needs `^0.12.0`; `Conflict` text equals the spec's example).
  - `backtracking_finds_an_older_dependent` (the Review Focus diamond).
  - `a_kept_version_moves_only_when_a_requirement_makes_it` (previous lock `voicevox 0.12.0`, `Update::Only({sharevox})`, new `sharevox` needs `^0.12.1`: voicevox moves to the newest `^0.12.1`; with `sharevox` needing `^0.12.0`, it stays).
  - `a_project_folder_takes_an_id_only_within_every_requirement` (Review Focus).
  - `a_media_dependency_is_refused`; `a_cycle_resolves`; `an_absent_dependency_names_what_needs_it`.
  - `targets_and_states_still_filter_candidates` (yanked, blocked, Celesta range, host-only warning, as before, now for a transitive id).
  - `the_step_bound_gives_too_complex` (a generated graph forcing exhaustive backtracking with the bound lowered through a `#[cfg(test)]` constant).
- [ ] **Step 2: Run** `cargo test -p celesta-registry-client --locked resolve` — fail.
- [ ] **Step 3: Implement** the search:

```text
required(id) = project requirement on id (if any) + dependencies of every chosen entry naming id
search(chosen):
  steps += 1; if steps > STEPS: TooComplex
  if some chosen id misses one of required(id): fail (conflict on that id)
  id = smallest id with required(id) non-empty and not chosen; none: done
  candidates(id), each meeting every requirement in required(id):
    the local candidate, if any (alone: a folder that meets them takes the id)
    else the kept previous entry (keep() rules) or the preferred version, then the
      registry versions as choose() filters and orders them (full target cover first,
      then host-only cover), newest first; no index: IndexNeeded / NotFound
  for c in candidates: chosen[id] = c; if search(chosen) ok: return ok; remove
  fail (conflict on id)
```

  The error returned is the first conflict met on an id that had no candidate at all, else the root id's. `STEPS = 10_000`. Warnings are collected for the final choice only.
- [ ] **Step 4: Run** `cargo test -p celesta-registry-client --locked resolve` — pass.
- [ ] **Step 5: Commit** `Resolve plugin dependencies transitively`.

### Task 5: Project operations lock and prune the graph

**Files:**
- Modify: `crates/registry-client/src/project.rs` (`lock_project`, `local_dependencies` → candidates for every project folder plugin, `locked_local`, `local_lock_is_current`, `install_locked`), `crates/registry-client/src/edit.rs` (`add_dependency`, `remove_dependency`, `plan_update`), `crates/registry-client/src/lib.rs`
- Test: `project.rs`, `edit.rs` tests, using `testing.rs`'s `TestRegistry`

**Interfaces:**
- Consumes: Task 4's `ResolveInput`, `LocalCandidate`, `ResolveError::IndexNeeded`; Task 2's `retain_needed`, `needed_by`.
- Produces: `fn resolve_fetching(env: &Environment, base: ResolveInput<'_>) -> Result<(Resolution, BTreeMap<String, Index>), ProjectError>` (loops on `IndexNeeded`, fetching with `env.registry.index`, `NoSuchPlugin` going to `absent`); `remove_dependency(root, id) -> Result<RemoveOutcome, EditError>` with `pub struct RemoveOutcome { pub still_needed_by: Vec<String> }`; `local_lock_is_current` also compares each local entry's `dependencies` with its manifest's.

- [ ] **Step 1: Write the failing tests:** `adding_a_plugin_locks_and_installs_its_dependency`; `a_project_folder_plugin_brings_its_registry_dependency` (folder `sharevox` declared in `plugins.dependencies`, `voicevox` from the registry); `install_locked_accepts_a_lock_with_transitive_entries`; `removing_a_dependent_drops_what_only_it_needed` (Review Focus); `removing_a_needed_dependency_keeps_it_locked` (`still_needed_by == ["sharevox"]`, config no longer lists it); `plan_update_moves_a_dependency_only_when_needed`; `a_rebuilt_local_plugin_with_new_dependencies_needs_the_lock_written_again`.
- [ ] **Step 2: Run** `cargo test -p celesta-registry-client --locked` — fail.
- [ ] **Step 3: Implement.** `lock_project` builds `local` candidates from every project folder plugin (the one that takes its id) plus kept unbuilt entries (`unbuilt_local`), then `resolve_fetching`, then installs every registry entry of the lock as today. `remove_dependency` removes the config entry, then `retain_needed` on the lock.
- [ ] **Step 4: Run** `cargo test -p celesta-registry-client --locked` — pass.
- [ ] **Step 5: Commit** `Lock the plugins a project's plugins need`.

### Task 6: Global installs follow dependencies

**Files:**
- Modify: `crates/registry-client/src/project.rs` (`install_global`, `GlobalOutcome`, new `uninstall_global`, `ProjectError`), `crates/editor/src/registry/state.rs` (`uninstall` calls `uninstall_global`)
- Test: `project.rs` tests; `state.rs` test `uninstalling_a_needed_plugin_fails_with_the_reason`

**Interfaces:**
- Consumes: Task 4 (`prefer`), Task 2 (`RegistryPlugin::needed_for`), `Store::path`.
- Produces: `GlobalOutcome::dependencies: Vec<RegistryPlugin>` (installed or kept for it); `pub fn uninstall_global(store: &Store, settings_path: &Path, id: &str) -> Result<UninstallOutcome, ProjectError>`; `pub struct UninstallOutcome { pub removed: Vec<String> }`; `ProjectError::NeededBy { id: String, dependents: Vec<String> }` (`"{id} is needed by {dependents}; uninstall {first} first"`).

- [ ] **Step 1: Write the failing tests:** `a_global_install_installs_its_dependencies` (both in `registryPlugins`, `voicevox` with `for: ["sharevox"]`); `an_installed_global_dependency_that_fits_is_kept` (`prefer`); `installing_a_dependency_by_name_clears_for`; `uninstalling_a_needed_plugin_is_refused` (dependency read from `sharevox`'s manifest in the store, even when `voicevox` has no `for`); `uninstalling_a_dependent_removes_what_only_it_needed`; `uninstalling_a_dependent_keeps_a_dependency_asked_for_by_name` (Review Focus).
- [ ] **Step 2: Run** `cargo test -p celesta-registry-client --locked global` — fail.
- [ ] **Step 3: Implement.** `install_global` resolves with `prefer` = the global entries' versions and `targets` = the host, installs each chosen version the store lacks, and rewrites `registryPlugins` (asked-for id: `for` emptied; dependency already present with empty `for`: unchanged; otherwise `for` gains the id). `uninstall_global` refuses when another global entry's store manifest depends on `id`, removes the entry, then removes `id` from every `for` and uninstalls (recursively) each entry whose `for` became empty while it was non-empty before.
- [ ] **Step 4: Run** `cargo test -p celesta-registry-client -p celesta-editor --locked` — pass.
- [ ] **Step 5: Commit** `Install and uninstall global plugins with their dependencies`.

### Task 7: The celesta command says what needs what

**Files:**
- Modify: `crates/cli/src/commands/project.rs` (`add`, `install`, `update`, `remove` output), `crates/cli/src/commands/store.rs` (`list`, `install --global`), `crates/cli/src/commands/registry.rs` (`info`), `crates/cli/src/json.rs` (error codes)
- Test: the same files' tests (and `crates/cli/tests` where commands are run end to end)

**Interfaces:**
- Consumes: `Lockfile::needed_by`, `RemoveOutcome`, `GlobalOutcome::dependencies`, `VersionEntry::dependencies`, the new `ResolveError`/`ProjectError` variants.
- Produces (text): `locked voicevox 0.12.0 (needed by sharevox)` for each transitive entry added or moved; `voicevox stays locked: sharevox needs it`; list lines end ` (needed by sharevox)`; `info` prints `dependencies:` then `  voicevox ^0.12.0` per entry, after `license:`; `install --global` prints `installed voicevox 0.12.0 for sharevox`. JSON: list entries gain `neededBy` (array, left out when empty); `info` gains `dependencies` (object); codes `dependency_conflict`, `media_dependency`, `resolution_too_complex`, `plugin_not_found` (for `NotFound`).

- [ ] **Step 1: Write the failing tests** for each line above (`an_added_dependency_names_its_transitive_locks`, `removing_a_needed_plugin_says_it_stays`, `list_marks_transitive_entries`, `info_prints_dependencies`, `json_codes_for_dependency_errors`).
- [ ] **Step 2: Run** `cargo test -p celesta-cli --locked` — fail.
- [ ] **Step 3: Implement**; `newest` (the version `add` offers) goes through `resolve_fetching` so its choice accounts for dependencies.
- [ ] **Step 4: Run** `cargo test -p celesta-cli --locked` — pass.
- [ ] **Step 5: Commit** `Show plugin dependencies in the celesta command`.

### Task 8: The editor shows what needs what

**Files:**
- Modify: `crates/editor/src/plugins_tab_model.rs` (`locked_row`, `registry_row` for global entries), `crates/editor/src/plugin_page/model.rs`, `crates/editor/src/plugin_page/view.rs`
- Test: `plugins_tab_model.rs`, `plugin_page/model.rs` tests

**Interfaces:**
- Consumes: `Lockfile::needed_by`, `RegistryPlugin::needed_for`, `VersionEntry::dependencies`.
- Produces: row detail `Needed by sharevox` (project) and `Installed for sharevox` (global); no `MenuCommand::RemoveFromProject` on a row whose id `plugins.dependencies` does not list; the plugin page's version section lists `Dependencies` as `voicevox ^0.12.0`, each opening that plugin's page.

- [ ] **Step 1: Write the failing tests:** `a_transitive_entry_says_what_needs_it_and_offers_no_remove`; `a_global_dependency_says_what_it_was_installed_for`; `the_plugin_page_lists_a_versions_dependencies`.
- [ ] **Step 2: Run** `cargo test -p celesta-editor --locked plugins_tab plugin_page` — fail.
- [ ] **Step 3: Implement**, following the UI rules (no uppercase labels, lucide icons, no gradients).
- [ ] **Step 4: Run** `cargo test -p celesta-editor --locked` — pass. The GUI cannot be launched from this shell: ask the user for a screenshot of the Plugins tab and the plugin page with `sharevox` and `voicevox` locked.
- [ ] **Step 5: Commit** `Show plugin dependencies in the Plugins tab and plugin page`.

### Task 9: Plugin build and release scripts handle dependencies

**Files:**
- Modify: `scripts/plugins/manifest.mts` (`PluginSource.dependencies`, `PLUGIN_SOURCE_KEYS`, `checkDependencies`, `pluginManifest`), `scripts/plugins/build.mts` (external, dependency declarations), `scripts/plugins/inputs.mts` (`PluginInputs.dependencies`, dependency inputs), `scripts/publish-plugins.py` (order)
- Test: `scripts/plugins/test/manifest.test.mts`, `scripts/plugins/test/build.test.mts`, `scripts/plugins/test/inputs.test.mts`, `scripts/test_publish_plugins.py`

**Interfaces:**
- Produces: `checkDependencies(source: Pick<PluginSource, 'id' | 'dependencies'>, sourcePath: string, followers: ReadonlySet<string>): void`; `pluginManifest(source, built, sourcePath, followers)` writes `dependencies` with `"workspace"` replaced by `celestaRange(built.celestaVersion)`; `followers` is the ids of `FOLLOWS_CELESTA`'s plugins (read from their plugin.json).

- [ ] **Step 1: Write the failing tests.** manifest: an `@`-key, a non-id, `builtin`, the plugin's own id, a requirement with `||`, and `"workspace"` from a non-follower or to a non-follower are refused (each message names the key); `"workspace"` between followers becomes `>=0.12.0-alpha.2, <0.13.0` for Celesta `0.12.0-alpha.2`; an empty object is left out. build: esbuild's `external` includes `@celesta-plugin/*`; a module importing `@celesta-plugin/<dep>` type-checks when `<dep>` is a sibling plugin folder (its declarations emitted first under `<out>/.dependencies/<dep>`) or a plugin folder on `CELESTA_PLUGIN_PATH` with `types`, and fails naming both places otherwise. inputs: a plugin's inputs include those of every plugin it depends on, transitively. publish: plugins are sent dependencies first, then by id (`sharevox` after `voicevox`; a cycle fails before sending anything).
- [ ] **Step 2: Run** `pnpm --dir scripts/plugins test` and `python3 -m unittest scripts/test_publish_plugins.py` — fail.
- [ ] **Step 3: Implement.** The type check maps each dependency with `compilerOptions.paths` (`"@celesta-plugin/<dep>": ["<declarations>/index.d.ts"]`) in the generated tsconfig.
- [ ] **Step 4: Run** both commands again — pass.
- [ ] **Step 5: Commit** `Build and publish plugins that depend on other plugins`.

### Task 10: Docs and handoff

**Files:**
- Modify: `packages/website/content/en/docs/05-(more)/05-plugins.md`, `packages/website/content/ja/docs/05-(more)/05-plugins.md`, `skills/celesta/references/plugins.md`, `skills/celesta/references/errors.md`
- Create: `docs/handoff/2026-12-05-plugin-dependencies.md`

- [ ] **Step 1: Write** "Plugins that need other plugins": for authors (`dependencies` in `plugin.json`, ids not packages, `"workspace"` for first-party, listing a plugin under development in `plugins.dependencies`), and for users (what `add` and `install --global` bring, `remove`, the lock's `format` 2, and each new message). Japanese page in the same structure. The skill's references: the manifest key and the new errors with what to do.
- [ ] **Step 2: Write the handoff note**: specification, implementation table, checks with their results, and what was not checked. It must not name or describe the registry service's repository.
- [ ] **Step 3: Run** `pnpm --dir packages/website run check`, then the whole check list:
  `cargo test -p celesta-registry-format -p celesta-plugin-host -p celesta-registry-client -p celesta-cli -p celesta-editor -p celesta-exporter -p celesta-mcp --locked --no-fail-fast`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo fmt --all -- --check`, `git diff --check`,
  `pnpm --dir scripts/plugins test`, `python3 -m unittest scripts/test_publish_plugins.py`.
- [ ] **Step 4: End to end**, with `HOME` set to a scratch folder: two plugins built with `build.mts` into a project folder (`dep` and `user`, `user` importing `@celesta-plugin/dep`), `plugins.dependencies: {"user": "0.1.0"}`, `celesta plugin install` locks both under `local` (format 2), and `celesta-exporter --react --allow-plugin user --allow-plugin dep ./film.tsx --frame 0` renders; with `dep` moved away, the export stops naming `dep`.
- [ ] **Step 5: Commit** `Document plugin dependencies`.
