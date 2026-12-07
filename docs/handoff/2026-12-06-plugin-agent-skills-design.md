# Plugin Agent Skills (design, 2026-12-06)

## Intent

Celesta expects coding agents (Claude Code, Codex, …) to make videos for its
users. An agent learns Celesta from the Celesta Agent Skill
(`skills/celesta`, installed with `npx skills add mika-f/celesta`) or the
`Celesta-mcp` `docs` tool. A plugin a project adds, such as VOICEVOX, brings
no knowledge of its own: the agent uses it blind, unless the core skill
happens to document it. Today the core skill documents every first-party
plugin (VOICEVOX, AivisSpeech, SHAREVOX, COEIROINK, code, score, Lottie, VRM)
whether or not a project uses it, and can document no third-party plugin.

This change lets a plugin ship Agent Skills, puts the skills of the plugins
a project uses into the project's agent skill folders, and moves the
first-party plugins' documentation out of the core skill into the plugins'
own skills.

## Goals

- A plugin can ship one or more Agent Skills in its folder.
- `celesta skills sync` copies the skills of the plugins a project uses into
  the project's `.claude/skills/` and `.agents/skills/`, and removes the ones
  of plugins the project no longer uses. `celesta skills list` shows them.
- Adding, installing, updating, and removing plugins, from `celesta plugin`
  and from the desktop app, syncs skills on its own, into agent folders the
  project already has.
- `Celesta-mcp`'s `docs` tool serves the skills of the project's plugins.
- The first-party plugins' documentation moves from `skills/celesta/` into
  `plugins/<id>/skills/`; the core skill keeps a short list of what each
  first-party plugin provides and how to add it. This happens in two phases
  (see "Phases").

## Non-goals

- Skills for globally installed plugins (media plugins, `registryPlugins`,
  the user plugin folder, `CELESTA_PLUGIN_PATH`): they belong to no project.
- Installing the core Celesta skill; `npx skills add` keeps doing that.
- Registry-side changes. The skills are files in the plugin folder, covered
  by its `tree_hash` like any other file; index and search files are
  unchanged.
- Agent folders other than `.claude/skills/` and `.agents/skills/`.

## Anti-goals

- Writing `.claude/` or `.agents/` into a project that does not use agents,
  without being asked.
- Overwriting or deleting a skill folder Celesta did not write, or one the
  user edited after Celesta wrote it.
- An agent losing documentation it has today for a plugin the project uses.

## Approaches

1. **Copy into the project (chosen).** Copy each skill into the project's
   agent folders and mark each copy as Celesta's. Works offline, for every
   agent, and can be committed. Same idea as the plugin declarations
   `install_plugin_types` copies into `.celesta/plugins/`. Costs a duplicate
   of each skill in the project.
2. **Symbolic links into the store.** Dropped: Windows needs Developer Mode,
   links name machine-specific store paths so they cannot be committed, and
   `celesta plugin gc` can leave them dangling.
3. **Serve through `Celesta-mcp` only.** Dropped as the main path: agents
   without the MCP server registered get nothing, and Claude Code's
   description-triggered skill loading does not apply. Kept as a complement,
   because moving first-party docs out of the core skill would otherwise take
   them out of the `docs` tool.

The maintainer chose 1 plus the MCP part of 3, and scope B (move the
first-party docs too).

## Design

### Plugin format

- Source `plugin.json` gains `"skills": ["<folder>", …]`, each a folder
  relative to `plugin.json` holding a `SKILL.md` (as `licenses` lists files).
  First-party plugins keep theirs in `plugins/<id>/skills/<name>/`.
- `scripts/plugins/build.mts` copies each listed folder to
  `<out>/skills/<folder name>/` and writes `"skills": ["skills/<name>", …]`
  into the built `celesta-plugin.json`, replacing `<out>/skills/` on each run
  as it does `licenses/`. It fails the build when a folder has no
  `SKILL.md`, when the `SKILL.md` front matter lacks `name` or
  `description`, when `name` differs from the folder name, when the name is
  not lowercase letters, digits, and hyphens (at most 64 characters, the
  Agent Skills rule), or when two folders share a name. Symbolic links fail
  the build.
- `celesta_plugin_host::Manifest` gains `skills: Vec<String>` (default
  empty). Discovery treats a listed path that is missing or leaves the
  plugin folder as a problem it reports for that skill, not a reason to
  skip the plugin.

### Which plugins a project's skills come from

