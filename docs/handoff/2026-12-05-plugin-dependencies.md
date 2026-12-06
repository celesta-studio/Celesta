# Plugins that depend on other plugins (2026-12-05)

Design: [`docs/superpowers/specs/2026-12-05-plugin-dependencies-design.md`](../superpowers/specs/2026-12-05-plugin-dependencies-design.md).
Plan: [`docs/superpowers/plans/2026-12-05-plugin-dependencies.md`](../superpowers/plans/2026-12-05-plugin-dependencies.md).

## Problem

A plugin could already import another plugin's module
(`@celesta-plugin/voicevox` from a `sharevox` plugin): a plugin's module is
bundled into the entry, and its imports go through the entry's resolver. But
nothing said so. A project that added `sharevox` did not get `voicevox`, the
lock did not record it, and a missing or wrong `voicevox` failed deep in
`sharevox`'s module.

## Specification

This records the code as built; where a review ruling refined the design,
the ruling is what is described.

1. **Manifest.** `plugin.json` and `celesta-plugin.json` take
   `dependencies`: plugin id to a Cargo version requirement, left out when
   empty. `celesta_plugin_host::Manifest::dependencies` reads it leniently:
   an entry it cannot use is left out and reported as
   `DiscoveryError::BadDependency` (`<manifest>: a dependency was left out:
   <reason>`), so one bad entry does not hide the plugin. Refused: a key
   starting with `@` (`runtime packages ship with Celesta; the manifest's
   celesta range covers them`), `builtin`, the plugin's own id, a key that
   is not an id, and a value that is not a requirement. Media plugins are
   refused by resolution, by `build.mts`, and by the registry at publish,
   since discovery has no registry kind for the target. A media plugin
   cannot have dependencies itself (it runs as its own program and cannot
   import a module): `checkDependencies` refuses them in its `plugin.json`,
   and `lock_project` (through `resolve_project`) fails before writing
   anything when a media plugin of the project's folders that the project
   lists declares them (`ProjectError::MediaWithDependencies`: `acme.codec
   is a media plugin; media plugins cannot have dependencies`, JSON code
   `media_dependency`), rather than lock it without them.
2. **Registry format.** A version entry of `index/<id>.json` gains optional
   `dependencies` (`VersionEntry::dependencies`, `BTreeMap<String,
   VersionReq>`); `format` stays 1. The schema's new `$defs/requirement`
   is the `celesta` pattern. A bad key or requirement is
   `FormatError::InvalidDependency`. The README's publish contract lists
   what the registry checks at publish, as a client sees it: each key a
   registry id other than the plugin's own; each value in the grammar; each
   id a registered, non-media plugin with a published, not withdrawn
   version the requirement matches. The graph as a whole is checked by the
   client.
