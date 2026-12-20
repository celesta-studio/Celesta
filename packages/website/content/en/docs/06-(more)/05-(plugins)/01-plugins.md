Content plugins add what Celesta does not ship itself: a kind of layer drawn from code of its own, or a component library such as a speech channel. A plugin is a folder you put on your computer; compositions import its components as `@celesta-plugin/<id>`.

Plugins are new and still change. They work in the desktop app's preview and in `celesta-exporter`, not in `@celesta.studio/web` or the CPU reference renderer.

This chapter covers installing and using plugins. The other chapters in this section cover [registry plugins](/en/docs/plugin-registry/), [plugins that need other plugins](/en/docs/plugin-dependencies/), [media plugins and codecs](/en/docs/media-plugins/), and [writing a plugin](/en/docs/plugin-development/).

## Install a plugin

A plugin is a folder with a `celesta-plugin.json`. The simplest place for one is your user plugin folder:

| OS | User plugin folder |
| --- | --- |
| Windows | `%APPDATA%\Celesta\plugins` |
| macOS | `~/Library/Application Support/Celesta/plugins` |
| Linux and others | `$XDG_DATA_HOME/celesta/plugins` (`~/.local/share/celesta/plugins` when unset) |

Celesta looks for plugins in this order, and of several plugins with the same id uses the first it finds:

1. Each `--plugin-dir` of the exporter.
2. Each folder of the `CELESTA_PLUGIN_PATH` environment variable (separated by `;` on Windows and `:` elsewhere).
3. In the desktop app, the open project's own plugin folders, once you trust it (see [Plugins that come with a project](#plugins-that-come-with-a-project)).
4. Your user plugin folder.
5. Folders you added in the desktop app's [Plugins tab](#the-plugins-tab).
6. The plugin folder that comes with Celesta: `plugins` beside the executable on Windows, `Contents/Resources/PlugIns` in the macOS app, and `../lib/celesta/plugins` from the executable's folder elsewhere.

