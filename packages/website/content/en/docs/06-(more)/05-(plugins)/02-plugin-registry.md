A project can also name plugins from Celesta's plugin registry. The `celesta` command finds them, chooses their versions, records those in the project's `celesta.lock`, and downloads them into a folder Celesta manages, so you do not place their folders by hand, and the project gets the same plugin versions on another computer.

The registry is new. The official registry is `https://registry.celesta.studio`, and Celesta checks the registry's signed files against a key built into Celesta. When the registry cannot be reached, the commands that need it fail with `celesta: error: could not fetch …`; `remove`, `list`, `audit`, `gc`, and `install` of a lock whose plugins are already downloaded still work (`audit` then checks against the advisory list and the plugin listings fetched before). The plugin names on this page, such as `acme.charts`, are examples.

The desktop app does the same from its Plugins tab (see [In the app](#in-the-app)), and its preview and exports run the locked versions of a project you trusted. `celesta-exporter` and the MCP server read the lock too.

## In the app

The desktop app does what `celesta plugin` does, with the same rules, so a project set up in one works in the other.

**Find plugins.** Choose **Find plugins…** in the Plugins tab's toolbar, or **Find Plugins…** in the **File** menu, to open the plugin page in place of Assets. The left side lists the registry's plugins with their newest version; type in the search field to filter by id or description. Select one to see its details on the right: its kind and publisher, the targets it is built for, where it comes from, what this computer already has, any security advisories, and each version with its state (Published, Deprecated, Yanked, Withdrawn, or Blocked) and download size.

**Include pre-releases** beside the search field decides which version the page offers. It is on when the Celesta you run is itself a pre-release, and off otherwise, so someone on a stable Celesta does not get pre-releases by accident. Every first-party plugin is a pre-release today. The choice lasts until you quit the app. It does not change what an already written requirement allows.

**Install, add, or pin.** The buttons under the details depend on the plugin:

- **Install** puts a media plugin (a codec) in place for every project, as `celesta plugin install --global` does. **Pin to this project** locks that plugin's version into the open project as well, as `add --pin` does.
- **Add to this project** adds any other plugin to `plugins.dependencies` and `celesta.lock` and downloads it, as `celesta plugin add` does. It writes the requirement `^<version>` for the version it offers, such as `^0.10.0-alpha.3`.
- A button says **Installed** when you already have the offered version and **Update to** when you have an older one. For a plugin the project locks, **Update to** offers the newest version the project's requirement allows; when only a version outside it is newer, the button is disabled and says so, such as `celesta.config.json asks for ^0.2`. When no version can be offered, it is disabled and says why: no build for this computer, a version that needs another Celesta, or only pre-releases while Include pre-releases is off.
- The project buttons need a project that has `celesta.config.json` and that you trust. Otherwise they are disabled and say `Add plugins to a project with celesta.config.json`: Celesta does not create the file for you, because a plugin added to a folder without one would not run.

While it works, the button reads **Installing…** with the bytes downloaded under it. You can close the page; the row in the Plugins tab keeps showing the progress. When it finishes, Celesta finds its plugins again and reopens the project, with no message: the changed row is the feedback. A failure says what went wrong under the buttons, and the Problems tab has the details.

**Update and remove.** A row in the Plugins tab shows **Update to** when the registry lists a newer version. For a locked plugin it stays within the project's requirement, as `celesta plugin update` does, and the project reloads so the preview shows the new version at once. The row's **⋯** menu has **Remove from this project**, as `celesta plugin remove` does, and **Uninstall** for a plugin installed for every project.

**Opening a project whose plugins are not downloaded.** After you trust a project, Celesta checks its `celesta.lock`. When the locked plugins are not on this computer, it asks `Download 2 plugins for “film”?` and lists each plugin with its version and size. **Download** fetches them and reloads the project; **Not Now** opens the project without them. Celesta asks once per project each time you run the app. After Not Now, Problems lists the missing plugins and the **This project** heading offers **Download**.

**After you upgrade Celesta.** A first-party plugin follows Celesta's minor version, so a lock made with an older Celesta names versions that no longer load. Celesta says `“film” was locked with Celesta 0.9` and offers **Update Plugins**, which resolves again only the plugins that cannot load and rewrites the lock. When a plugin's requirement no longer allows any version that works, such as `^0.10.0-alpha.3` after an upgrade to 0.11, Celesta says so before it does anything, for each plugin: `Changes vrm in celesta.config.json from ^0.10.0-alpha.3 to ^0.11.0`. Choosing **Update Plugins** accepts those changes. If anything fails, `celesta.config.json` and `celesta.lock` are put back as they were. The **This project** heading offers **Update Plugins…** as well, for a project with no lock or an out-of-date one, and after you chose **Not Now**. Whenever an update finds a requirement that no version meets any more, Celesta asks `Update this project’s plugins?` and lists those changes before it makes them; nothing in `celesta.config.json` changes unseen.

**When a composition imports a plugin that is not here.** The preview fails with `no plugin "code" is installed: …`. When the project's `celesta.config.json` declares the plugin, the rest of the message says why it is missing and what installs it: the project has no `celesta.lock` yet, or the lock does not lock it yet (choose **Update Plugins…** in the **This project** heading), or the lock names it but no copy that can run is on this computer (trust the project and choose **Download**; Problems says why when a copy cannot run). Each case also names `celesta plugin install` for the project folder. A plugin the project does not declare says `(looked in CELESTA_PLUGIN_PATH)` instead: add it to the project with **Find plugins…**, or place it in a plugin folder.

**Blocked, Deprecated, and Yanked.** A plugin that a security advisory names does not run. Celesta shows a notification, `acme.charts 1.2.3 was stopped`, with the advisory and a button: **Update to** the fixed version when there is one, otherwise **Show in Problems**. **Update to** reaches a fixed version that is a pre-release even while Include pre-releases is off, and when the fix lies outside the project's requirement, Celesta asks before changing it, as above. A plugin that comes with Celesta says to update Celesta. The row says Blocked until the plugin is updated. A Deprecated plugin, with its replacement when the registry names one, and a Yanked version, which keeps working, are warnings in the Problems tab. So is an advisory list that is more than 7 days old.

Celesta looks for newer versions by reading one list that is the same for everyone, when a project opens and once a day, so the registry does not learn which plugins you use. A plugin's own listing is fetched only when you ask for something that needs it, such as its details, an update, or a download.

## The `celesta` command

The desktop packages put the command beside `Celesta-export` as `Celesta-cli` (`Celesta-cli.exe` on Windows, `Celesta.app/Contents/MacOS/Celesta-cli` on macOS), because `celesta` and `Celesta` would be the same name on a file system that ignores case. A source build and the Linux image name it `celesta`. This page and the command's own messages write it as `celesta`.

```sh
celesta plugin --help
```

Each command works on the project of the current folder: the nearest folder, going up, that holds `celesta.config.json`, or the current folder when none does. `--project <folder>` names another folder. Results go to standard output; warnings and errors go to standard error as `celesta: warning: …` and `celesta: error: …`. The command exits with status 0 when it succeeds, 1 when it fails, and 2 when its arguments are wrong.

## Declare a project's plugins

`plugins.dependencies` in `celesta.config.json` maps each plugin id to a version requirement, with Cargo's meaning: `"1.2"` allows 1.2.0 and any later 1.x (`^1.2`), `"0.2"` allows 0.2.x, and `"=1.2.3"` allows 1.2.3 alone. `plugins.targets` lists the systems the project has to work on, from `macos-aarch64`, `windows-x86_64`, `windows-aarch64`, `linux-x86_64`, `linux-aarch64`, and `any`; without it, the first five.

```json
{
  "plugins": {
    "dependencies": {
      "acme.charts": "1.2"
    },
    "targets": ["macos-aarch64", "windows-x86_64", "linux-x86_64"]
  }
}
```

`celesta plugin add` and `remove` write `plugins.dependencies` for you, and keep every other key of the file, in its order. For each requirement, Celesta chooses the newest version that matches it, works with the running Celesta, is neither yanked nor under a security advisory, and has a build for every target (or one for `any`). When no version has a build for every target, it chooses the newest one with a build for this computer and warns which targets it lacks.

A requirement matches a pre-release, such as `0.10.0-alpha.3`, only when it names a pre-release of the same version, as `@0.10.0-alpha.3` does. So `add` and `install --global` without a requirement skip pre-releases, and when a plugin has only pre-releases that the requirement would otherwise allow, the error names the one to ask for:

```text
celesta: error: no version of acme.codec satisfies *: only pre-releases match; ask for acme.codec@0.10.0-alpha.3
```

An entry without `celesta.config.json` has no registry dependencies: it uses only the plugins installed for every project.

## Dependencies a project brings

A dependency can also be a plugin in one of the project's [own folders](/en/docs/plugins/#plugins-that-come-with-a-project), such as one you build next to the composition:

```json
{
  "plugins": {
    "dependencies": {
      "code": "0.12.0",
      "flag": "0.1.0"
    },
    "paths": ["./plugins"]
  }
}
```

When `celesta plugin install` or `update` (or **Update Plugins…** in the app) locks the project, it first looks in `plugins.paths`, reading only the manifests. A plugin found there whose version meets the requirement is locked from its folder, without the registry: here `flag` from `plugins/flag`, while `code` comes from the registry. A project's own plugin is used even when the registry has a plugin with the same id, as long as its version meets every requirement on that id, including those of [plugins that need it](/en/docs/plugin-dependencies/). A dependency that neither has fails, and says what the folders hold: `flag is not in the registry, and plugins/flag holds version 0.2.0, which ^0.1.0 does not allow`.

Such a plugin has nothing to download, and its folder may be build output that you do not commit: build it on each computer before you open or export the project. It is still a project plugin, so it waits for your approval in the app as any project plugin does; `celesta-exporter` and the MCP server find it in its folder without `--plugin-dir`, and run it once you have approved it in the app or pass `--allow-plugin <id>`. When you change the plugin's version, run `celesta plugin install` again to lock the new one. A folder in `plugins.paths` that does not exist yet, as in a fresh checkout before the build, holds no plugin, so `celesta plugin install` still installs the registry's dependencies, and a plugin the lock already takes from that folder stays locked from it rather than from the registry; build the folder and run it again to lock its plugins.

## `celesta.lock`

The commands write `celesta.lock` beside `celesta.config.json`. It records each plugin's exact version, the registry it came from, the hashes of its build for every target, and the Celesta version it was resolved with. A plugin locked from a project folder is recorded under `local`, with its folder and exact version but no hashes. An entry also records the plugins its version needs, if any (see [Plugins that need other plugins](/en/docs/plugin-dependencies/)). Commit it with the project and do not edit it: the same lock gives the same plugins on every computer that runs the same Celesta minor version (0.9.x, say).

Celesta looks for a locked version in its download folder right after the folders of `--plugin-dir` and `CELESTA_PLUGIN_PATH`, before every other folder in the [search order](/en/docs/plugins/#install-a-plugin), including the one that comes with Celesta. A downloaded plugin runs without the approval question, but only while its files are the ones that were installed. `celesta`, `celesta-exporter`, and the MCP server read a project's lock whether or not you trusted the project in the app.

## Commands

| Command | What it does |
| --- | --- |
| `celesta plugin search <text>` | Lists the registry plugins whose id or description contains the text, each with its newest version and description. |
| `celesta plugin info <id>` | Shows a plugin's publisher and roles, the license of its highest version (`license: not declared` when it declares none) and the plugins that version needs (`dependencies:`, one line each), then each version with the Celesta versions it works with, its targets, and its state (`published`, `deprecated`, `yanked`, `withdrawn`, or `blocked (<advisory>)`), then whether this project locks it and whether it is installed for every project. |
| `celesta plugin add <id>[@<req>]` | Adds the plugin to `plugins.dependencies`, locks it, and downloads it. Without a requirement, it chooses the newest version that works with the project's other requirements, its lock, and the plugins in its own folders, and writes it, such as `"1.2.3"` (1.2.3 or any later 1.x). When something fails, `celesta.config.json` and `celesta.lock` are left as they were. |
| `celesta plugin remove <id>` | Removes the plugin from `plugins.dependencies` and `celesta.lock`, without the network, with the plugins only it needed. A plugin another locked plugin still needs stays locked. Its download stays until `gc`. |
| `celesta plugin install` | Downloads what `celesta.lock` names. When the lock does not match `celesta.config.json` (there is none yet, or a requirement changed), it locks the project again first, keeping each locked version that still fits, and says `wrote celesta.lock`. |
| `celesta plugin install --locked` | Downloads exactly what the lock names, and fails rather than change the lock. |
| `celesta plugin install --offline` | Uses only what is already downloaded, and fails naming the first plugin that is not. |
| `celesta plugin install --global <id>[@<req>]` | Installs a media plugin for every project (see [Media plugins from the registry](#media-plugins-from-the-registry)), with the plugins it needs. |
| `celesta plugin update [<id>]` | Chooses the newest versions the requirements allow, for every plugin or the one named (one the project lists, or one the lock holds because another plugin needs it), rewrites the lock, and prints each change, such as `acme.charts 1.2.3 -> 1.3.0`. |
| `celesta plugin list` | Lists the plugins this project locks and those installed for every project, each `installed`, `not installed`, `no build for <target>`, or `blocked (<advisory>)`, and marked `yanked` or `deprecated` when it is, and `(needed by <ids>)` when it is there for other plugins. |
| `celesta plugin audit` | Checks the locked and globally installed plugins against security advisories and the registry. It also starts verified, enabled plugin executables in the registry store to check whether they can answer the startup handshake. It prints its findings or `no problems found` (`no problems found in what could be checked` when it could not check a listing). It fails when a plugin is blocked, no longer distributed, or cannot launch. |
| `celesta plugin gc` | Removes the downloaded versions no project uses (see [Clean up downloads](#clean-up-downloads)). `--dry-run` says what it would remove. |

```sh
celesta plugin search chart
celesta plugin info acme.charts
celesta plugin add acme.charts@1.2
celesta plugin remove acme.charts
celesta plugin install
celesta plugin install --locked
celesta plugin install --offline
celesta plugin install --global acme.codec
celesta plugin update acme.charts
celesta plugin list
celesta plugin audit
celesta plugin gc --dry-run
```

`add` prints what it wrote and downloaded:

```text
added acme.charts 1.2, locked 1.2.3
installed acme.charts 1.2.3
```

In continuous integration, run `celesta plugin install --locked`. It installs the lock you committed and fails when the lock does not match `celesta.config.json`, names versions the running Celesta cannot load, or misses a plugin that a locked plugin's build needs, so a build never runs other versions than yours.

### JSON output for scripts

Add `--json` to `plugin list`, `plugin install` (including `--locked`, `--offline`, or `--global`), or `plugin audit`. Stdout contains one JSON object with `schemaVersion: 1`, `command`, `status` (`ok` or `error`), and a `plugins` array. Each plugin has a `scope` (`project` or `global`), `id`, `version`, and `status`. Warnings still go to stderr.

- **List:** `installed`, `missing`, `no_build`, or `blocked`, with `yanked` and `deprecated` flags and an `advisory` for a blocked version. A plugin there for other plugins has `neededBy`, an array of their ids.
- **Install:** `installed`, `already_installed`, or `skipped` (`reason: "no_build"`) on success. A project install also reports `lockfile` (`written`, `satisfied`, or `unchanged`). On a failed install (exit 1), `lockfile: "written"` means `celesta.lock` was already saved. A failure identifies the affected plugin when its version is known. `--global` lists the plugins the one you named needs before it, each `installed` or `kept` (an installed version that already fits), with `neededBy` when it was installed for other plugins.
- **Audit:** `ok`, `warning`, `skipped`, `blocked`, `withdrawn`, or `launch_failed`. Each entry has `listingChecked`, `launchChecked`, and `findings`, with a stable `code` and an `advisory` for a block. `launchChecked: false` means startup was not checked, for example because the plugin was disabled. The `plugin_launch_failed` finding includes the startup error (with plugin stderr when available) and a `hint` about how to fix it. For list and audit, `advisoriesAvailable` indicates whether a verified advisory list was available, including from cache.

Exit codes are unchanged: **0** for success (including non-blocking findings or skipped checks), **1** for failure, **2** for incorrect usage. On failure, branch on `error.code` rather than parsing `error.message`: for example, `plugin_missing` means an offline install needs a download, `plugin_blocked` means an install was blocked by an advisory, and `audit_failed` means at least one audit finding is blocking. The codes for [plugins that need other plugins](/en/docs/plugin-dependencies/) are listed there. Argument parsing failures return `invalid_arguments` without a `command` field.

## Media plugins from the registry

A media plugin (decoders, encoders, and muxers) serves every project, so you install it once with `--global`. Celesta records it in your `settings.json` and looks for it right after your user plugin folder:

```sh
celesta plugin install --global acme.codec
```

`add` refuses a media plugin and says to use `--global`. To lock a media plugin's version into one project instead, add it with `--pin`:

```sh
celesta plugin add acme.codec --pin
```

A pinned plugin chooses only which version of that id the project runs; which encoder or muxer is the default still follows [Which components write a video](/en/docs/media-plugins/#which-components-write-a-video). A locked version without a build for this computer, such as a pinned plugin made for one system, is not a lock problem: `install` skips it (`skipped acme.codec 1.0.0: no build for linux-x86_64`), `celesta-exporter` and the MCP server warn `celesta: skipped a plugin: the project locks acme.codec 1.0.0, which has no build for linux-x86_64; another copy of acme.codec is used if one is installed`, and the copy installed for every project, or another copy of that id, is used.

## Security advisories, deprecations, and yanked versions

The registry publishes a signed list of security advisories. A plugin version the list names does not run, wherever it was found: not in the desktop app, `celesta-exporter`, or the MCP server. `search`, `info`, `add`, `install` (except with `--offline`), `update`, `list`, and `audit` fetch the list once per run, wait for it at most 3 seconds, and otherwise use the list fetched before, which stays in force offline. They warn when no list has been fetched yet, and when the newest one is more than 7 days old:

```text
celesta: warning: the security advisory list is 9 days old; plugins under newer advisories may run
```

Run one of these commands while online to fetch a newer list.

A publisher can deprecate a version, which still installs with a warning that names the replacement when there is one (`acme.charts 1.2.3 is deprecated: … (use acme.graphs instead)`), or yank it: a yanked version is never chosen again, but a lock that names it keeps it and still downloads it, with the warning `acme.charts 1.2.3 is locked and has been yanked`. A version withdrawn from the registry cannot be installed, and one blocked by an advisory can be neither installed nor used, even when it is already downloaded: `install` fails with the reason (`` acme.charts 1.2.3 is blocked by advisory CELESTA-2026-0009; run `celesta plugin update acme.charts` ``), and `celesta plugin update <id>` chooses another version.

## When an export cannot use the lock

`celesta-exporter` and the MCP server read the `celesta.lock` of the entry's project, but never change it and never download anything. When the lock does not give the plugins the project declares, the export fails before it starts, with the error code `plugins_unsatisfied` under `--json`, and the message says what to run:

| Message | Fix |
| --- | --- |
| `` the project declares registry plugins but has no celesta.lock; run `celesta plugin install` `` | Run `celesta plugin install`, and commit the lock it writes. |
| `` celesta.lock does not match celesta.config.json for acme.charts; run `celesta plugin install` `` | A requirement changed, a plugin a locked plugin needs is not locked within its requirement, or the lock names a plugin nothing in the project needs any more. Run `celesta plugin install`. |
| `` the project's locked plugins are not installed: acme.charts 1.2.3 (it is not installed); run `celesta plugin install` `` | The locked version is not downloaded on this computer, or its files changed (`its installed files differ from the lock`). Run `celesta plugin install`. When the reason is `it is blocked by advisory …`, run `celesta plugin update <id>` instead; when it is `it does not load with Celesta …`, run `celesta plugin update`. |
| `` the project's locked plugins are not installed: flag 0.1.0 (there is no plugin in plugins/flag); run `celesta plugin install` `` | A plugin the lock takes from a project folder is not in that folder. Build it there. When the reason is `plugins/flag holds version 0.2.0; …`, the folder holds another version than the lock: run `celesta plugin install` to lock it. |
| `` the project's locked plugins are not installed: sharevox 0.12.0 (… was skipped: it needs voicevox ^0.12.0, and no plugin voicevox can run; run `celesta plugin update sharevox`); run `celesta plugin install` `` | A locked plugin cannot run because a plugin it needs cannot (see [When a needed plugin cannot run](/en/docs/plugin-dependencies/#when-a-needed-plugin-cannot-run)). Run `celesta plugin install`; when the message names a `celesta plugin update` (the lock does not pin the needed plugin within the requirement), run it; when the needed plugin waits for your approval, allow it. |
| `` <project>/celesta.config.json: plugins.dependencies entry "acme.charts": … `` (or another message naming `celesta.config.json`) | The file is not valid JSON, or a requirement or target in `plugins` is not valid. Fix what the message names. |
| `` the project's celesta.lock could not be read: … `` | The lock is not valid JSON, or a newer Celesta wrote it in a lock format this one does not read (`… does not read; update Celesta`), such as a lock with plugins that need other plugins read by a Celesta made before them. Do not edit it: restore it from your version control, or update Celesta when the message says so. |
| `` celesta.lock was resolved with Celesta 0.9.0, and this is Celesta 0.10.0; acme.charts cannot load with it. Run `celesta plugin update` to resolve them again `` | The lock was made with another Celesta minor version. `celesta plugin update` chooses versions for this Celesta and rewrites the lock; commit it. |

A plugin with a locked id in a folder of `--plugin-dir` or `CELESTA_PLUGIN_PATH` is used instead of the locked version. When the locked version could not have run (it is not downloaded, say), the export does not fail: it goes on with the explicit copy and warns why the locked version was not used. This is how to try a build of a plugin you are making in a project that locks it.

A locked version you turned off in the [Plugins tab](/en/docs/plugins/#the-plugins-tab) gives way like any plugin you turned off: the export does not fail, it warns `celesta: skipped a plugin: the project locks acme.charts 1.2.3, which is turned off in your settings; another copy of acme.charts is used if one is installed`, and the next copy of that id in the search order is used. Turn it back on to use the locked version again.

## Clean up downloads

Downloaded versions stay in Celesta's download folder, `registry` beside your user plugin folder (`%APPDATA%\Celesta\registry`, `~/Library/Application Support/Celesta/registry`, or `$XDG_DATA_HOME/celesta/registry`), until `celesta plugin gc` removes them. Celesta remembers each project it locked or installed plugins for. `gc` keeps every version that a remembered project's lock names, that the current project's lock names, or that is installed for every project; it forgets a remembered project whose `celesta.lock` is gone, and removes downloads left unfinished more than an hour ago.

```text
removed acme.charts 1.0.0
removed 2 unfinished downloads
```

When a remembered project's lock cannot be read, `gc` removes nothing and names it. Fix or delete that lock, or remove the project from the list the error names (`.projects.json` in the download folder).

# Agent skills

A plugin can ship [Agent Skills](https://agentskills.io): folders with a `SKILL.md` that teach a coding agent such as Claude Code or Codex how to use the plugin. Celesta copies the skills of the plugins in a project's `celesta.lock` into the project's agent folders, so the agent finds them next to the project. `@celesta-plugin/voicevox`, for example, comes with the `celesta-voicevox` skill. A plugin the lock holds because another plugin needs it (see [Plugins that need other plugins](/en/docs/plugin-dependencies/)) brings its skills too.

```sh
celesta skills sync          # copy the skills of the locked plugins into the project
celesta skills sync --dry-run
celesta skills list
```

The copies go to `.claude/skills/<name>/` and `.agents/skills/<name>/`, under the folder that holds `celesta.config.json`. `celesta plugin add`, `remove`, `install` (not `--global`), and `update` sync on their own after they succeed, and so do **Add to this project**, **Download**, **Update to**, **Update Plugins**, and **Remove from this project** in the Plugins tab, but only into a folder the project already has: a project with neither `.claude/` nor `.agents/` is left alone. `celesta skills sync` creates `.claude/skills/` when neither exists. To turn the automatic sync off for a project, set `"agentSkills": false` in `celesta.config.json`; `celesta skills sync` still runs when you ask for it.

```text
added celesta-voicevox (voicevox 0.11.0) to .claude/skills
updated celesta-voicevox (voicevox 0.12.0) in .claude/skills
removed celesta-voicevox from .claude/skills
```

Each copy holds a `.celesta-skill.json` that records the plugin, its version, a hash of the copied files, and the skill's name. That file is what marks a folder as Celesta's, so commit it with the skill. Sync follows these rules:

- A folder with the skill's name and no marker is not Celesta's. It is skipped with a warning, so your own skills, and the `celesta` skill from `npx skills add`, stay as they are.
- A folder whose marker names another skill is not Celesta's either. If you copy `.claude/skills/celesta-voicevox` to `.claude/skills/my-voice` to make your own version, sync leaves `my-voice` alone, even with `--force`.
- A copy you edited, which no longer matches its hash, is skipped with a warning, whether the plugin has a newer version or was removed. `celesta skills sync --force` replaces or removes it.
- A copy of an unmodified skill is replaced when the plugin's version or files change, and deleted when the plugin leaves the lock.
- An agent folder that leads outside the project, such as a `.claude` that is a symbolic link to your own `~/.claude`, is skipped with a warning (`.claude/skills leads outside the project; skipped`). Sync never writes into it or deletes from it, and `celesta skills list` leaves it out.
- Two plugins that bring a skill of the same name: plugins from the registry come before the project's own plugins (those in `plugins.paths`), and within each group the plugin whose id sorts first wins. The other is skipped with a warning.
- A plugin that is not downloaded on this computer, one a security advisory stops, one in a folder that is missing, or one whose folder now holds a plugin with another id keeps the copies the project has, and sync says so. Turning a plugin off in the Plugins tab does not remove its skills.
- A lock that cannot be read fails `celesta skills sync`. After a plugin command, any failure is a warning, `could not sync agent skills: …`, and the command keeps its exit status. The app lists the warnings in the Problems tab under "Agent skills".

`celesta skills list` shows each skill of each locked plugin and its state in each folder: `current`, `outdated`, `modified`, `not synced`, or `skipped`. In a project with neither `.claude/` nor `.agents/`, it lists each skill as `not synced` in `.claude/skills`, where `celesta skills sync` would copy it. Plugins you installed for every project, such as the media plugins, have no project and bring no skills.

The MCP server's `read_docs` tool also serves these skills. Give it `project`, a project folder or a file in it (the server's working directory when left out), and it lists a topic for each skill of the project's locked plugins after the topics that come with Celesta. A topic is the skill's name, `celesta-voicevox`; the other Markdown files of the skill are `celesta-voicevox/references/lip-sync.md` and so on. A skill whose name is also a topic that comes with Celesta is listed as `plugin:<name>`. The text comes from the plugin's own folder, not from the copy in the project, so an agent that has no `.claude/` or `.agents/` folder can still read it.