3. **Resolution** (`celesta-registry-client::resolve`). Requirements on an
   id come from the project (`Requirer::Project`), each chosen registry
   version, and each chosen project-folder plugin (`Requirer::Plugin`).
   Depth-first, smallest unchosen id first, candidates best first,
   backtracking on a dead end, bounded by `STEPS` (10 000;
   `ResolveError::TooComplex`). A project folder's plugin is the first
   candidate for an id and is taken only within every requirement,
   including ones that arrive later; otherwise the registry's candidates
   follow (fetched lazily: `IndexNeeded`, looped on by
   `resolve_fetching`). A folder takes its id whenever its version meets
   every requirement on the id in the final resolution and the installed
   global plugins' constraints on it (item 7). This is checked
   per resolution, not per id: a complete resolution that gives such an
   id to the registry's copy (the folder's own dependencies failed) is
   refused at the leaf (`Search::complete`) and the search backtracks, so
   another branch whose requirements rule the folder out still takes the
   registry's version (`acme.tool` 1.0.0 needing `acme.lib ^2` beside a
   folder `acme.lib` 1.0.0). When no branch works and a leaf was refused
   so, `folder_error` searches again with the folder as those ids' only
   candidate, only for the error, which names the failing dependency
   (`no version of core meets every requirement: voicevox 0.12.5 asks
   for ^2`). The registry fallback is only for a folder version that
   fails a requirement or a constraint on its own id. A folder plugin that
   nothing requires is not
   locked, and its dependencies are not resolved: an author lists a plugin
   under development in `plugins.dependencies`. Kept entries: a locked
   version stays unless `update` names it or it no longer meets every
   requirement. With `Update::Only`, the ids whose entries in the
   previous lock lead to a named id (and are not named) are chosen
   first, then the named ids, then the rest (`early_ids`). So a kept
   plugin that needs the named id is pinned first, and the named id
   then takes its newest version within that plugin's requirement
   (`update voicevox` keeps `sharevox` 1.0.0 needing `^1`, and moves
   `voicevox` within `^1`), before a kept entry it would need to move
   is pinned, whatever order the ids sort in. A needer that the named id
   itself reaches through the previous lock's `dependencies` (a cycle
   with it) is not ranked first, so `update t` with `t` and `l` needing
   each other can still move both. `add <id>` of an id the lock holds as
   a dependency goes the same way. New errors: `Conflict` (`no version of voicevox meets every
   requirement: the project asks for =0.11.0, sharevox 0.12.0 asks for
   ^0.12.0[: <why the fitting one was refused>]`), `MediaDependency`,
   `TooComplex`, `NotFound` (`… is neither in the registry nor in a plugin
   folder of the project (needed by …)`).
4. **Lock.** Entries in `plugins` and `local` gain `dependencies`, left out
   when empty. `format` is 2 when an entry has them, else 1, so locks
   without them keep their bytes; a Celesta before this change refuses
   format 2 with its existing "update Celesta" error. `Lockfile::
   requirements`, `needed_by`, and `retain_needed` compute the closure;
   `check_lock` requires every id in the closure to be locked within every
   requirement on it and treats the rest as orphans (`OutOfDate`, message
   unchanged). `check_lock` reads only the lock, so a format 1 lock of a
   plugin whose build needs another passes it. `install_locked` therefore
   checks, once every build is held or installed, each build's manifest
   `dependencies` against the lock, and fails without changing it when one
   is not pinned within its requirement
   (`ProjectError::UnlockedDependency`: `` celesta.lock is out of date:
   sharevox needs voicevox ^1, which it does not lock; run `celesta plugin
   update sharevox` ``, JSON code `lock_out_of_date`). Plain `celesta
   plugin install`, which went through `install_locked` when the lock
   covered the config, locks the project again on that error instead of
   reporting `celesta.lock is satisfied`; `--locked` and `--offline` fail.
5. **Discovery.** After discovery settles each id, each running plugin's
   dependencies are checked against the running plugins, whatever their
   source, until nothing changes, so a chain skips together
   (`DiscoveryError::UnmetDependency`, `DependencyState`):
   - `<dir> was skipped: it needs voicevox ^0.12.0, and no plugin voicevox can run`
     (missing, turned off, or itself skipped);
   - `…, and voicevox 0.11.0 is the one that runs`;
   - `…, and voicevox waits for your approval; allow it in the app's Plugins
     tab; celesta-exporter also takes --allow-plugin voicevox`.

   For the locked copy the plugin is `LockProblem::Unsatisfied`, so the
   exporter and the MCP server stop before rendering. Its message ends
   `` ; run `celesta plugin update <id>` `` only when the lock does not pin
   the dependency within the requirement (a format 1 lock written before
   the plugin needed it, a lock entry outside the requirement, or a stale
   local manifest): `UnmetDependency::error` sets
   `DiscoveryError::UnmetDependency::update`. A dependency the lock pins
   within the requirement names no update (its own message, such as `it is
   not installed`, says what to do), and a waiting one says how to allow it
   instead.
