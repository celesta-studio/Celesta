This chapter covers writing a plugin of your own: the samples to start from, the manifest, and the dependencies a plugin declares. To install and use plugins, see [Content plugins](/en/docs/plugins/).

## Samples

The repository's `examples/plugins` has three plugins to start from:

| Plugin | What it shows |
| --- | --- |
| `flag` | A layer drawn by a plugin program: an image waving like a flag, as textured meshes Celesta draws. |
| `turntable` | A layer drawn in 3D by a plugin program: a checkered cube turning on a turntable, toon-shaded by the plugin's own WGSL material under a light and outlined, with a see-through pane and a cut-out leaf, as a scene Celesta draws with depth. |
| `beep-voice` | A plugin with only components: a speech channel that voices `planDialogue()` lines in game-style beeps instead of a speech engine, with lip sync. |

```sh
pnpm install && pnpm run build:runtime       # once, at the repository root
node scripts/plugins/build.mts examples/plugins/flag examples/plugins/turntable examples/plugins/beep-voice
node scripts/plugins/build.mts plugins/ffmpeg plugins/ffmpeg-x264   # the media plugin, which writes the MP4
cargo run -p celesta-exporter -- --react examples/plugins/flag/demo.tsx flag.mp4 --plugin-dir examples/plugins/dist --plugin-dir plugins/dist
cargo run -p celesta-exporter -- --react examples/plugins/turntable/demo.tsx turntable.mp4 --plugin-dir examples/plugins/dist --plugin-dir plugins/dist
```

The second `--plugin-dir` gives the exporter the media plugin, whose build needs the FFmpeg development libraries (see [Build from source](/en/docs/build-from-source/)).

