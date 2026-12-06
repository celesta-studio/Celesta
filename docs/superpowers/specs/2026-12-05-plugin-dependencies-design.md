# Plugin dependencies: design

Status: for the maintainer's approval (2026-12-05). A project: it touches the plugin
manifest, the registry format, resolution, the lock, discovery, the `celesta` command,
the editor's Plugins tab, and the user guide.

## Intent

A plugin can declare that it needs other plugins, at version requirements:

```json
{
  "id": "sharevox",
  "dependencies": {
    "voicevox": "^0.12.0"
  }
}
```

The case that started it: SHAREVOX is a speech engine that is almost VOICEVOX. A
`sharevox` plugin should import `@celesta-plugin/voicevox` and keep only what differs,
instead of copying the VOICEVOX code. Importing already works when `voicevox` happens to
be installed, because a plugin's module is bundled into the entry and its
`@celesta-plugin/<id>` imports go through the same resolver as the entry's
(`packages/cli/src/cli.ts`). What is missing is a way to say so, and for Celesta to
lock, install, and check the plugins a plugin needs, so a project that adds `sharevox`
gets `voicevox` too (maintainer's decision: resolve transitively, approach A below).

## Goals

- `plugin.json` and `celesta-plugin.json` take `dependencies`: plugin id to a Cargo
  version requirement, the syntax `plugins.dependencies` already uses.
- The registry publishes each version's `dependencies` in `index/<id>.json`.
- `celesta plugin add sharevox`, `install`, and `update`, and the editor's registry
  actions, resolve the plugins `sharevox` needs, lock them, and install them, without
  writing them into `celesta.config.json`.
- One version of each id per project, as today: every requirement on an id, from the
  project and from each locked plugin, must hold for the one locked version.
- Installing a plugin for this computer (`install --global`, the editor) installs what
  it needs too, and keeps what another global plugin still needs.
- The repository's build and release scripts handle a first-party plugin that depends
  on another.
- A plugin whose dependency cannot run does not run either, and says why.
- The lock can still be checked without the network.

## Non-goals

- Dependencies on the runtime packages (`@celesta.studio/*`). They ship with Celesta at
  its version, so the manifest's `celesta` range already covers them (the `Manifest`
  docs say so). A key that is not a plugin id is refused, naming `celesta` as the place
  for it (designer's call; the request's example had `@celesta.studio/character`).