6. **Project commands.** `add`, `install`, and `update` lock what the
   project's plugins need without writing it into `celesta.config.json`.
   `add <id>` without a requirement chooses the version to write with
   `added_version`: a resolution of the whole project (its requirements,
   lock, and folders, as `lock_project` resolves it) with `id` added at
   `*` and named for update, so a dependency only a project folder
   satisfies, or an existing requirement that rules out the newest
   version of a dependency, no longer makes it fail where `add <id>@<req>`
   succeeds. The media check and the rollback are unchanged.
   `add` and `install` print `locked voicevox 0.12.0 (needed by sharevox)`
   for each transitive entry they lock; `update`'s change lines end
   `(needed by …)`; `list` marks entries `(needed by …)` and `--json` gives
   `neededBy`; `info` prints `dependencies:` and one `  <id> <req>` line
   for the highest version, in text only (`info` has no JSON output). `remove`
   drops the id from the config, then every lock entry outside the closure:
   it prunes the whole lock to the closure, so it also drops entries that
   were already orphans before the removal, not only what the removed id
   needed; an id still needed stays locked and the command prints `voicevox stays
   locked: sharevox needs it`. A media plugin a project lists stays locked
   from its folder outside resolution, as before.
7. **Global installs.** `install_global` resolves the asked-for plugin and
   its dependencies for the host. Each dependency is recorded in
   `settings.json`'s `registryPlugins` with `for` (`RegistryPlugin::
   needed_for`; unknown keys are now kept). An installed global version that
   fits is preferred (`prefer`). The installed manifests of the other global
   plugins constrain any id that gets chosen (`constraints`), so an install
   that would move a dependency another global plugin needs fails with
   `Conflict` naming that plugin. A constraint holds only when the
   resolution does not choose its requirer. While the requirer can still
   be chosen in a branch, that is known only once the resolution is
   complete, so each complete resolution is checked against the
   constraint (`Search::complete`), and an installed plugin that the new
   one replaces through another id (`acme.app` → `acme.wrapper` →
   `acme.tool` 2.0) no longer holds back an id chosen before it. The
   requirer can still be chosen when it is required, or when an id
   required and not chosen yet reaches it through the `dependencies` of
   a version the branch can still choose, in the indexes held, a project
   folder's plugin, or the previous lock (`Search::reachable`). A version
   counts only when it meets what the ids chosen require of its id, which
   only grows along a branch, so a version the branch rules out does not
   keep a constraint waiting. An id whose index is not fetched yet counts
   as reaching anything, and no index is fetched for this; it is worked
   out once per step.
   Once the requirer cannot be chosen (`Search::settled`), the constraint
   holds whatever comes next and prunes at once: the constrained id's
   versions that break it are dropped at its step, and a version already
   chosen that breaks it ends the branch. So that the other constraints
   do not turn a quick success into `TooComplex`, an id's registry
   candidates that meet the constraints applying at that point
   (requirer not chosen yet) are tried first, in their usual order (a
   stable sort in `Search::search`); the leaf check still decides, so
   the search stays complete. A
   resolution a constraint refused is recorded as the search meets it,
   like any other dead end (`Search::refused`): as the first error when
   no version meets the requirements and the constraint together, else
   as the first clash, so the error names the constraint (`no version of
   lib meets every requirement: app 2.0.0 asks for ^2, x 1.0.0 asks for
   ^1`) rather than a later branch's. Installing a plugin by name empties its
   `for`; `update_global` (the editor's Update) keeps it. The settings are read
   again after the downloads, and only the install's entries (versions,
   tree hashes, `for`) are merged into what is saved then, so a change
   another process saved meanwhile (the app turning a plugin off) stays.
   When the other global plugins' ids or versions changed meanwhile, the
   resolution's constraints may not hold, so nothing is recorded:
   `ProjectError::GlobalPluginsChanged` (`the plugins installed for every
   project changed while sharevox was being installed; run the command
   again`, JSON code `settings`). The builds stay in the store for
   `celesta plugin gc`. `uninstall_global`
   first computes what goes: the id and the entries whose `for` empties,
   keeping any that a staying plugin still needs (an entry asked for by
   name stays unless it is the id). It refuses only while a global plugin
   that stays needs the id in its installed manifest
   (`ProjectError::NeededBy`: `voicevox is needed by sharevox; uninstall
   sharevox first`), so a dependency installed for the id that needs it
   back (A 1.1 needs B, B needs A `^1`) goes with it. `install --global` prints
   `installed voicevox 0.12.0 for sharevox` only for a dependency it
   installed or moved; `--json` lists every dependency first, `installed`
   or `kept`, with `neededBy`.
8. **JSON error codes.** `dependency_conflict`, `media_dependency`,
   `resolution_too_complex`, `plugin_not_found` (resolution's `NotFound`,
   alongside the existing project `NotFound`), and `plugin_needed`
   (`NeededBy`). The `celesta` command has no uninstall, so today only the
   editor can produce `NeededBy`; the code is mapped for completeness.
9. **Editor.** This project rows say `Needed by sharevox`, with no Remove
   when the config does not list the id (a listed and needed row keeps
   Remove). Global rows say `Installed for sharevox`, and keep Uninstall,
   whose refusal is the feedback. `requirement_unmet` treats a `Conflict`
   with a project requirement as liftable by a config rewrite. The plugin
   page shows the latest version's dependencies under Dependencies, each a
   link to that plugin's page. The footer's offer stays without fetching
   (`IndexNeeded` counts as offerable); install reports dependency problems.
10. **Scripts.** `build.mts` checks `dependencies` (registry id rule, the
    requirement grammar without build metadata, no `@` key, no `builtin`,
    not itself, no media plugin), keeps `@celesta-plugin/*` external, and
    type-checks a module against each dependency's declarations: those it
    emits from source for the plugin folder of that id beside the plugin's,
    else the installed copy on `CELESTA_PLUGIN_PATH`. A plugin in
    `FOLLOWS_CELESTA` may write `"workspace"` for another such plugin, which
    becomes `celestaRange`. `inputs.mts` adds a plugin's dependencies'
    inputs to its own, so `affected.mts` tests dependents.
    `publish-plugins.py` sends plugins in dependency order and fails on a
    cycle before sending anything. So the build and publish scripts refuse
    a dependency cycle among the repository's plugins (they could be
    neither type-checked nor published in order), although the resolver
    accepts cycles.
11. **Project types.** No change: the existing project-types refresh stages
    the declarations of every discovered plugin, transitive ones included,
    in `.celesta/plugins/<id>/` (see End to end).

## Implementation

| Commit | Change |
| --- | --- |
| `26b4e2a5` Carry plugin dependencies in the registry index | `crates/registry-format`: `VersionEntry::dependencies`, schema `$defs/requirement`, `InvalidDependency`, fixtures, README publish contract. |
| `6b89f41a` Read plugin dependencies in manifests and the lock | `crates/plugin-host`: `Manifest::dependencies`, `BadDependency`, lock `dependencies` and format 2, `Requirer`, closure in `check_lock`, `RegistryPlugin::needed_for` and kept keys. |
| `f9675914` Stop a plugin whose dependency cannot run | `crates/plugin-host/src/approval.rs`, `manifest.rs`: the unmet-dependency pass and `UnmetDependency`; locked copies become `Unsatisfied`. |
| `09c73489`, `1357c9a2` Resolve plugin dependencies transitively | `crates/registry-client/src/resolve.rs`: the backtracking search, folder candidates, new errors. |
| `1184f73b` Lock the plugins a project's plugins need | `project.rs`, `edit.rs`, `offer.rs`: `resolve_fetching`, `project_folders`, `remove_dependency` pruning (`RemoveOutcome`). |
| `38a8555c`, `9fee2775`, `42131cab` Global installs | `project.rs`: `install_global`, `update_global`, `uninstall_global`, `NeededBy`; `resolve.rs`: `prefer` and `constraints`; editor state wiring. |
| `f5d246b0`, `2131794c` The `celesta` command | `crates/cli`: transitive lock lines, `stays locked`, `list` marks and `neededBy`, `info` dependencies, `install --global` lines and JSON, error codes. |
| `9ea11c1f` The editor | `plugins_tab_model.rs`, `plugins_panel.rs`, `plugin_page/`, `registry/state.rs`. |
| `b232fbed` Scripts | `scripts/plugins/{build,manifest,version,inputs}.mts`, `scripts/publish-plugins.py`, tests. |
| `d76b44fd` Document plugin dependencies | User guide (en, ja) "Plugins that need other plugins" and updated rows; `skills/celesta/references/{plugins,errors}.md`; this note. |
| `a6e888cd` Let a named update move what it needs | `resolve.rs`: `early_ids`; `update <id>` no longer defeated by id order (review C3). |
| `27c03549` Check a folder plugin's claim per resolution, not per id | `resolve.rs`: `Search::complete` refuses a resolution passing over a folder plugin; `folder_error` only for the error (review C5). |
| `0758a117` Check global constraints on the complete resolution | `resolve.rs`: constraints checked at the leaf, not while searching (review C4). |
| `849845fb` Choose an added plugin's version from the whole project | `project.rs`: `resolve_project`, `added_version`; the CLI's `add` without a requirement (review C2). |
| `6e44c173` Let a global plugin go with a dependency that needs it back | `project.rs`: `uninstall_global` refuses only for a plugin outside what goes (review C7). |
| `6f1d1ccb` Merge a global install into the settings as saved | `project.rs`: settings read again before saving, `GlobalPluginsChanged` (review C8). |
| `e2af71f4` Refuse dependencies in a media plugin | `project.rs`: `MediaWithDependencies`; `scripts/plugins/manifest.mts` `checkDependencies` (review C6). |
| `34c83403` Check a locked build's dependencies before calling the lock satisfied | `project.rs`: `install_locked` reads the held builds' manifests, `UnlockedDependency`; the CLI's `install` locks again (review C9). |
| `215a706b` Pin a kept plugin before the dependency an update names | `resolve.rs`: `early_ids` ranks a named id's needers before it (review round 2, I-1). |
| `89688106` Try versions within the global constraints first | `resolve.rs`: candidates meeting the constraints that apply go first (round 2, I-2). |
| `29ec8fb3` Tell a constraint's conflict in the order the search meets it | `resolve.rs`: `Search::refused` records into `first` or `clash` (round 2, M-1). |
| `1981f29d` List the review fixes in the plugin dependencies handoff | This table's review-fix rows. |
| `16417ecc` Let a named update move a plugin in a cycle with it | `resolve.rs`: `early_ids` leaves a named id's cycle partners unranked (round 3). |
| `86b750bf` Apply a constraint once its requirer cannot be chosen | `resolve.rs`: `Search::settled` and `Search::reachable` prune by a constraint whose requirer no remaining id can reach (round 4). |
| This change: Follow only the versions a branch can still choose | `resolve.rs`: `Search::reachable` skips versions the branch rules out and runs once per step; `Search::complete` passes over no folder plugin a constraint refuses (round 5). |

## Checks

Run in this worktree on macOS (Apple M4), with `PKG_CONFIG_PATH` pointing at
Homebrew's `ffmpeg@8`, on top of `b232fbed`.

| Command | Result |
| --- | --- |
| `pnpm --dir packages/website run check` | No issues (only the existing OGP warnings). |
| `cargo test -p celesta-registry-format -p celesta-plugin-host -p celesta-registry-client -p celesta-cli -p celesta-editor -p celesta-exporter -p celesta-mcp --locked --no-fail-fast` | First run: 60 failures, while other heavy jobs ran at the same time: `celesta-codec-test` was not built (the exporter's and MCP's codec tests say so), and plugin programs written as shell scripts did not answer within 5 s (`child::tests`, `media::tests::sibling`, the CLI's `audit_reports_an_installed_plugin_that_cannot_launch`). After `cargo build -p celesta-codec-test`, with nothing else running: 2005 passed, 21 failed, all in `celesta-plugin-host`'s `child::tests` and `media::tests::sibling` with the same 5 s timeout (`child.rs` and `media.rs` are unchanged by this work). Rerun alone, `child::tests` passed; `media::tests::sibling` failed 8 of 18 in parallel (including the known flake `a_process_left_holding_stderr_does_not_delay_the_diagnostic`) and passed 18 of 18 with `--test-threads=1`. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed. |
| `cargo fmt --all -- --check`, `git diff --check` | Passed. |
| `pnpm --dir scripts/plugins test` | 346 passed (15 files). |
| `python3 -m unittest scripts/test_publish_plugins.py` | 19 passed. |

## End to end

With `HOME` set to a scratch folder, so the user's store and settings were
untouched, and the `celesta` and `celesta-exporter` binaries built from this
tree (`target/debug`). Two module-only plugins, `dep` 0.1.0 (exports a color)
and `user` 0.1.0 (`"dependencies": { "dep": "^0.1.0" }`, imports
`@celesta-plugin/dep` and draws a square in that color), were built by
`node scripts/plugins/build.mts <src>/dep <src>/user --out <project>/plugins`.
The built `user/js/index.js` keeps `import { DEP_COLOR } from
"@celesta-plugin/dep"`, and its manifest carries `dependencies`. The project:
`plugins.dependencies: { "user": "0.1.0" }`, `plugins.paths: ["./plugins"]`.

- `celesta plugin install` printed `locked dep 0.1.0 from plugins/dep (needed
  by user)` and `wrote celesta.lock`. The lock is `"format": 2`, with both
  under `local` and `local.user.dependencies: { "dep": "^0.1.0" }`.
  `install --locked --offline` then said `celesta.lock is satisfied`.
- `celesta-exporter --react --allow-plugin user --allow-plugin dep ./film.tsx
  out.png --frame 0` rendered the square in `dep`'s color.
- With `plugins/dep` moved away, the same export stopped before rendering:
  `the project's locked plugins are not installed: dep 0.1.0 (there is no
  plugin in plugins/dep); user 0.1.0 (<project>/plugins/user was skipped: it
  needs dep ^0.1.0, and no plugin dep can run; run `celesta plugin update
  user`); run `celesta plugin install``. Without `--allow-plugin dep` it
  stopped the same way. (Recorded before the final fixes. Since then the
  first message has no update hint, as the lock pins `dep` within
  `^0.1.0`, and without `--allow-plugin dep` it says `dep waits for your
  approval; allow it in the app's Plugins tab; celesta-exporter also takes
  --allow-plugin dep`; unit tests in `approval.rs` cover both, not re-run
  end to end.)

## Not checked

- `.celesta/plugins/` in the e2e project: the command-line tools never stage
  project types; only the editor does, when it opens a project that ran
  File > Set Up TypeScript (`refresh_typescript_support` with
  `FoundPlugins::declared()`, the running and waiting plugins). The folder
  did not exist after `install` and the export, as expected. The editor
  could not be launched from this session, so staging both plugins'
  declarations was not observed. By reading the code: both are staged when
  both run or both wait; a plugin skipped for an unmet dependency is neither,
  so its declarations are not staged.
- The editor's rows (`Needed by`, `Installed for`, the plugin page's
  Dependencies) were checked by the editor's tests only, not on screen.
- Global installs and uninstalls with dependencies, and the registry's
  refusal at publish, were checked by tests against the test registry only,
  not against `https://registry.celesta.studio`.