A plugin can live in a repository of its own. Its program depends on the `celesta-plugin` crate from crates.io of the Celesta it builds for (`celesta-plugin = "0.12"` for Celesta 0.12), which links nothing of Celesta, and the npm package `@celesta.studio/plugin-build` builds it without a checkout of Celesta. The `@celesta.studio/*` packages a module imports are on npm too. See [Build a plugin outside Celesta's repository](#build-a-plugin-outside-celestas-repository).

## Plugin parts and the manifest

A plugin has up to two parts, in any language, and may add hooks (see [Hooks](#hooks)):

- **Components** (`module` and `types` in the manifest): an ES module and its declarations. Celesta bundles the module into the entry, and its `react` and `@celesta.studio/*` imports use the app's own. A component draws a layer the program fills with `<PluginLayer>` from `@celesta.studio/react`: `plugin` is the plugin's id, `assets` the files the program reads by name, `data` the JSON it gets with the frame, and `time` the time it draws (the enclosing sequence's by default); the other props place the layer, as any layer's do. A speech channel needs nothing else: it runs in `prepare()` like `@celesta-plugin/voicevox` and returns lines with `audio` and `lipSync`.
- **A program** (`executable`, one per platform): it reads requests on standard input and answers on standard output. For a layer it returns, for a given time, either 2D textured triangle meshes with their colors, masks, and blending, or a 3D scene. Meshes can blend with the canvas below in any of twenty color blends (the layer blend modes, plus add glow, linear burn, and linear light), each drawn over, atop, or out of what is below, or conjoint or disjoint with it; they can be gathered into groups (up to 8 deep) that are drawn on a canvas of their own and composited as one, with their own opacity, colors, mask, and blending; a texture can read as transparent past its edges instead of repeating its edge texels; and a mask is a list of meshes applied in order, each adding to the mask or cutting out of it, optionally only where its alpha is above a threshold. A plugin that uses these must declare a `celesta` range that starts at the Celesta release that brought them (the build script writes it from the Celesta it builds against): an older Celesta would draw its meshes wrong without an error. A scene is skinned, morphing triangle geometry with materials, seen through a camera it places. Celesta draws them; scenes get depth, anti-aliasing, and opaque, cut-out, and see-through materials. A material is either Celesta's unlit material or one the program brings, written in WGSL against Celesta's material interface, which can shade with the directional lights and ambient light the program sends and add an outline. Celesta checks that WGSL before compiling it: it may not bind resources of its own or declare entry points, workgroup variables (`var<workgroup>`, which are for compute shaders), pipeline-overridable constants (`override`), names WGSL already predeclares (such as `clamp` or `vec4f`), or names starting with `celesta` in any letter case. Each frame can also change a material's parameters, as a model's material animation does, and can set the layer's canvas size for that frame in place of the model's (each side from 1 to 16384 pixels), so a component can pass the resolution it wants in the layer's data. Each texture, for meshes or a scene, is 1 to 8192 pixels a side (the GPU's limit): Celesta reads an image file's size before decoding it and refuses a larger or empty texture as the layer's error. An image file is given by its absolute path: the program runs in its own folder, but Celesta opens the file from its own, so it refuses a relative path, naming the texture. Every number in a model's vertex data must be finite: positions, normals, texture coordinates, tangents, and joint weights, and the offsets of morph targets. Celesta refuses a model with a NaN or an infinity there when it opens it, and the message names the geometry (or mesh), the stream, and the vertex, such as `geometry 0's normals are not finite at vertex 12`. A frame must depend only on the model, the time, and the layer's data: Celesta may ask for the same frame again, such as when it renders it again or exports it. Celesta waits a limited time for each answer: 30 seconds for the program to start and for a frame, 2 minutes to open a model, and 5 seconds to close one. Celesta closes a model that no layer has drawn in 300 renders in a row (about five seconds of playback or export at 60 fps), and opens it again if a layer draws it later. A program that does not answer in time is stopped and reported, with the last lines it wrote to standard error, and is started again when it is next needed. Cancelling an export stops the programs it runs at once, even in the middle of a frame, and **File > Reload Plugins** (or opening another file) stops the ones the preview was running. When it opens a model, the program can also return notices, such as the model's terms of use, which Celesta shows as described under [Use its components](/en/docs/plugins/#use-its-components). Rust programs can use the `celesta-plugin` crate, whose `serve` keeps standard output for the answers on Windows, macOS, and Linux: whatever else the program, or a library it loads, prints there goes to standard error. The protocol itself is plain length-prefixed JSON.

- **Scenes in a shared 3D space:** a composition can put several plugins' scenes inside one `<Scene3D>`, where Celesta draws them together through the space's camera under the space's lights. A scene's layer is then a *member* of the space, and its frame request carries `space`: the space's canvas, and the camera and lights settled so far, in the member's own coordinates (Rust's `ContentProvider::frame` receives it as `Option<&SpaceInputs>`; a layer drawn alone gets none). A scene frame's `camera` and `lights` are optional. Alone, a scene needs a camera, and is lit by nothing without lights. In a space they are *offers*: the space takes a member's camera or lights only when the space names none of its own and the member's component declared the offer (`offers={['camera']}` on `<PluginLayer>`), so a component should declare an offer only when its user asked for that camera or those lights, and tell its program through `data` to answer with it; a declared offer that is taken and missing from the frame is an error. A program that ignores `space` still works as a member: Celesta draws with the space's camera whatever the frame says. A member is placed by its component's `position`, `rotation`, and `scale` props, which the component passes to `<PluginLayer>`; Celesta applies the placement, and the program is not told it. In a material, the time of the frame is `draw.time` (members run on their own clocks), not `frame.time`. The `turntable` sample shows all of it.

- **Shadows and the blend space:** a scene material states `castShadow` and `receiveShadow` (both off by default). When a frame has a shadow map of the main light, Celesta draws the draws of materials that cast into it, from the light (where skinning and morphs put the vertices: a `material_vertex` that moves them is not run for the map, and a cut-out material casts its whole triangles), and a material's WGSL can read it: `shadow_visibility(position)` is 1 where the main light reaches a world-space point and 0 where a caster is nearer the light, `shadow_depths(position)` gives the point's depth from the light and the depth the map holds there (for a shadow formula of your own), and `shadow_exists()` says whether there is a map for the draw to read; without one everything is lit. A material without `receiveShadow` has none, whatever its shader calls. A point to the side of the map, or nearer the light than the map starts, is lit; a point past the map's far side is shadowed by what the map holds. In a `<Scene3D>` the space's `shadows` turns the map on, and its projection is the space's own, else a member's offer (`offers={['shadow']}`, answered as the frame's `shadow`: a matrix to the light's clip space and a size), else a box Celesta fits around the members that have a visible draw whose material casts, for which a frame may give its `bounds` (finite, each least corner no more than the greatest). What only receives does not widen the map. A scene on its own has a map exactly when its frame gives `shadow`. A scene model also states its `colorOutput`: `linear` (the default), or `encoded` when its materials shade and return sRGB-encoded values, as a renderer that never leaves gamma space does; an encoded model's `srgb` textures are sampled undecoded. A scene on its own is blended in its model's values, and a space in its `blendSpace` or what its members agree on; Celesta converts a material's result when the two differ, so a plugin writes one shader.

- **Custom vertex attributes:** a scene geometry may carry up to six `attributes` streams, four numbers per vertex each, which mean nothing to Celesta: a second set of texture coordinates, a vertex color, a per-vertex outline width. A shader states how many it reads (`attributes` on the shader), and its WGSL reads stream `k` as `vertex.attributes[k]` in the vertex hooks (the outline's too) and, interpolated, as `fragment.attributes[k]`. Entries past the number it states are zero. A geometry drawn with the shader must have at least that many streams; one geometry can be drawn by shaders that read fewer, or none.

- **Morph targets for UVs and attributes:** a morph target may also carry offsets for the texture coordinates (`uvs`) and for the geometry's attribute streams (`attributes`, entry `k` for stream `k`), one per vertex, beside its position and normal offsets. Leave empty what a target does not move: only what it moves is sent and stored. The frame's morph weights blend them as they blend positions, so a material reads the moved `uv` and `attributes` with no change to its WGSL.

- **Values worked out at the vertices:** a scene material may define `fn material_varyings(vertex: Vertex) -> array<vec4f, 4>`. Celesta calls it for each vertex (as `material_vertex` sees it, before any offset) and interpolates the four vectors it returns across the triangle; the material's fragment functions, of the surface and of the outline, read them as `fragment.varyings[k]`. They are interpolated as they are, so a direction arrives shorter than it left and is not renormalized. This is for a format whose renderer shades at the vertices: a texture coordinate made from the normal, or a highlight, interpolated from the vertices is not the one worked out at each pixel. A material that does not define the function reads zeros and pays for nothing. Like the other vertex functions it samples textures with `textureSampleLevel` only.

- **Deformers:** Celesta skins a vertex by blending the matrices of four joints. A model whose format skins differently (spherical or dual-quaternion blending, say) brings `deformers`: WGSL that takes each morphed vertex of the geometries that name one (`deformer` on the geometry) to its skinned place. A deformer defines `fn deform(vertex: DeformVertex) -> Deformed`. `DeformVertex` has the morphed `position`, `normal`, and `tangent` in the geometry's own space, the vertex's `joints` and `weights`, and `streams`: up to four more streams of four numbers per vertex that the geometry carries for its deformer (`deformerStreams`; the deformer states how many it reads, and the geometry has exactly that many). `joint_matrix(joint)` gives a joint's matrix this frame (the identity for a draw without a skin; a joint past the skin's last reads the last), and `linear_blend(vertex)` is Celesta's own blend, to fall back on (weights that do not sum to 1 are divided out, as the built-in blend's are by the projection; a vertex whose weights are all 0, which the built-in blend does not draw, is placed at the origin of the geometry's space). It returns the skinned `position`, `normal`, and `tangent`; Celesta renormalizes the last two. A deformer binds nothing, declares no entry point, reads only its vertex and these two functions (none of Celesta's own buffers), and is checked before it runs, as a material is; an error names the deformer and the line. At most 8 deformers per model. The shadow map and outlines follow the deformed vertices. A plugin that uses custom vertex attributes, these morph targets, or deformers states a `celesta` range in its manifest that has them: an older Celesta ignores the fields it does not know and would draw the model wrong without saying so.
  ```wgsl
  // Blends the joints' rotations as dual quaternions would need more code;
  // this one only shows the shape: the built-in blend, moved by stream 0.
  fn deform(vertex: DeformVertex) -> Deformed {
      var deformed = linear_blend(vertex);
      deformed.position += vertex.streams[0].xyz * vertex.weights.x;
      return deformed;
  }
  ```

The paths in the manifest (`module`, `types`, `hooks`, `ambientTypes`, and each `executable`) are relative to the plugin's folder and may not leave it. Write them with `/`; a `\` is read as a separator too, on every platform, so `js\index.js` names the same file on Windows, macOS, and Linux.

On macOS, every program and library must be signed, at least ad hoc. A program linked on a Mac, such as one from `cargo build`, is signed ad hoc already, and runs from a folder you built it into. Rewriting a binary after linking, as `install_name_tool`, `dylibbundler`, and `strip` do, breaks its signature, and macOS then stops the program when it starts. Sign the changed files again, inner libraries first, and check the program:

```sh
codesign --force --sign - path/to/Frameworks/libfoo.dylib
codesign --force --sign - path/to/program
codesign --verify --strict path/to/program
```

`codesign` comes with macOS. A program cross-compiled on another OS may not be signed at all; `rcodesign` can sign it ad hoc there. An ad-hoc signature is not enough for a plugin that users download with a browser (see [Plugins downloaded on macOS](/en/docs/plugins/#plugins-downloaded-on-macos)): to share a plugin that runs after such a download without extra steps, sign it with a Developer ID and notarize it. On macOS, a module cannot use native Node.js addons (`.node` files): the Node.js in Celesta's macOS release refuses libraries that are unsigned, signed ad hoc, or signed by another developer. Modules in plain JavaScript work on every platform.

To offer components in the desktop app's Add menu, list them in the manifest's `components`:

```json
"components": [
  { "name": "Flag", "label": "Flag", "src": "image", "props": { "amplitude": 0.06 } }
]
```

`name` is the component the module exports: a capital letter, then letters, digits, or `_`. `label` is what the menu says (the name when absent). With `src` (`"image"` or `"video"`), the component is added like an Image: the app asks for a file and writes `src`, `x`, `y`, and `width`. `"src": "model"` is for a file the plugin reads itself, such as a 3D model: list the file types it takes in `extensions` (lowercase letters and digits without the dot, each once, such as `["glb"]`), and give its layer's width over its height in `aspect` (from 1/16384 to 16384; required) so the app draws the box at that shape. The app then accepts only a file of those types and writes `src`, `x`, `y`, and `width` as for an Image. Since it writes no `height`, the component's own default aspect must equal `aspect`, or the layer will not match the box that was drawn. Without `src`, the component is drawn as a box and gets `x`, `y`, `width`, and `height`. `props` are written after those: names made of letters, digits, and `_`, with strings, numbers, and booleans as values, and none of the props the drawing writes. A manifest with `components` needs a `module`.

Every manifest gives `celesta`, the Celesta versions the plugin works with, as a Cargo version range such as `">=0.10.0, <0.11.0"`. It covers what the program relies on beyond the protocol (`protocol` is the format of its messages alone: `1` for a content plugin, which stays `1` while features such as 3D scenes are added on top of it, and `2` for a [media plugin](/en/docs/media-plugins/)) and the `react` and `@celesta.studio/*` APIs the module uses, which come with Celesta at its version. A pre-release of Celesta is in a range by version order, as a release is: `">=0.11.0, <1.0"` includes `0.12.0-beta.1`, while `">=0.12.0, <1.0"` does not, since `0.12.0-beta.1` comes before `0.12.0`; a plugin that already works with that beta says so with `">=0.12.0-beta.1, <1.0"`. An upper bound leaves out the pre-releases of the version it names, so `<1.0` and `<1.0.0` both leave out `1.0.0-alpha.1`. (This differs from the version requirements a project gives for plugins, where a pre-release matches only when it is named.) The repository's `scripts/plugins/build.mts` writes the range for you, from the Celesta it builds against up to that Celesta's next minor release (before 1.0) or next major release. A plugin built with `celesta-plugin-build` writes the range in its `plugin.json`, and the build checks it (see [Build a plugin outside Celesta's repository](#build-a-plugin-outside-celestas-repository)).

A manifest may give `license`, the license the plugin is distributed under, as an [SPDX license expression](https://spdx.github.io/spdx-spec/v3.0.1/annexes/spdx-license-expressions/): `"MIT"`, `"MIT OR Apache-2.0"` when the user may choose, `"(MIT OR Apache-2.0) AND LGPL-2.1-or-later"` when several apply together. It describes the plugin as you distribute it, with what it bundles, not its source alone. For a license outside the [SPDX license list](https://spdx.org/licenses/), such as a proprietary one, write an identifier of your own that starts with `LicenseRef-` and say what it names in `licenseRefs`:

```json
{
  "license": "GPL-3.0-only OR LicenseRef-Acme-Commercial",
  "licenseRefs": {
    "LicenseRef-Acme-Commercial": { "name": "Acme Commercial License", "url": "https://acme.example/license" }
  }
}
```

Each `LicenseRef-` identifier in the expression needs an entry with a `name`; `url` is optional and starts with `https://`. Celesta itself does not read these fields. The registry checks them when a version is published and refuses one it cannot read: write `AND`, `OR`, and `WITH` in capitals with single spaces, spell identifiers as the SPDX list does, and use the current ones (`GPL-2.0-only` or `GPL-2.0-or-later`, not the deprecated `GPL-2.0`). The registry's site and `celesta plugin info` show the license; a version without one is shown as not declared. In a repository plugin, `plugin.json` takes the same two keys and `scripts/plugins/build.mts` copies them into the manifest (its `licenses` key is separate: the license files to copy into the plugin's `licenses/` folder).

A plugin's id uses lowercase letters, digits, `-`, `_`, and `.`, and starts with a letter or digit; `builtin` is reserved for what Celesta has built in. Every file its manifest names is a relative path inside the plugin's folder, without `..` and without a link that leads out of it. Celesta skips a plugin that breaks these rules, has no `celesta` range or a range that leaves out the running Celesta, gives a `protocol` other than its role's, has both the content and media roles, or has a component that breaks the rules above, and says why.

A plugin can bring Agent Skills for the agents that use it. In a repository plugin, list the folders in `plugin.json`:

```json
"skills": ["skills/acme-charts"]
```

Each folder, relative to `plugin.json`, holds a `SKILL.md` that starts with front matter giving `name` and `description`, each on one line (no `>-` or `|` blocks). The `name` is lowercase ASCII letters, digits, and `-`, at most 64 characters, and equals the folder's name; the first-party plugins use `celesta-<id>`. Other files in the folder, such as `references/*.md`, are copied with it. `scripts/plugins/build.mts` checks all of this, rejects a symbolic link or a listed folder that leaves the plugin, and writes the built folders to `skills/<name>/` with `"skills": ["skills/<name>", …]` in `celesta-plugin.json`. A hand-written manifest may list them the same way. Celesta skips a skill listed in a manifest whose folder is missing or leaves the plugin's folder, and says why, without skipping the plugin. A `skills` value that is not a list, such as `"skills": "skills/acme-charts"`, is reported the same way and gives the plugin no skills. A skill whose `SKILL.md` is a symbolic link is not synced or served by the MCP server, and the sync says why. See [Agent skills](/en/docs/plugin-registry/#agent-skills) for how they reach a project.

The samples' READMEs walk through both parts. The repository's `docs/handoff/2026-11-01-plugin-system.md` describes the manifest and the protocol, the `docs/handoff/2026-11-02-plugin-*.md` notes describe what came later (such as `components`), `docs/handoff/2026-11-03-plugin-scene-content.md` describes 3D scenes and notices, `docs/handoff/2026-11-03-plugin-scene-materials.md` describes materials in WGSL, lights, render queues, and outlines, and `docs/handoff/2026-11-03-plugin-vrm.md` describes the VRM plugin and components that take a model file.

## Hooks

Before Celesta runs an entry, it bundles the entry, the npm packages it imports, and the plugin modules it imports into one ES module with [esbuild](https://esbuild.github.io/). A plugin's hooks take part in that bundle: with them, an entry can import the plugin's own file formats or virtual modules it generates, and the plugin can add loaders, `define`s, a banner, or esbuild plugins of its own. The [`palette` sample](https://github.com/celesta-studio/Celesta/blob/main/examples/plugins/palette/) lets an entry `import colors from './brand.palette'`.

In a repository plugin, name the hooks module in `plugin.json`:

```json
{ "id": "palette", "version": "0.1.0", "hooks": "js/hooks.ts", "ambientTypes": "types/ambient.d.ts" }
```

Its default export is an object of hooks, made with `definePlugin` from `@celesta.studio/plugin-kit`, which is on npm with the same version as Celesta. For your editor's types, install the version of the Celesta you build for, such as `npm install --save-dev @celesta.studio/plugin-kit@~0.12.0` for Celesta 0.12 (pre-releases are under the `next` tag); npm installs the `esbuild` it takes as a peer dependency, for types only, within the range it gives. Installing `esbuild` yourself without a range can take a newer one outside that range and break later installs. The `bundler` hook receives the esbuild options Celesta is about to bundle with and returns the options to use:

```ts
import { definePlugin } from '@celesta.studio/plugin-kit';
import type { EsbuildPlugin } from '@celesta.studio/plugin-kit';

const palettes: EsbuildPlugin = {
  name: 'palette',
  setup(build) {
    build.onLoad({ filter: /\.palette$/ }, async (args) => ({ contents: '…', loader: 'js' }));
  },
};

export default definePlugin({
  bundler: (options, context) => ({ ...options, plugins: [...(options.plugins ?? []), palettes] }),
});
```

`context` gives the entry's path (`entry`), the project's folder (`projectRoot`), the plugin's own folder (`pluginDirectory`), whether the bundle is the editor preview's (`sourceLocations`), and Celesta's own `esbuild`, so a hook that needs esbuild's API uses the same version without depending on it. A hook may be async. A plugin may have hooks and nothing else. `scripts/plugins/build.mts` checks the hooks module against Celesta's types and builds it into `js/hooks.mjs`, with everything it imports but Node's built-in modules bundled in. A CommonJS dependency gets Node's `require`, and `__filename` and `__dirname` of `js/hooks.mjs` itself, so one that reads files beside its own source cannot find them. A hook name this Celesta does not know is warned about and ignored.

- **Which plugins' hooks run.** Only those of the plugins the entry's project declares: in `celesta.config.json`'s `plugins.dependencies`, or by being in one of its `plugins.paths` folders, and the plugins those depend on. An entry with no project runs none, and a plugin in your user plugin folder affects no project that does not declare it. A plugin waiting for approval runs no hooks; when the bundle fails then, the error names it.
- **Order.** A plugin's dependencies run before it; otherwise plugins run by id. Each hook receives the options the one before returned, so it decides what to keep of them.
- **What a hook may not change.** The options Celesta needs: `entryPoints`, `bundle`, `write`, `format`, `platform`, `absWorkingDir`, `outfile`, `outdir`, `splitting`, `packages`, `sourcemap`, `sourceRoot`, `sourcesContent`, `jsx`, `jsxDev`, `jsxImportSource`, `jsxFactory`, `jsxFragment`, `tsconfig`, `tsconfigRaw`, `inject`, and the `import.meta.dirname` and `import.meta.filename` `define`s. A hook that changes one, or an esbuild plugin it adds that changes one in its `setup`, fails the bundle with the plugin's id. Celesta's own esbuild plugin runs before the ones hooks add, so `react` and `@celesta.studio/*` always resolve to Celesta's.
- **What the bundle can hold.** Celesta imports the bundle from a temporary folder, so it holds only what it inlines: the `file` and `copy` loaders are refused, as is `packages: 'external'`, and an `external` must be a Node built-in module, a `file:` URL, or (except on Windows, where only a `file:` URL works) an absolute path. Load a format's data with `text`, `json`, `binary`, or `base64`, or as code an `onLoad` returns.
- **Editing in the app.** The preview reloads when a file the bundle read changes, a plugin's own format included, and when one a hook's esbuild plugin lists in `watchFiles` or `watchDirs` does. For a project file whose contents a hook's esbuild plugin returns from `onLoad`, the app does not trust the JSX positions: picking a layer written in it selects the nearest element written elsewhere, usually where the entry uses the component.
- **Speed.** The preview bundles again on every change, so hooks run each time. Celesta writes to standard error when a plugin's hooks, with its esbuild plugins' callbacks, take 250 ms or more.
- **esbuild versions.** The `bundler` hook works with esbuild's own options and plugin API, from the esbuild that comes with Celesta. Celesta changes esbuild's minor version only in a minor release of its own, so a plugin's `celesta` range also fixes the esbuild it gets; `context.esbuild.version` says which.

`ambientTypes` names declarations for what the hooks make importable, such as `declare module '*.palette'`. It must be a `.d.ts` file in a folder of its own below the plugin's folder: the build checks it and copies that folder's `.d.ts` files into `types/`, and Celesta puts them in the TypeScript support (`.celesta/`) of every project that declares the plugin, so the project's imports are typed whether or not an entry imports the plugin's module.

## Media plugin manifests

A media plugin's manifest has `"roles": ["media"]` and `"protocol": 2`, and lists the components the plugin offers under `media`, each with an `id` and a `name` to show:

- `decoders` read files. Each lists the file types it reads in `extensions` (without the dot).
- `videoEncoders` and `audioEncoders` compress pictures and sound. Each lists the codecs it writes in `codecs`, as the part of a WebCodecs codec string before its first dot (`avc1` for H.264, `mp4a` for AAC), and a video encoder may list the pixel formats it takes in `inputFormats`.
- `muxers` write files. Each lists the `extensions` it writes, the codecs it takes in `video` and `audio` (a muxer without `audio` writes no sound), the codecs it writes by default in `defaultVideo` and `defaultAudio`, and `"trimsLeadingAudio": true` when it can hide sound placed before the start, which `--loop` uses.
- `priority` is optional: a whole number, `0` when absent. Among plugins from the same place (the ones you installed, or the ones that come with Celesta), a plugin with a higher `priority` has its decoders asked first and its muxers and encoders chosen as defaults first. The `ffmpeg` plugin that comes with Celesta has `"priority": 1`, so it goes before the other plugins that come with Celesta. A `priority` that is not a whole number is skipped with a reason, and the plugin is read as `0`.

```json
{
  "id": "ffmpeg",
  "name": "FFmpeg",
  "version": "0.10.0",
  "celesta": ">=0.10.0, <0.11.0",
  "protocol": 2,
  "roles": ["media"],
  "executable": { "macos-aarch64": "bin/celesta-codec-ffmpeg" },
  "media": {
    "decoders": [
      { "id": "ffmpeg", "name": "FFmpeg", "extensions": ["mp4", "mov", "webm", "mp3", "wav"] }
    ],
    "videoEncoders": [
      { "id": "prores", "name": "ProRes", "codecs": ["ap4h"], "inputFormats": ["rgba16"] }
    ],
    "audioEncoders": [
      { "id": "aac", "name": "AAC", "codecs": ["mp4a"] }
    ],
    "muxers": [
      { "id": "mp4", "name": "MP4", "extensions": ["mp4"], "video": ["avc1"], "audio": ["mp4a"],
        "defaultVideo": "avc1", "defaultAudio": "mp4a", "trimsLeadingAudio": true }
    ]
  }
}
```

The plugin's own `name` is optional: the display name the editor's export page shows beside a component, the plugin's `id` when absent. A component's `id` follows the rules for a plugin's id (see [Write a plugin](/en/docs/plugin-development/)) and is not used by another component of the same kind in the same plugin; Celesta skips a component that breaks this, says why, and keeps the plugin's other components. Components are named `<plugin>/<component>`, such as `ffmpeg-x264/libx264`. When a plugin runs, Celesta asks it to describe its components: whether each works on this computer (an FFmpeg built without libvpx says so for `vp9`, with the reason) and its settings. A plugin is either a media plugin or a content plugin: a manifest with both roles is skipped. A plugin made for the older `"roles": ["codec"]` is ignored, and Celesta reads no media through it: install a release of it made for your Celesta, or, in a source build, build `plugins/ffmpeg` again.

## Declare what your plugin needs

A plugin lists the plugins it needs in its manifest's `dependencies`, from plugin id to a version requirement, with the meaning of `plugins.dependencies`. In a repository plugin, write it in `plugin.json`; `scripts/plugins/build.mts` checks it and copies it into `celesta-plugin.json`.

- A key is a plugin id, not a package. A plugin does not depend on `react` or the `@celesta.studio/*` packages: they come with Celesta at its version, and the manifest's `celesta` range already covers them. A key such as `@celesta.studio/character` is refused with `@celesta.studio/character: runtime packages ship with Celesta; the manifest's celesta range covers them`.
- `builtin`, the plugin's own id, and a media plugin cannot be dependencies either. A module cannot import a media plugin.
- A media plugin cannot have dependencies: it runs as a program of its own and cannot import a plugin's module. `build.mts` refuses them, and `celesta plugin install` fails for a media plugin in a project folder whose manifest has them: `acme.codec is a media plugin; media plugins cannot have dependencies`.
- A requirement is a Cargo version requirement such as `"0.2"` or `">=0.2.1, <0.4"`, without `||`, hyphen ranges, or build metadata.

`build.mts` refuses such an entry. Celesta leaves out an entry it cannot use from a built manifest, says why (`plugins/sharevox/celesta-plugin.json: a dependency was left out: …`), and keeps the plugin's other dependencies.

`build.mts` does not bundle another plugin's module into yours: `@celesta-plugin/voicevox` stays an import, which Celesta resolves to the installed `voicevox`. It type-checks your module against the declarations of each plugin it needs. It looks for them first in the plugin folder named after the id beside your plugin's folder (`externals/voicevox` for `externals/sharevox`), whose declarations it emits from source, and then in the plugin folders on `CELESTA_PLUGIN_PATH`, where you can point it at an installed copy. It stops when it finds neither, naming both places, and when the plugin it finds is a media plugin.

The registry publishes each version's `dependencies` in its `index/<id>.json`. It accepts a version at publish only when each plugin it needs is one the registry has, other than the plugin itself and not a media plugin, with a published version the requirement matches, so publish the plugins your plugin needs first. It does not check that every plugin in a project fits together: that depends on the project, and Celesta checks it when it locks one.

To develop a plugin that needs another inside a project, build it into one of the project's folders and list it in `plugins.dependencies`. Then `celesta plugin install` locks it from its folder (`local`) and locks what it needs with it. A plugin in `plugins.paths` that the config does not list brings no dependencies.

## Build a plugin outside Celesta's repository

A plugin kept in a repository of its own builds with `celesta-plugin-build`, from the npm package `@celesta.studio/plugin-build`. It is the build Celesta uses for its own plugins and needs no checkout of Celesta. Install the version of the Celesta you build for as a development dependency, as with `@celesta.studio/plugin-kit` (pre-releases are under the `next` tag):

```sh
pnpm add --save-dev @celesta.studio/plugin-build@~0.12.0
pnpm exec celesta-plugin-build            # in the folder that holds plugin.json
```

A plugin with a module also installs what the module imports as development dependencies, so that the build can type-check it: `react` and `@types/react`, and the `@celesta.studio/*` packages and `@celesta-plugin/*` modules it imports, at the version of the Celesta it builds for, as in `pnpm add --save-dev @celesta.studio/react@~0.12.0 @celesta.studio/layout@~0.12.0`. They are on npm with Celesta's version (pre-releases under the `next` tag): `@celesta.studio/react`, `math`, `media-utils`, `layout`, `shapes`, `text`, `shader`, `project`, `character`, `debug`, and `transitions`; the modules `@celesta-plugin/code` and `components` of the plugins Celesta includes; and `@celesta-plugin/score`, the module of the plugin `score`, which a project adds with `celesta plugin add score`. The build bundles none of them: Celesta supplies `react` and the `@celesta.studio/*` packages when it loads the plugin, and resolves a `@celesta-plugin/*` module to the plugin with that id. (`@celesta.studio/exporter` is on npm too, but it is a Node.js library that runs Celesta's exporter, not something a module imports.) A plugin with hooks installs `@celesta.studio/plugin-kit` of the same version: the build bundles the `definePlugin` the hooks import from it.

It needs Node.js 22 or later, and Rust (`cargo` and `rustc`) for a plugin with a program. It writes the plugin directory to `dist/<id>/` (`--out <folder>` for another place), which Celesta loads from `--plugin-dir dist`, from `CELESTA_PLUGIN_PATH`, or from a folder added in the app's Plugins tab.

`plugin.json` takes the manifest's keys and a few the build reads:

```json
{
  "id": "acme.demo",
  "version": "0.2.0",
  "celesta": ">=0.12.0",
  "description": "Draws demos.",
  "homepage": "https://github.com/acme/celesta-plugin-demo",
  "license": "MIT OR Apache-2.0",
  "licenses": ["LICENSE-MIT", "LICENSE-APACHE"],
  "cargoPackage": "celesta-plugin-demo",
  "module": "js/index.ts",
  "components": [{ "name": "Demo", "label": "Demo", "src": "model", "extensions": ["demo"], "aspect": 1 }]
}
```

- `celesta` is required (or pass `--celesta <range>` to override it). The build copies it into the manifest as it is (an open upper bound such as `">=0.12.0"` is allowed), and stops unless it includes the build's own version and each version of the `celesta-plugin` crate in the plugin's `Cargo.lock`, such as `celesta is ">=0.11.0, <0.12.0", which leaves out @celesta.studio/plugin-build 0.12.0`.
- `cargoPackage` is the Cargo package of the program, built with `cargo build --release --locked`; its version must be `plugin.json`'s. The program is the package's binary of the same name; `cargoBin` names another binary of the package (a `[[bin]]` with its own `name`, such as `celesta-plugin-demo` in the package `demo`). `--features <features>` (comma- or space-separated) and `--no-default-features` are passed to Cargo, for a feature you turn on only in your own builds. It is built for `--target` or `CARGO_BUILD_TARGET`, and otherwise for the host. On Windows (MSVC), Rust links the Visual C++ runtime dynamically by default and the build does not bundle its DLLs; either place the runtime DLLs beside the executable in `bin/windows-x86_64/` (or require the Visual C++ Redistributable), or link statically by setting `rustflags = ["-C", "target-feature=+crt-static"]` under `[target.'cfg(all(target_os = "windows", target_env = "msvc"))']` in the plugin's `.cargo/config.toml`.
- `module` is the component module's entry, `index.ts`. The build type-checks it against the `@celesta.studio/*` packages the plugin installs and bundles it into `js/index.js`, leaving `react`, `@celesta.studio/*`, and other plugins' modules to the Celesta that loads it. The npm packages it imports otherwise are bundled in.
- `licenses` are copied into `licenses/`. For a plugin with a program, the build adds the license texts of the crates the program is built from (with the features it is built with) in `licenses/rust/<crate>-<version>/`, with their names, versions, licenses, and repositories in `licenses/rust-packages.json`. For a plugin with a module or hooks, it adds those of the npm packages they bundle in `licenses/npm/<package>-<version>/` (`@scope/name` as `@scope__name`), with their list in `licenses/npm-packages.json`. It names the crates and packages whose license files it did not find.
- `description` and `homepage` (an `https://` URL) are shown by the registry; Celesta does not read them.
- `hooks`, `ambientTypes`, `skills`, `dependencies`, `license`, `licenseRefs`, and the others work as this chapter describes.

Each system builds its own program, so a release builds on each target with the whole list of targets, and writes the archives:

```sh
pnpm exec celesta-plugin-build --targets linux-aarch64,linux-x86_64,macos-aarch64,windows-aarch64,windows-x86_64 \
  --registry dist/registry --download dist/release
```

`--targets` makes each target's manifest name every target's program, so that the archives of all targets carry the same manifest. `--registry <folder>` writes `<folder>/<id>/<target>.zip`, which holds the plugin directory's contents at its root, for the registry; a plugin without a program has one archive, `any.zip`. `--download <folder>` writes `<folder>/<cargoBin, cargoPackage, or id>-<version>-<target>.zip`, which holds the plugin directory itself, for a release page; a run whose plugins would write the same name fails before it builds anything. The archives have the same bytes whenever the same files go in: the entries are sorted and dated 1980-01-01, the program is marked 0755 and the other files 0644. They hold what the manifest names and the licenses: the manifest, this target's program with the rest of its folder (`bin/<target>/`, where the native libraries the program loads go, such as DLLs, and which goes in whole), `js/` (`js/hooks.mjs` alone without a module), `types/`, and the skills. Anything else in the plugin directory stays out, such as another target's program left there by an earlier run, or `.DS_Store`. A program built under a former name is removed, and `--registry` and `--download` may not write into the plugin directory. A run keeps other targets' programs only when an earlier run built them in this directory (a `--targets` run names programs it did not build) as the binary `cargoBin` names now, with the same `celesta` range and the same Cargo features. `celesta-plugin-build --help` lists the other options.

## In Celesta's repository

This part is for contributors to Celesta's own plugins. A first-party plugin that follows Celesta's version (`FOLLOWS_CELESTA` in `scripts/plugins/version.mts`) writes `"workspace"` for a dependency on another such plugin, and `build.mts` writes the same range it writes for `celesta`, such as `>=0.12.0-alpha.2, <0.13.0`, so their pre-releases match each other. `"workspace"` anywhere else is refused. `scripts/plugins/affected.mts` counts the inputs of the plugins a plugin needs as its own, so a change to `voicevox` tests `sharevox` too, and `scripts/publish-plugins.py` sends plugins after the ones they need, since the registry would refuse them otherwise.

## Shared memory and other FFmpeg builds

Video frames cross memory Celesta shares with the media plugin's process, which no other process or user can open, rather than the plugin's pipes, when the plugin supports it (the `ffmpeg` plugin does from Celesta 0.10): the frames a decoder sends Celesta, and the frames an export sends a video encoder. An export sends its video encoder up to three frames ahead, in shared memory or through the pipe, so Celesta renders the next frames while the plugin encodes the earlier ones; for very large frames, such as 8K, it sends fewer, so that the frames waiting stay within 256 MiB. A plugin or video encoder that does not support it and decoded frames larger than 4096×2560 go through the pipe. So do exported frames of more than about 33 megapixels (such as 8192×4320): the shared memory holds a frame in the largest format the encoder accepts (16-bit RGBA for the `ffmpeg` plugin's encoders) and stays within 256 MiB. When Celesta cannot set up the shared memory itself (the system refuses to create it or to hand it to the plugin's process), the frames go through the pipe, and Celesta prints `celesta: frames go through the pipe:` with the reason once on stderr. If a media plugin misbehaves with it, set the environment variable `CELESTA_CODEC_SHARED_MEMORY=0` where you start Celesta to keep every frame, decoded or exported, in the pipe.

For GPU preview and export, the `ffmpeg` decoder can send supported 10-bit 4:2:0 SDR and HDR sources as P010. This reduces transfer size to 3 bytes per pixel instead of 4 for RGBA8 and moves color conversion and HDR tone mapping to the renderer. Older plugins and unsupported sources keep their existing decode paths. CPU export is unchanged.

For an A/B comparison of the same export, set `CELESTA_DECODE_YUV=0` before starting Celesta to request only RGBA8 decoded frames, even when the GPU path would accept YUV (including P010). Unset or any other value keeps the usual pixel-format negotiation. This does not change encoding or the plugin's RGBA conversion.

For GPU export, opaque `ffmpeg/vp9` can take YUV420P readback directly, without the plugin's RGB→YUV conversion, when the GPU supports it and is not a software renderer. VP9 with **Keep alpha** enabled (the default) and ProRes still take RGBA16. Set `CELESTA_EXPORT_YUV=0` before starting Celesta to disable YUV readback offers for every encoder: VP9 falls back to RGBA16, and x264 to RGBA8 (RGBA16 for 10-bit). Unset or any other value preserves normal negotiation. This switch does not affect decoding.

The `ffmpeg` decoder can answer NV12 or I420. On macOS, `avfoundation`, and on Windows, `mediafoundation`, can answer NV12 for offered, even-sized, upright 8-bit 4:2:0 H.264 and HEVC Main SDR video with a supported BT.601/709 matrix, BT.601/709-compatible primaries and transfer (or untagged), and left chroma siting. Other sources and RGBA-only offers keep its existing RGBA conversion; alpha, rotated, HDR and 10-bit sources do not take this NV12 path. Media Foundation disables its video processor for NV12 and verifies the negotiated matrix/range; its other sources keep the existing RGB32 reader.

To use your own build, use a separate prefix for each variant and the environment variables in [Build from source](/en/docs/build-from-source/). Build the desired plugin with `node scripts/plugins/build.mts plugins/ffmpeg-x264 --out <your user plugin folder>` (or `plugins/ffmpeg` for the standard build). The user folder is searched before bundled plugins, and the app asks before running them. Only `ffmpeg-x264` ships `LICENSE-GPL-2.0` and `GPL-SOURCE-OFFER.md`; `ffmpeg` ships `LICENSE-LGPL-2.1` and `FFMPEG-SOURCE.md`. Both builds retain `LICENSE-MIT` and `LICENSE-APACHE`. The repository root contains only Celesta's MIT/Apache license texts; FFmpeg GPL/LGPL texts live under the relevant plugin folders. In a package, they remain in each plugin's `licenses/` folder and describe the linked FFmpeg build. Update source and relinking materials to match any build you distribute.