What the project uses, read from `celesta.lock` alone, plugin by plugin:
registry plugins from the store and local plugins from the project's own
folders. Not through `InstalledPlugins::find_for_project`, which drops
turned-off plugins and stops at the first unsatisfied one (builder check).
The copies are committed, so per-machine state must not decide them:

- A plugin turned off in the app keeps its skills.
- A locked plugin with no copy on this computer keeps whatever skill copies
  the project already has; sync says so.
- A plugin an advisory blocks gets no new or updated copies; its existing
  copies stay and sync warns. Deleting them would flip with each
  machine's advisory cache.

Without a lock there are no plugin skills. (Calls made after the builder
check; the first-pass draft followed `find_for_project`.)

### Where they go

The project root is `celesta_plugin_host::project_root` (the folder holding
`celesta.config.json`). Targets are `<root>/.claude/skills/` and
`<root>/.agents/skills/`.

- Automatic sync writes into a target only when its parent (`.claude/` or
  `.agents/`) already exists.
- `celesta skills sync` writes into the targets whose parents exist, and
  when neither exists creates `.claude/skills/`.
- `celesta.config.json` `"agentSkills": false` turns automatic sync off;
  `celesta skills sync` still runs when asked.

Each copy is `<target>/<skill name>/`, with every file of the skill folder
(symbolic links skipped) plus a marker, `.celesta-skill.json`:

```json
{ "plugin": "voicevox", "version": "0.11.0", "hash": "<hash of the copied files>", "name": "celesta-voicevox" }
```

The marker is what makes a folder Celesta's. It is committed with the skill,
so ownership survives a clone. Agent skill loaders ignore extra files. A
folder is Celesta's only when its marker parses, names a valid plugin id, and
its `name` equals the folder's name exactly; a user's copy of a skill folder
under another name (`cp -r celesta-voicevox my-voice`) keeps the marker but
is not Celesta's, so sync never deletes or replaces it.

### Sync rules

For each target, compare the wanted skills with the folders that carry a
marker:

- **Wanted, absent:** copy. If a folder of that name exists without a
  marker, leave it and warn (`.claude/skills/voicevox exists and was not
  written by Celesta; skipped`). This protects the core `celesta` skill and
  the user's own.
- **Wanted, present, unmodified** (the files' hash equals the marker's):
  replace when the plugin version or content differs; otherwise nothing.
- **Present, modified** (hash differs): leave it and warn; `--force`
  replaces it.
- **Marked but no longer wanted** (plugin removed or blocked): delete when
  unmodified; warn and keep when modified (`--force` deletes).
- Two plugins offering the same skill name: the first wins, registry
  plugins before the project's own plugins and each group by id (the order
  `celesta.lock` lists them in); the other is skipped with a warning.

Writes go through a temporary folder renamed into place. A failed sync never
fails the plugin command that triggered it: that command warns
(`could not sync agent skills: …`) and keeps its exit status.

### Commands

- `celesta skills sync [--project <dir>] [--force] [--dry-run]`: prints one
  line per change (`added voicevox (voicevox 0.11.0) to .claude/skills`).
- `celesta skills list [--project <dir>]`: each skill of each locked plugin
  and its state per target: current, outdated, modified, not synced, skipped
  (name taken). With neither `.claude/` nor `.agents/`, each skill is listed
  as not synced in `.claude/skills`, the target an explicit sync creates.
- `celesta plugin add`, `install` (not `--global`), `update`, and `remove`
  run the automatic sync after they succeed.

### Desktop app

After **Add to this project**, **Download**, **Update to**, **Update
Plugins**, and **Remove from this project** succeed for a trusted project,
the app runs the automatic sync on the registry job's background thread.
Warnings go to the Problems tab. No dialog.

### MCP

`read_docs` (`crates/mcp/src/server.rs`) takes only `topic` today, from a
fixed enum. It gains an optional `project` argument, a project folder or a
file inside it, as the other tools take a source path; without it, the
server's working directory is used when it is inside a project. `topic`
becomes a string whose description lists the core topics and says plugin
topics depend on `project`; an unknown topic's error lists the valid ones
for that project, as it does now. With a project, `docs` lists, after the
core topics, one topic per skill of the project's locked plugins, named `<skill name>`, described by the skill's
`description`, served from the plugin's folder (not the project copy). A
skill's other Markdown files are served as `<skill name>/<path>`. A skill
whose name equals a core topic is listed as `plugin:<skill name>`.