A plugin says which versions of Celesta it works with. Celesta skips a plugin made for other versions, or one that does not say, and tells you why in the Problems tab, the [Plugins tab](#the-plugins-tab), and the output of `celesta-exporter` and the MCP server; get a release of the plugin made for your Celesta. A skipped plugin does not hide another one with the same id found later in this order, so a media plugin made for your Celesta further down the list is used instead. Neither does a plugin you turned off in the [Plugins tab](#the-plugins-tab).

A folder in 1, 2, 3, or 5 may be a plugin itself or hold several. Give `CELESTA_PLUGIN_PATH` absolute paths: a relative entry is skipped, since the folder it names would depend on where Celesta is started.

On macOS, Linux, and other Unix systems, Celesta does not use a folder in 3 to 6, or anything in a plugin from one, that other users can change (it is group- or other-writable, or belongs to neither root nor you): whoever can change a plugin's files can run code as the person who uses it. Remove the write permission with `chmod -R go-w`.

```sh
celesta-exporter --react film.tsx out.mp4 --plugin-dir ~/celesta-plugins
```

## Trust and approval

Opening a project runs its code on your computer, and a plugin runs its own. The desktop app therefore asks before either runs:

- **Projects.** The first time you open a project, the app asks whether you trust its folder, and evaluates nothing until you do. A project downloaded from the internet is marked as such in the question (Windows and macOS). Projects you create with **File > Create New Project** are trusted already. Trust covers that project's folder, but not a project in a folder below it that has its own `celesta.config.json`. It is remembered when the project root holds `celesta.config.json`; for a folder without one, it lasts until you quit the app, and the app asks again next time. Creating a project writes `celesta.config.json` for you.
- **Plugins.** A plugin in your user plugin folder, in a folder you added, or brought by a project runs only once you allow it. The app asks when it finds one, and asks again when its manifest or a file the manifest names (its program, module, hooks, or declarations) changes, such as after an update; other files in the plugin's folder are not checked. A plugin downloaded from the internet is marked as such in the question (Windows and macOS). A plugin with [hooks](/en/docs/plugin-development/#hooks) also runs code while Celesta bundles an entry, before the entry's own code, in every project that declares it, whether or not the entry imports it; the question says so, and so does the Plugins tab. Until you allow a plugin, none of its code runs, and Problems says the plugin is waiting. A project that imports it still opens: the plugin's components draw nothing, so their layers are missing from the preview. Calling one of its other functions, such as in `prepare`, fails and says the plugin is waiting. Allowing it reloads the project with the plugin. Plugins named with `--plugin-dir` or `CELESTA_PLUGIN_PATH`, and the ones that come with Celesta, are not asked about.

Your choices are kept in `settings.json` in Celesta's settings folder: `%APPDATA%\Celesta` on Windows, `~/Library/Application Support/Celesta` on macOS, and `$XDG_CONFIG_HOME/celesta` (`~/.config/celesta` when unset) elsewhere.

`celesta-exporter` and the MCP server do not ask, but they follow the choices you made in the app. They search the folders above except a project's own, and skip a plugin you turned off. A plugin from your user plugin folder or a folder you added runs only once you allowed it in the app as it is now; otherwise they skip it and say it is waiting. An entry that imports a waiting plugin fails to load, with an error that names the plugin and how to allow it, so a layer is never left out of an export without your knowing. To use such a plugin without the app:

- pass `--allow-plugin <id>` to `celesta-exporter` (repeatable). It runs that plugin as it is now, for that export only, and saves nothing. A plugin you turned off in the app stays off.
- or name its folder with `--plugin-dir` or in `CELESTA_PLUGIN_PATH`, which are never asked about. This is how to give the MCP server a plugin you have not allowed in the app.

```sh
celesta-exporter --react film.tsx out.mp4 --allow-plugin flag
```

### Plugins downloaded on macOS

A browser marks what it downloads with the `com.apple.quarantine` attribute, and Archive Utility passes the mark on to the files it extracts from a zip. On macOS, Gatekeeper stops a marked program that is not notarized when Celesta starts it, and allowing the plugin in Celesta does not change that. The app's question says that a plugin or project was downloaded from the internet when its files carry the mark. When a marked program does not start, or stops before it answers, the error adds that macOS may have stopped it.

Plugins installed from the [registry](/en/docs/plugin-registry/) are downloaded by Celesta itself and do not carry the mark. A plugin you downloaded with a browser and put in your plugin folder, a folder you added, or a project does.

A plugin whose author signed it with a Developer ID and notarized it runs as it is. For another plugin, you can remove the mark from the plugin's own folder:

```sh
xattr -dr com.apple.quarantine ~/Library/Application\ Support/Celesta/plugins/<plugin folder>
```

This removes the mark from every file in that folder, so macOS no longer checks them before they run: you rely on your trust in the plugin's author instead of Gatekeeper. Do it only for a plugin from someone you trust, and only for that plugin's folder.

### Plugins that come with a project

A project can bring plugins in its own folders, listed in `celesta.config.json` at the project's root:

```json
{
  "plugins": {
    "paths": ["./plugins"]
  }
}
```

Each path is relative to the project root and must stay inside it. The desktop app searches these folders after `CELESTA_PLUGIN_PATH` and before your user plugin folder, once you trust the project. The folder holding `celesta.config.json` is also the project root the trust question names; without the file, the root is the entry's own folder. `celesta-exporter` does not search these folders, except for the plugins `celesta.lock` locks from them (see [Dependencies a project brings](/en/docs/plugin-registry/#dependencies-a-project-brings)): pass the others with `--plugin-dir`.

## The Plugins tab

The desktop app looks for plugins each time it opens a project. The **Plugins** tab in the right dock lists every copy of a plugin it found, in sections:

- **This project**: the [registry plugins](/en/docs/plugin-registry/) the open project's `celesta.lock` names, once you trust the project. The heading shows the Celesta version the lock was resolved with.
- **Global**: the plugins installed from the registry for every project, and the ones that come with Celesta, marked **Bundled**. When two copies have the same id, each has a row, and the one that does not run says which one does, such as `Not used: Registry runs`.
- **Installed by hand**: plugins in a project's own folders, your plugin folder, a folder you added, or `CELESTA_PLUGIN_PATH`.
- **Added folders**: the folders you added.

Each row shows the plugin's id and version, then what it brings (Media, Content, or Components) and its state: on, off, waiting for your approval, Blocked by a security advisory, Deprecated, Yanked, Not installed, or No build for this computer. A row's button does what its state calls for: **Allow** a waiting plugin, **Download** a locked version that is not on this computer, or **Update to** the newer version the registry lists (for a locked plugin, only within the project's requirement). The row's **⋯** button holds the rest:

- **Turn Off** and **Turn On**. A plugin that is off does not run, in the app or in `celesta-exporter`, and the next plugin with its id in the search order is used in its place, if there is one: turning off a plugin in your user plugin folder goes back to the one that comes with Celesta, for example. A plugin waiting for approval does not give way like this, so a plugin you have not allowed cannot be replaced by one further down the list without you noticing;
- **Show Folder**;
- **Remove from this project** for a locked plugin, as `celesta plugin remove` does, and **Uninstall** for one installed for every project, whose download stays until `celesta plugin gc`. A plugin locked or installed only because another plugin needs it says so on its row (see [Plugins that need other plugins](/en/docs/plugin-dependencies/)).

The **⋯** button in the tab's toolbar has **Add Folder…**, to add a folder of plugins searched after your plugin folder, and **Open Plugin Folder**, which creates your plugin folder if needed. **Remove** beside an added folder takes it away again. **Reload Plugins**, also in the **File** menu, picks up a plugin installed while the app is open.

What you turn on or off, allow, or add is kept in `settings.json` with your other choices, and the project reopens with the plugins as they now are. Plugins that were skipped, and why, are listed at the bottom of the tab and in the Problems tab.

A plugin that draws layers runs as a program of its own, which Celesta starts when a frame needs it; that program comes with the plugin, one for each platform it supports.

## Use its components

```tsx
import { Composition } from '@celesta.studio/react';
import { Flag } from '@celesta-plugin/flag';

export default function Root() {
  return (
    <Composition width={1280} height={720} fps={30} durationInFrames={150}>
      <Flag src="./portrait.png" x={80} y={160} amplitude={0.1} />
    </Composition>
  );
}
```

An entry that imports a plugin no folder provides fails to load and names the plugin. A frame stays a function of its time: a plugin's layer depends only on its props and the frame, so preview, export, and scrubbing agree.

When a plugin's program does not start, or cannot open a layer's model, the preview shows the error in the Problems tab and does not ask the plugin again for every frame. After you fix the plugin, use **Reload Plugins**; after you fix a file the layer draws from, such as `<Flag>`'s `src`, the next frame tries again with the new file.

A plugin can tell you something about what a layer draws, such as a model's terms of use. The desktop app lists it in the Problems tab while the preview shows that layer, and again in the export's entry there once an export that drew it ends; `celesta-exporter` prints it once, as a `warning:` or, when it is only information, as a `note:`. In the preview, only the warnings appear over the frame; information is listed in Problems alone. See [Preview warnings](/en/docs/preview/#preview-warnings) for putting the warnings away once you have read them.

Project TypeScript support copies each plugin's declarations into `.celesta/plugins/`, so your code editor completes its props. In a project whose TypeScript support is set up (**File → Set Up TypeScript** or `celesta init`), `celesta plugin add`, `remove`, `install` (not `--global`), and `update` refresh them, so a plugin you add is typed right away. They include the plugins `celesta.lock` names, whether or not you have trusted the project, the project's own plugins, and plugins still waiting for your approval or turned off: declarations run nothing.

In the desktop app, a plugin can also offer its components in the **Add** menu, after Celesta's own elements. Choosing one adds it like an Image or a Rect: a component that takes a file asks for it first, and you drag where it goes. A component that takes a model file, such as a VRM avatar, accepts only the file types it lists (`Choose a .vrm file`) and draws its box at its layer's shape. The app writes the element with the plugin's import, such as `import { Flag } from '@celesta-plugin/flag'`.