- Dependencies on media plugins. Media plugins are global tools with their own pin and
  priority rules; a module cannot import one. The registry refuses such a dependency at
  publish and resolution refuses it too (designer's call).
- Optional, peer, or development dependencies; features; several versions of one id.
- npm packages. A plugin bundles what it needs from npm, as `code` does.
- The SHAREVOX plugin itself. It is the first user of this and will be a first-party
  plugin in this repository (maintainer, 2026-12-05), built in a later change; this
  change makes the repository's tooling ready for a first-party plugin that depends on
  another.
- The web editor (`packages/web`), which serves only bundled packages.

## Anti-goals

- A plugin running against a version of its dependency outside its requirement, or with
  its dependency missing, and failing somewhere deep in its module. Discovery stops it
  first with a message that names the dependency.
- Transitive plugins appearing in `celesta.config.json`. The config is what the user
  asked for; the lock records what that needs.
- A lock that an older Celesta misreads. An older Celesta would take the transitive
  entries for orphans and stop exports with "does not match celesta.config.json". It
  should say "update Celesta" instead.

## Approaches

The maintainer picked A.

- **A. Resolve transitively (picked).** The registry publishes each version's
  dependencies, and resolution follows them, as npm and Cargo do. The user adds one
  plugin and gets what it needs. Costs a registry format field, a publish check, and a
  resolver that handles requirements from several sources.
- **B. Check only.** The manifest declares dependencies; locking and discovery stop with
  "sharevox needs voicevox ^0.12; run `celesta plugin add voicevox`". No registry change,
  but every user repeats what the plugin already knows, and the config fills with plugins
  the user never asked for.

## Design

### Manifest

- `plugin.json` gains `dependencies`, which `scripts/plugins/build.mts` checks and
  copies into `celesta-plugin.json`. Left out when empty.
- Each key is a plugin id (the host's id rule) other than the plugin's own and other
  than `builtin`. A key that is not an id is refused; one starting with `@` says
  "runtime packages ship with Celesta; the manifest's `celesta` range covers them".
- Each value is a Cargo version requirement (`semver::VersionReq`, the index schema's
  `celesta` grammar: no `||`, no hyphen ranges, no build metadata).
- `celesta_plugin_host::Manifest` reads `dependencies` leniently, as it reads `media`:
  an entry it cannot use is left out and discovery reports it
  (`DiscoveryError::BadDependency`), so one bad entry does not hide the plugin's other
  problems. An older Celesta ignores the key.

### Registry format

- A version entry of `index/<id>.json` gains optional `dependencies`, an object from id
  to requirement, left out when empty. `format` stays 1: clients ignore unknown fields.
- The schema reuses the `celesta` requirement pattern through a new `$defs` entry,
  `requirement`. `VersionEntry::dependencies` is a `BTreeMap<String, VersionReq>`; a bad
  id or requirement is `FormatError::InvalidDependency`.
- Fixtures: `index-third-party.json` gains a version with dependencies; invalid
  fixtures for a bad id and a bad requirement. `fixtures/signed/` is regenerated.
- The README's publish contract says what the registry checks when a version is
  published: every key a registry id other than the plugin's own; every value in the
  requirement grammar; every id a registered plugin that is not a media plugin and has a
  published version, not withdrawn, that the requirement matches. The registry does not
  check that the whole graph resolves; that depends on the project.

### Resolution (`celesta-registry-client`)

- Requirements on an id come from three places: the project (`plugins.dependencies`),
  each registry version chosen (its index entry's `dependencies`), and each plugin a
  project folder supplies for an id in the graph (its manifest's `dependencies`). A
  plugin that sits in `plugins.paths` but that nothing requires is not locked today, and
  its dependencies are not resolved either (designer's call): an author developing
  `sharevox` in a project lists it in `plugins.dependencies`, which locks it from its
  folder (`local`) and its dependencies with it. The guide says so.
- One version per id, chosen as today (newest first; not yanked, withdrawn, or blocked;
  its `celesta` range holds; it covers the project's targets, else the host with a
  warning), and now also within every requirement on the id. A project folder still
  takes an id when its plugin's version meets every requirement.
- Kept entries: a previously locked version stays unless `update` names its id or it no
  longer meets every requirement. `celesta plugin update sharevox` can therefore move
  `voicevox` only when the new `sharevox` needs it to.
- The resolver searches depth-first, newest candidate first, and backtracks when an id
  has no candidate that meets every requirement. Plugin graphs are small; the search is
  bounded (a fixed number of steps) and fails with a message rather than run long
  (designer's call).
- Fetching follows the graph: an index is fetched the first time an id is required.
- Cycles are allowed: one version per id makes them harmless. The repository's build and
  publish scripts still refuse a cycle among the repository's own plugins, which could be
  neither type-checked nor published in order.
- A dependency on a media plugin, or on an id the registry and the project's folders do
  not have, fails.
- Errors name every requirement on the id and where it comes from:
  `no version of voicevox meets every requirement: the project asks for =0.11.0, sharevox 0.12.0 asks for ^0.12.0`.

### Lock (`celesta.lock`)

- Transitive registry plugins go in `plugins`, transitive project folder plugins in
  `local`, like the project's own. Each entry gains `dependencies`, its version's
  requirements, left out when empty, so the lock is checked without the registry or the
  folders.
- Which entries the project asked for is not stored: it is `plugins.dependencies`.
- `format` is 2 when an entry has `dependencies`, else 1, so locks without them keep
  their bytes and an older Celesta refuses a lock it would misread with its
  "update Celesta" error (designer's call). This build reads both.
- `check_lock` computes the closure: the project's dependencies, then each locked
  entry's `dependencies`, and so on. An id in the closure must be locked within every
  requirement on it; a locked id outside the closure is an orphan.
  `LockProblem::OutOfDate` keeps its message.

### Discovery (`celesta-plugin-host`)

- After discovery settles which plugin takes each id, each running plugin's
  `dependencies` are checked against the running plugins, whatever their source. A
  plugin whose dependency is missing, outside the requirement, waits for approval, or
  was itself skipped, is skipped with `DiscoveryError::UnmetDependency`. It repeats
  until nothing changes, so a chain skips together:
  - `plugins/sharevox was skipped: it needs voicevox ^0.12.0, and no plugin voicevox can run`
  - `…, and voicevox 0.11.0 is the one that runs`
  - `…, and voicevox waits for your approval`
- A locked plugin skipped this way is `LockProblem::Unsatisfied` with that reason, so the
  exporter and the MCP server stop before rendering, as for any locked plugin that
  cannot run. The editor lists it in Problems.

### The `celesta` command

- `add` and `install` print each transitive entry they lock with what needs it:
  `locked voicevox 0.12.0 (needed by sharevox)`.
- `remove <id>` drops the id from the config, then drops every lock entry no longer in
  the closure. If the id is still needed, it stays locked and the command says
  `voicevox stays locked: sharevox needs it`.
- `list` marks transitive entries `(needed by sharevox)`.
- `info` prints `dependencies:` for the highest version, one line for each.
- `--json` gains `neededBy` (an array of ids) on lock entries and `dependencies` in `info`.

### Global installs

Installing without a project follows dependencies too (maintainer, 2026-12-05):

- `celesta plugin install --global sharevox`, and the editor's install for this computer,
  resolve `sharevox` and its dependencies with the same resolver (no lock; the
  requirements are the asked-for one and each chosen version's `dependencies`). A global
  plugin already installed at a version that meets every requirement is kept.
- Each dependency is installed and listed in `settings.json`'s `registryPlugins` like any
  global plugin, with `for`: the ids it was installed for (absent for one the user asked
  for). Installing it later by name drops `for`.
- Uninstalling `voicevox` while a global plugin that needs it is installed is refused:
  `voicevox is needed by sharevox; uninstall sharevox first`. Uninstalling `sharevox`
  removes it from the `for` of each entry, and uninstalls an entry whose `for` becomes
  empty.
- Whether a global plugin needs another is read from its installed manifest in the
  store, so an entry the user asked for still counts.
- An older Celesta ignores `for`, and drops it when it rewrites the settings; such an
  entry then counts as one the user asked for. `RegistryPlugin` keeps unknown keys from
  now on.

### Editor

- The Plugins tab's **This project** section lists transitive entries with
  "Needed by sharevox". It offers no Remove for them, since the config does not list
  them. Global entries installed for another plugin say so too, and their Uninstall
  gives the refusal above.
- The plugin page shows the version's dependencies.
- The registry actions go through `celesta-registry-client`, so they resolve the same way.

### Building and publishing plugins (`scripts/plugins`, `scripts/publish-plugins.py`)

- `build.mts` leaves `@celesta-plugin/*` imports out of the bundle, as it does `react`
  and `@celesta.studio/*`: the runtime resolves them to the dependency's module, so the
  dependency is never bundled into the dependent.
- It type-checks a module against its dependencies' declarations, mapping
  `@celesta-plugin/<id>` (`paths`) to each dependency's `js/index.d.ts`, found in the
  plugins built earlier in the same run, else in the plugin folders of
  `CELESTA_PLUGIN_PATH` (where a third-party author points at an installed copy). A
  dependency it cannot find stops the build, naming both places.
- Within one run it builds dependencies before their dependents.
- A first-party plugin that follows Celesta's version (`FOLLOWS_CELESTA`) writes
  `"workspace"` for a dependency on another such plugin, and the build writes the same
  range it writes for `celesta` (`celestaRange`, such as `>=0.12.0-alpha.2, <0.13.0`),
  so pre-releases match each other. `"workspace"` anywhere else is refused.
- `affected.mts`: a plugin's inputs include its dependencies' inputs, so a change to
  `voicevox` tests `sharevox` too.
- `publish-plugins.py` sends plugins in dependency order (dependencies first, then by
  id), since the registry refuses a version whose dependency has no matching published
  version.

### Project types

The declarations of every locked plugin, transitive ones included, are staged in
`.celesta/plugins/<id>/`, so `sharevox`'s declarations can import
`@celesta-plugin/voicevox` in the user's project.

### Docs

- The user guide's plugins page (en, ja): "Plugins that need other plugins" for authors
  (`dependencies` in `plugin.json`) and for users (what `add` locks, `remove`, the
  messages).
- The Agent Skill's `references/plugins.md` and `references/errors.md`.
- `crates/registry-format/README.md`, and a handoff note,
  `docs/handoff/2026-12-05-plugin-dependencies.md`.

## Rollout

The format change lands first; the registry starts serving `dependencies` after it.

An older Celesta that resolves a plugin with dependencies ignores them: it locks the
plugin alone, and the plugin's import of its dependency fails. Only plugins whose
`celesta` range includes an older Celesta can be resolved there. First-party plugins
follow Celesta's minor version, so this concerns third-party plugins with wide ranges.

## Left to the builder

- Names of types and functions, and where in each crate the pieces go.
- The bound on the resolver's search and its message.
- The exact wording of messages, following the existing ones.