### Phases

The maintainer chose two phases, so no agent goes without a plugin's
documentation between this change landing on `main` (where
`npx skills add mika-f/celesta` installs from) and the release that
publishes first-party plugin versions with skills (registry versions up to
0.11.0 have none).

1. **This change.** The mechanism (format, build, sync, commands, app,
   MCP), and each first-party plugin's skill written from the core skill's
   sections in the table below. The core skill keeps those sections as they
   are, and gains `celesta skills sync` in `setup.md` and how to ship skills
   in `plugins.md`. The MCP `code` and `score` topics stay.
2. **A follow-up PR after that release.** Remove the sections from the core
   skill as "What stays in the core skill" below describes, add "When no
   plugin skill is in the project", and drop the MCP `code` and `score`
   topics.

### First-party content move

| Plugin | Skill | Moves from |
| --- | --- | --- |
| `voicevox` | `celesta-voicevox` | `dialogue.md`: "Synthesizing a script with VOICEVOX", the VOICEVOX lip-sync and mora-timing sections |
| `aivis-speech` | `celesta-aivis-speech` | `dialogue.md`: "Lip sync from AivisSpeech" |
| `sharevox` | `celesta-sharevox` | `dialogue.md`: "SHAREVOX" |
| `coeiroink` | `celesta-coeiroink` | `dialogue.md`: "COEIROINK" |
| `code` | `celesta-code` | `code.md` (whole) |
| `score` | `celesta-score` | `score.md` (whole) |
| `lottie` | `celesta-lottie` | `react-core.md`: "Lottie animations" |
| `vrm` | `celesta-vrm` | `plugins.md`: "The VRM plugin" |

Skill names carry a `celesta-` prefix so they read as Celesta's in an
agent's skill list and do not collide with a user's own `voicevox` skill.

In phase 1 the plugin skills are written from these sections; in phase 2
the sections leave the core skill.

What stays in the core skill after phase 2: `SKILL.md`'s "First-party plugins" table (what
each provides and its `@celesta-plugin/<id>` import), now saying that each
plugin's skill arrives with `celesta plugin add` and `celesta skills sync`;
`dialogue.md`'s engine-neutral parts (characters, timing from voices, voice
folders, ducking, subtitles, PSDs, blinking) with one line per engine
pointing to its plugin's skill; `plugins.md`'s registry and authoring
sections, plus how to ship skills in a plugin. `crates/mcp/src/docs.rs`
drops the `code` and `score` topics (served from the plugins instead) and
its test that every reference is a topic keeps passing.

### When no plugin skill is in the project (phase 2)

The core skill's "First-party plugins" section tells the agent what to do
when a project imports `@celesta-plugin/<id>` and no `celesta-<id>` skill is
present (the core skill installed for the user only, a project without
`.claude/` or `.agents/`): read it with the MCP `docs` tool, passing the
project, or run `celesta skills sync` when the user agrees to add skills to
the project.

### Docs

- User guide, en and ja: `05-(more)/05-plugins.md` gains "Agent skills"
  (what sync does, where files go, the marker, `agentSkills`, the
  commands) and, under writing a plugin, the `skills` field.
- `skills/celesta/references/plugins.md`: the same in brief, and
  `setup.md` mentions `celesta skills sync` next to `npx skills add`.
- `README.md` "Use with AI agents": one sentence on plugin skills.
- Handoff note `docs/handoff/2026-12-06-plugin-agent-skills.md` for the
  implementation; `HANDOFF.md`'s `celesta-cli` and `celesta-plugin-host`
  rows mention skills.

## Constraints

- Rust code tests in Rust; scripts and TypeScript in Vitest.
- Edits to `celesta.config.json` keep every other key's text
  (`ProjectConfig`); sync only reads it.
- The sync logic is shared by `celesta-cli`, `celesta-editor`, and
  `celesta-mcp`, which all depend on `celesta-plugin-host`; it reads the lock
  and manifests that crate already reads.

## Left to the builder

- Module layout (a `skills` module in `celesta-plugin-host` is the
  expected home) and type names.
- The marker's hash function and exact file list order, as long as it is
  stable across platforms (normalize path separators; exclude the marker).
- Exact message wording beyond the examples above, kept in the style of
  `celesta plugin`'s messages.
- How `celesta skills list` lays out its table.
- Where exactly each moved section's cross-references are rewritten.
