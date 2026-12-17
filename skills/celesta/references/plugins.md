# Content and media plugins

Plugins extend Celesta with JS component libraries (`@celesta-plugin/<id>`), out-of-process 2D/3D renderers (`<PluginLayer>`), and media decoders/encoders/muxers. (For `@celesta-plugin/vrm`, see [vrm.md](vrm.md).)

## Contents

- [Using and discovering plugins](#using-and-discovering-plugins)
- [Registry plugins and celesta plugin CLI](#registry-plugins-and-celesta-plugin-cli)
- [Agent skills from plugins](#agent-skills-from-plugins)
- [Media plugins (ffmpeg, ffmpeg-x264, avfoundation, mediafoundation)](#media-plugins-ffmpeg-ffmpeg-x264-avfoundation-mediafoundation)
- [Plugin errors](#plugin-errors)
- [Authoring a content plugin](#authoring-a-content-plugin)

## Using and discovering plugins

- Import content plugins as `@celesta-plugin/<id>`. **Never `npm install` them**—Celesta resolves plugin modules and stages `.celesta/plugins/<id>/index.d.ts` declarations automatically.
- **Discovery precedence** (first match per plugin ID wins, except project plugins can never shadow a bundled media plugin):
  1. `--plugin-dir <dir>` (`Celesta-export` / `celesta export`, repeatable)
  2. `CELESTA_PLUGIN_PATH` (`;` on Windows, `:` elsewhere; **absolute paths only**)
  3. Locked registry/local plugins from `celesta.lock` (`Celesta-export`, MCP, and trusted projects in the desktop app)
  4. User plugin directory (`~/Library/Application Support/Celesta/plugins`, `%APPDATA%\Celesta\plugins`, `$XDG_DATA_HOME/celesta/plugins` or `~/.local/share/celesta/plugins`), app-added folders, and global `registryPlugins`
  5. Bundled plugins shipped with Celesta
- **Approval rules:** Unapproved plugins in user/project folders do not run (`plugin "<id>" waits for your approval in the Celesta app`). Ask the user to approve them in the app's Plugins tab; never bypass approval unless the user explicitly asks you to pass `--allow-plugin <id>` or `--plugin-dir <dir>`.
- Plugins named via `--plugin-dir`, `CELESTA_PLUGIN_PATH`, or bundled with Celesta need no interactive approval. On Unix, plugins outside `--plugin-dir`/`CELESTA_PLUGIN_PATH` writable by other users are skipped.
- **macOS quarantine:** A plugin the user downloaded with a browser carries `com.apple.quarantine`, and Gatekeeper stops its program (unless it is notarized) whatever the user allowed in Celesta; the app's question says "Downloaded from the internet." Registry plugins do not carry the mark. Removing it (`xattr -dr com.apple.quarantine <plugin folder>`) replaces Gatekeeper's check with trust in the plugin's author: that is the user's decision, so tell them what it does and never run it for them.

## Registry plugins and `celesta plugin` CLI

Project dependencies live in `celesta.config.json` (`{ "plugins": { "dependencies": { "code": "0.12" }, "targets"?: ["macos-aarch64", "windows-x86_64", "linux-x86_64"] } }`; without `targets`, those three plus `windows-aarch64` and `linux-aarch64`) and are pinned with cryptographic hashes in `celesta.lock` (commit `celesta.lock`; **never edit or delete `celesta.lock` by hand**).

```sh
celesta plugin search <query>
celesta plugin info <id>
celesta plugin add <id>[@<req>] [--pin]          # writes config + lock + downloads (--pin required for media plugins)
celesta plugin remove <id>
celesta plugin install [--locked] [--offline] [--json]
celesta plugin install --global <id>[@<req>] [--json]
celesta plugin update [<id>]
celesta plugin list [--json]
celesta plugin audit [--json]
celesta plugin gc [--dry-run]
```

- Run `add` / `update` / `remove` only when the user wants those changes. Pre-release versions match only when explicitly requested (`code@0.12.0-alpha.1`).
- **Transitive dependencies:** If plugin A depends on plugin B (e.g. `sharevox` → `voicevox`), `celesta plugin add sharevox` writes only `sharevox` to `celesta.config.json` and locks/downloads `voicevox` automatically. Never add transitive dependencies to `celesta.config.json` manually.
- **Local project plugins:** If `celesta.config.json` lists `"paths": ["./plugins"]` and a plugin there satisfies the version requirement in `dependencies`, `celesta plugin install` locks it under `local` without contacting the registry.
- **Advisories:** Versions flagged in the signed advisory list are blocked everywhere; run `celesta plugin audit [--json]` to inspect status and `celesta plugin update <id>` (with user agreement) to upgrade.

## Agent skills from plugins

A plugin can ship Agent Skills; the first-party plugins ship `celesta-<id>` (`celesta-voicevox`, `celesta-code`, …). When a plugin's skill is in the project, read it for that plugin; the other references of this skill stay for projects that have none.

```sh
celesta skills sync [--dry-run] [--force]    # copy the skills of the plugins in celesta.lock into the project
celesta skills list                          # each skill's state: current, outdated, modified, not synced, skipped
```

- Copies go to `.claude/skills/<name>/` and `.agents/skills/<name>/`, each with a `.celesta-skill.json` marker (plugin, version, hash, skill name). Plugins locked because another plugin needs them bring their skills too.
- `celesta plugin add`, `remove`, `install`, and `update` sync on their own, but only into agent folders the project already has; `"agentSkills": false` in `celesta.config.json` turns that off. `celesta skills sync` creates `.claude/skills/` when neither folder exists.
- **Never touched:** a folder with a skill's name and no marker, and a copy under another name (`my-voice` copied from `celesta-voicevox`, whose marker's `name` does not match). A copy the user edited is skipped with a warning; `--force` replaces or removes it, so run it only when the user agrees.
- An agent folder that is a symbolic link out of the project (`.claude` to `~/.claude`) is skipped with a warning; sync never writes or deletes there.
- The MCP `read_docs` tool takes `project` (a project folder or a file in it) and then also lists a topic per skill of the project's locked plugins: `<name>`, `<name>/<file>.md`, or `plugin:<name>` when the name is also a core topic.

## Media plugins (`ffmpeg`, `ffmpeg-x264`, `avfoundation`, `mediafoundation`)

Celesta links no codecs directly; media I/O runs in protocol-2 media plugin subprocesses (`<plugin>/<component>`):

- **`ffmpeg`** (bundled LGPL): universal decoder (`ffmpeg/ffmpeg`), ProRes (`ffmpeg/prores`), VP9 (`ffmpeg/vp9`), AAC (`ffmpeg/aac`), Opus (`ffmpeg/opus`), PCM (`ffmpeg/pcm`), MP3 (`ffmpeg/libmp3lame`, LAME), and MP4/MOV/WebM/M4A/WAV/MP3 muxers.
- **`avfoundation`** (bundled on macOS): hardware/software `h264`, `hevc`, `prores`, `aac`, `mp4`/`mov` muxers, and fallback decoder. Default MP4 H.264 encoder on macOS.
- **`mediafoundation`** (bundled on Windows): hardware/software `h264`, `hevc`, `aac` (muxed via `ffmpeg/mp4`), and fallback decoder. Default MP4 H.264 encoder on Windows.
- **`ffmpeg-x264`** (optional GPL download): provides `ffmpeg-x264/libx264`, the Linux software encoder preferred over VA-API for automatic MP4 exports. Select it anywhere via `--video-encoder ffmpeg-x264/libx264`. Install from the matching GitHub release ZIP into the user plugin folder and allow it.
- **Source checkouts:** Build plugins before running video/audio workflows:
  ```sh
  node scripts/plugins/build.mts plugins/ffmpeg plugins/ffmpeg-x264 plugins/avfoundation plugins/mediafoundation
  export CELESTA_PLUGIN_PATH="$PWD/plugins/dist"
  ```

## Plugin errors

| Error / Code | Cause & fix |
| --- | --- |
| `plugins_unsatisfied` (`has no celesta.lock`, `does not match celesta.config.json`, `locked plugins are not installed`) | Run `celesta plugin install` (or `celesta plugin update` if the lock came from an older Celesta minor version, with user agreement). Never edit `celesta.lock`. |
| `dependency_conflict` (`no version of <id> meets every requirement`) | Conflicting Cargo version ranges across `celesta.config.json` and plugin dependencies; report the exact clash to the user. |
| `<id> <version> is blocked by advisory <advisory>` | Blocked by security advisory; inform the user and run `celesta plugin update <id>` when approved. |
| `plugin "<id>" waits for your approval in the Celesta app` | Ask the user to approve it in the app's Plugins tab (or pass `--allow-plugin <id>` only if instructed). |
| `… is unavailable: …; macOS may have stopped it because it was downloaded from the internet and is not notarized …`, or `could not start …; macOS may have stopped it …` | The plugin's program carries macOS quarantine and never answered, so Gatekeeper may have stopped it; it is added only then. Read what it last printed first: a crash of its own is not Gatekeeper's. Otherwise tell the user; the plugins guide's "Plugins downloaded on macOS" says how they can remove the mark and what that trusts. Do not remove it yourself. |
| `no_decoder` / `unsupported_output` | No runnable media plugin found; check `celesta export --list-components --check` or set `CELESTA_PLUGIN_PATH` in source builds. |

## Authoring a content plugin

- A plugin folder contains `celesta-plugin.json` (`id`, `version`, `celesta` Cargo version range, `protocol: 1` for content or `2` for media, optional `license`, `dependencies`, `components`, JS module entry, and per-OS executables). A Celesta pre-release is in the `celesta` range by version order, with no need to name it: `>=0.11.0, <1.0` includes `0.12.0-beta.1`, `>=0.12.0, <1.0` does not, and an upper bound such as `<1.0.0` leaves out `1.0.0-alpha.1`.
- JS components emit host layers via `<PluginLayer plugin="<id>" assets={{ model: src }} data={json} />` from `@celesta.studio/react` (never import `@celesta.studio/react/internal`).
- A plugin ships Agent Skills by listing folders in `plugin.json` (`"skills": ["skills/<name>", …]`, relative to `plugin.json`). Each holds a `SKILL.md` whose front matter gives `name` and `description` on single lines (no `>-` or `|` blocks); `name` is lowercase ASCII letters, digits, and `-`, at most 64 characters, equal to the folder's name (first-party plugins use `celesta-<id>`). `build.mts` validates them, rejects symbolic links and paths that leave the plugin, copies them to `<out>/skills/<name>/`, and writes the list into `celesta-plugin.json`.
- A plugin can take part in the entry's esbuild bundle with hooks: `plugin.json`'s `"hooks": "js/hooks.ts"` names a module whose default export is `definePlugin({ bundler(options, context) { return { ...options, … }; } })` from `@celesta.studio/plugin-kit`. `bundler` gets the esbuild `BuildOptions` and returns the ones to use (add `loader`s, `define`s, a `banner`, or esbuild plugins typed as `EsbuildPlugin`). Hooks run only for plugins the entry's project declares (`plugins.dependencies`, or a plugin in a `plugins.paths` folder) and their dependencies, dependencies first, then by id. Changing an option Celesta needs (`format`, `entryPoints`, `sourcemap`, `jsx*`, `tsconfig*`, `packages`, the `import.meta.*` defines, …), `file`/`copy` loaders, or a bare-name `external` fails the bundle naming the plugin. `"ambientTypes": "types/ambient.d.ts"` (a `.d.ts` in a folder of its own) ships `declare module '*.ext'` declarations that every declaring project's `.celesta/` includes. The `examples/plugins/palette` sample imports `.palette` files this way.
- Native Rust content programs depend on `celesta-plugin`, implement `ContentProvider` (returning 2D meshes or 3D scenes with unlit or restricted custom WGSL materials), and build via `node scripts/plugins/build.mts <plugin-folder>` in Celesta's repository.
- A plugin in a repository of its own builds with `pnpm exec celesta-plugin-build` from the `@celesta.studio/plugin-build` dev dependency (installed at the Celesta version it targets), run in the folder holding `plugin.json`. There `plugin.json` (or `--celesta <range>`) gives `celesta` (a Cargo range, such as `>=0.12.0`, that includes the build's version and the `celesta-plugin` version in `Cargo.lock`), and may give `description` and `homepage` (`https://`) for the registry. A module needs `react`, `@types/react`, and the `@celesta.studio/*` packages and `@celesta-plugin/*` modules it imports installed as dev dependencies for type-checking, from npm at the same Celesta version (`pnpm add --save-dev @celesta.studio/react@~0.12.0`); the build bundles none of them. `--targets <os-arch,…> --registry <dir> --download <dir>` writes deterministic release archives (`<dir>/<id>/<target>.zip`, `any.zip` without a program); crate licenses land in `licenses/rust/` and `licenses/rust-packages.json`, and those of the npm packages the module and hooks bundle in `licenses/npm/` and `licenses/npm-packages.json`. `cargoBin` in `plugin.json` names the program's binary when it differs from `cargoPackage` (the download is named after it), and `--features <list>` / `--no-default-features` pass Cargo features; a run drops the other targets' programs an earlier run did not build in that folder with the same features, binary, and range, and refuses two plugins whose downloads would share a name.
- 3D scene layers can share a space: inside `<Scene3D>` a `<PluginLayer>` is a member and takes `position`, `rotation`, `scale`, `visible`, `drawOrder`, and `offers` (`'camera'` / `'lights'`) in place of the layer props; `useScene3D()` tells a component it is inside one. `ContentProvider::frame` then receives `space: Option<&SpaceInputs>` (the space's canvas, and its camera and lights in the member's coordinates); a scene frame's `camera` and `lights` are optional, read only from a member that declared the offer. Declare an offer only when the user asked for that camera or those lights, and tell the program through `data`. Materials read the frame's time as `draw.time`. Materials may set `castShadow` (casters are drawn where skinning and morphs put their vertices, not where `material_vertex` moves them, and cut-outs cast whole triangles) / `receiveShadow` and read the main light's shadow map with `shadow_visibility(position)`, `shadow_depths(position)`, `shadow_exists()` (a material without `receiveShadow` reads no map: `shadow_exists()` is false for it); a space's `shadows` turns it on (projection: the space's, a member's `shadow` offer, or Celesta's fit around what casts, from the frames' `bounds`), and a lone scene has one when its frame gives `shadow`. A model made for gamma-space shading sets `colorOutput: encoded`. A geometry may carry up to 6 `attributes` streams (`vec4` per vertex, no meaning to Celesta); a shader states how many it reads (`attributes`) and reads them as `vertex.attributes[k]` / `fragment.attributes[k]`. A material may define `fn material_varyings(vertex: Vertex) -> array<vec4f, 4>`: four vectors per vertex, interpolated as they are and read in both passes' fragment functions as `fragment.varyings[k]` (zeros without it), for what a format's renderer works out at the vertices. A morph target may carry `uvs` and per-stream `attributes` offsets beside positions and normals (empty for what it leaves alone); the frame's morph weights blend them. A model may bring `deformers` (max 8): WGSL defining `fn deform(vertex: DeformVertex) -> Deformed` that replaces the four-joint linear blend for geometries naming one (`deformer`), with `joint_matrix(joint)`, `linear_blend(vertex)`, and up to 4 `deformerStreams` (`vertex.streams[k]`; the count must equal the deformer's `streams`); a deformer uses none of Celesta's own buffers. A plugin using attributes, these morphs, or deformers states a `celesta` range that has them. See `examples/plugins/turntable`.
- **macOS signing:** A program and its libraries must be signed, at least ad hoc; `cargo build` on a Mac already is. After `install_name_tool`, `dylibbundler`, or `strip`, re-sign the changed files, inner libraries first (`codesign --force --sign - <file>`, then `codesign --verify --strict <program>`), or macOS stops the program at start. A program cross-compiled elsewhere may need `rcodesign`. A plugin meant to run after a browser download needs a Developer ID signature and notarization. On macOS a module cannot use native Node.js addons (`.node`): the bundled Node.js in the macOS release refuses libraries that are unsigned, signed ad hoc, or signed by another developer.
