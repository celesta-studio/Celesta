A plugin can build on another. A `sharevox` plugin, for example, can import `@celesta-plugin/voicevox` and keep only what differs, and say so in its manifest:

```json
{
  "id": "sharevox",
  "dependencies": {
    "voicevox": "^0.12.0"
  }
}
```

Celesta then locks, installs, and checks `voicevox` wherever `sharevox` goes. `sharevox` is an example name on this page.

## In a project

Add the plugin you want; Celesta brings what it needs. `celesta plugin add sharevox` (or **Add to this project** in the app) writes only `sharevox` into `celesta.config.json`, since the config is what you asked for. It locks `sharevox`, the plugins it needs, and theirs in turn, in `celesta.lock`, and downloads them all:

```text
added sharevox 0.12.0, locked 0.12.0
locked voicevox 0.12.3 (needed by sharevox)
installed sharevox 0.12.0
installed voicevox 0.12.3
```

A project still has one version of each plugin, so that version must meet every requirement on it: the project's, and each locked plugin's. Celesta chooses the newest version that does, by the rules in [Declare a project's plugins](/en/docs/plugin-registry/#declare-a-projects-plugins), and tries older versions of the plugins that need it when none does. When no choice works, the command fails and names every requirement and where it comes from:

```text
celesta: error: no version of voicevox meets every requirement: the project asks for =0.11.0, sharevox 0.12.0 asks for ^0.12.0
```

- `install` locks and prints the plugins a plugin needs in the same way when it locks the project again.
- `update` keeps a plugin another needs at its locked version unless you name it or the new version of a plugin that needs it asks for another: `celesta plugin update sharevox` moves `voicevox` only when the new `sharevox` needs it to. The plugin you name gets the newest version that its requirements allow, including those of the locked plugins that need it, which stay unless the named plugin needs them in turn; the plugins it needs move as far as that version asks, even one the project lists. A change it prints for such a plugin ends with `(needed by sharevox)`.
- `list` marks such a plugin: `voicevox 0.12.3  installed (needed by sharevox)`.
- `info` prints what the highest version needs under `dependencies:`.
- `remove` takes the plugin out of `celesta.config.json` and drops from the lock every plugin the project no longer needs: `celesta plugin remove sharevox` drops `voicevox` too, unless the project or another locked plugin still needs it. Removing a plugin that another locked plugin needs takes it out of the config but keeps it locked, and says so:

  ```text
  removed voicevox
  voicevox stays locked: sharevox needs it
  ```

A lock entry records the requirements of its version under `dependencies`, so Celesta checks the lock without the registry. A lock where any entry has them is written as lock `format` 2; one without them stays `format` 1, byte for byte. A Celesta made before plugins could need other plugins cannot read a `format` 2 lock: it stops with `… was written in lock format 2, which this Celesta … does not read; update Celesta`, rather than take the plugins it does not know for leftovers. Update Celesta on every computer that uses the project.

A plugin in one of the project's [own folders](/en/docs/plugin-registry/#dependencies-a-project-brings) takes an id for every plugin that needs it, not only for the project, whenever its version meets every requirement on that id. Only a folder plugin whose version fails one of them gives way to the registry's version, which is then locked as if the folder did not have it. A folder plugin within every requirement is never replaced by the registry's copy: if the plugins it needs cannot be met, `celesta plugin install` fails and names them, such as `no version of core meets every requirement: voicevox 0.12.5 asks for ^2`. A plugin that sits in `plugins.paths` but that nothing requires is not locked, and the plugins it needs are not either.

## For every project

`celesta plugin install --global sharevox`, and installing a plugin for every project in the app, install the plugins it needs too, each for every project, and record them in `settings.json` with `for`, the plugins they were installed for:

```text
installed voicevox 0.12.3 for sharevox
installed sharevox 0.12.0 for every project
```

- A plugin already installed for every project at a version that meets the requirement is kept, and not printed.
- A plugin you install later by name loses its `for`: it is then one you asked for.
- When the plugin you install needs another version of a plugin that another global plugin needs, the install fails with `no version of voicevox meets every requirement: …`, naming both, rather than break the other plugin.
- Uninstalling a plugin that another global plugin needs is refused: `voicevox is needed by sharevox; uninstall sharevox first`.
- Uninstalling `sharevox` also uninstalls each plugin installed only for it. One that you asked for, or that another global plugin still needs, stays. A plugin that goes with it does not stop the uninstall, even when it needs `sharevox` in turn.

Whether a global plugin needs another is read from its installed manifest. An older Celesta ignores `for` and drops it when it writes the settings; such a plugin then counts as one you asked for.

## In the app

- In the Plugins tab, a plugin locked only because another needs it says `Needed by sharevox` in **This project**. It has no **Remove from this project**, since `celesta.config.json` does not list it: remove the plugin that needs it. A plugin both listed and needed says so and keeps **Remove**, which works as `remove` above.
- A plugin installed for another says `Installed for sharevox` in **Global**. Its **Uninstall** gives the refusal above while that plugin is installed.
- The plugin page lists the plugins the newest version needs under **Dependencies**, each with its requirement. Select one to open its page.

## When a needed plugin cannot run

A plugin runs only when each plugin it needs runs, at a version within its requirement, wherever either was found. Otherwise Celesta skips it before any of its code runs, and says why in the Problems tab, the Plugins tab, and the output of `celesta-exporter` and the MCP server:

```text
plugins/sharevox was skipped: it needs voicevox ^0.12.0, and no plugin voicevox can run
plugins/sharevox was skipped: it needs voicevox ^0.12.0, and voicevox 0.11.0 is the one that runs
plugins/sharevox was skipped: it needs voicevox ^0.12.0, and voicevox waits for your approval; allow it in the app's Plugins tab; celesta-exporter also takes --allow-plugin voicevox
```

The first covers a needed plugin that is missing, turned off, or itself skipped, so a chain of plugins is skipped together. Install a version that fits, turn it on, or allow it; the third says how to allow it. For a plugin the project's lock names whose lock does not pin the needed plugin within the requirement, such as a lock written before the plugin needed it, the message ends with `` ; run `celesta plugin update sharevox` ``. A lock that does pin it names no update: the needed plugin's own message says what to do, such as `celesta plugin install` when it is not installed. Either way, for a plugin the lock names, an export stops before it starts (`the project's locked plugins are not installed: …`, see [When an export cannot use the lock](/en/docs/plugin-registry/#when-an-export-cannot-use-the-lock)).

## Errors from the `celesta` command

| Message | `--json` code | What to do |
| --- | --- | --- |
| `` celesta.lock is out of date: sharevox needs voicevox ^1, which it does not lock; run `celesta plugin update sharevox` `` | `lock_out_of_date` | `install --locked` or `--offline` found that the build of a locked plugin needs a plugin the lock does not pin within the requirement, as a lock written before the plugin needed it may. The lock is left as it is. Run the update it names and commit the lock. `celesta plugin install` without `--locked` locks the project again by itself instead. |
| `no version of voicevox meets every requirement: …` | `dependency_conflict` | No version meets all the requirements listed. Change the project's requirement, or update or remove the plugin whose requirement does not fit. A reason after the last requirement, such as `: yanked`, says why the version that would fit was refused. |
| `sharevox depends on acme.codec, which is a media plugin; a plugin cannot depend on one` | `media_dependency` | The plugin is broken: a media plugin cannot be a dependency. Tell its publisher. |
| `acme.codec is a media plugin; media plugins cannot have dependencies` | `media_dependency` | A media plugin in one of the project's folders declares `dependencies`. Remove them from its manifest and build it again. |
| `the plugins' requirements are too tangled to resolve within 10000 steps` | `resolution_too_complex` | Celesta gave up looking for versions that fit together. Narrow the project's requirements, such as to the versions the lock had, and tell the publishers of the plugins involved. |
| `voicevox is neither in the registry nor in a plugin folder of the project (needed by sharevox 0.12.0)` | `plugin_not_found` | A plugin needs a plugin that cannot be found. Build it into a project folder, or tell the plugin's publisher. |
