# Inochi2D plugin prototype (2026-11-29)

A prototype content plugin, `plugins/inochi2d`, that draws Inochi2D puppets
(`.inp`, `.inx`) as 2D meshes. Inox2D, the Rust implementation of
Inochi2D, poses the puppet; the plugin collects Inox2D's draw calls and
answers them as `MeshModel` and `MeshFrame`. It is a prototype: it shows
what works through today's mesh protocol and what Celesta and Inox2D still
lack, and it is not offered in the Add menu's documentation, the user
guide, or the skill.

## Why Inox2D

- The Inochi2D 0.8.7 reference runtime (D) renders with OpenGL only. Its
  Overlay, Darken, ColorBurn, HardLight, SoftLight, and Difference blend
  modes need `KHR_blend_equation_advanced` and fall back to Normal without
  it (`inSetBlendMode` in `core/nodes/common.d`), so rendering through it
  would differ per GPU. Celesta draws instead, as it does for every mesh
  plugin.
- Inochi2D 0.9 (unreleased) returns a renderer-agnostic draw list through a
  C FFI (normal, defineMask, pushMask, popMask, compositeBegin,
  compositeEnd, compositeBlit), which fits Celesta's drawing well. But no
  0.9 commit animates an existing (0.8, INP1) puppet: on `main` and on the
  last commit its CI passed (`9cd0be6`, 2026-10-03) loading bindings is
  commented out, and on `79184e9` (2026-07-03) it reads the key `prop`
  while 0.8 files write `param_name`. `main` has failed upstream CI since
  2026-11-20. Worth checking again once 0.9 is released.
- Inox2D reads INP1, applies transform, deform, and zSort bindings, and
  steps SimplePhysics; its `InoxRenderer` trait lets a program collect
  draw calls without a GPU.

## The plugin

- Package and binary `celesta-plugin-inochi2d`, plugin id `inochi2d`, a
  member of the plugins workspace. Inox2D is a git dependency pinned to
  `d4dd9dd` (its `main` is 0.3.0, unpublished; crates.io has 0.2.0 from
  2024). Its BSD-2-Clause text ships as `LICENSE-inox2d`.
- `<Inochi2D src parameters tracks>` (`js/src/index.ts`, a private pnpm
  workspace package `celesta-plugin-inochi2d-js` for its tests, as the VRM
  plugin's is): the puppet as asset
  `model`; `parameters` held for the whole sequence and `tracks` keyframed
  on the sequence's frames, linear between keyframes, both by parameter
  name (`"Head:: Yaw-Pitch"`), a number or `[x, y]`. They become the data
  `{ tracks: { name: [{ time, value }] } }`, in seconds.
- **Canvas.** Puppets have no canvas size: the layer is the rest pose's
  bounds with 15 % room on each side. A pose that leaves it is clipped.
- **Clock.** A frame is the puppet after `round(time × 120)` steps of
  1/120 s from 0 s, each step reading the tracks at its own time, so the
  tracks are sampled on that grid. A model keeps the puppet its last
  request ended on and steps on from it for a later time with the same
  data; any other request reloads the puppet and steps from 0 (Inox2D's
  `Puppet` cannot be cloned, so there are no checkpoints).
- **Meshes.** Every Part drawn at rest is a mesh, in first-drawn order;
  each frame lists the Parts drawn normally in Inox2D's draw order, then
  the rest hidden. Positions are the node's absolute transform applied to
  the vertices plus their deformation, moved onto the canvas.
- **Textures** are decoded by Inox2D (premultiplied in the file),
  unpremultiplied for Celesta, and sampled as clear outside [0, 1]
  (`outside: "clear"`), as Inochi2D's are.
- **Composites** are mesh groups: their opacity, tint (as multiply),
  screen tint, blend, and mask; the Parts drawn in them belong to them.
- **Blends** follow the Inochi2D 0.8.7 runtime: a Part as a GPU with
  `KHR_blend_equation_advanced` draws it, a Composite by the legacy states
  (`src/blends.rs`). Inox2D reads seven blend modes, so the plugin reads
  each node's `blend_mode` from the puppet's JSON (`src/puppet_json.rs`),
  matching nodes by the UUID Inox2D's `InoxNodeUuid` hashes.
- **Masks** are their sources in order, each masking or dodging, each with
  its source node's own `mask_threshold` (0.5 when absent), as 0.8.7 uses
  them; Inox2D keeps one threshold per masked part.
- **Notices.** The puppet's name, artist, rigger, copyright, and licence URL
  as one `info` notice; a `warning` for what is drawn approximately.

These use the mesh features of
`docs/superpowers/specs/2026-11-29-plugin-mesh-blend-offscreen-design.md`;
the first version of this prototype worked around their absence (a padded
clear border, flattened composites, ClipToLower as a mask by the
composite's earlier parts, Screen and ColorDodge drawn normally).

### What the plugin still works around

| Gap | Where | Workaround |
| --- | --- | --- |
| Inox2D draws a Composite's children without their masks. | Inox2D | The plugin takes a child's masks from its own `Masks` component. |
| Inox2D skips a parameter whose value is exactly (0, 0), so a parameter whose default is not (0, 0) cannot reach (0, 0) (Aka's `Mouth:: Shape` rests at (1, 1) and stayed open). | Inox2D | Exact (0, 0) is sent as (1e-6, 0). |
| Inox2D's `BlendMode` reads seven modes and its masks one threshold. | Inox2D | Blend modes and thresholds read from the puppet's JSON. |
| Subtract, Inverse, DestinationIn; a Composite's Lighten, ColorDodge, Exclusion. | Celesta | Drawn as `normal`, or the nearest formula, with a warning. |
| A Composite as a mask source. | Celesta | Its Parts mask one by one (masks by groups are not drawn yet). |

## Not done

- Celesta: masks by groups (in the wire format, refused when drawn).
- Inox2D, needing a fork: opacity, tint, and screen tint bindings (logged
  through `tracing` and dropped), MeshGroup, the embedded animations,
  automation, `enabled` on nodes, `mesh.origin`, a puppet state that can
  be saved and restored (checkpoints, as the VRM plugin's spring bones
  keep), and its `HashMap`s, whose order changes per process (harmless for
  Aka, see Checks).
- MeshGroups, which Inox2D does not support: Midori's two composites under
  MeshGroups draw nothing as composites (the model has 1 group of her 3).
- Thresholds that a parameter animates (`alphaThreshold`).
- Tint order: Inochi2D screens then multiplies; Celesta multiplies then
  screens. They differ only when both are set.
- Usage rights (`meta.rights`) as warnings, as the VRM plugin does for its
  terms. Inox2D's reader of them was not tried on a puppet that has them.
- No reference render was compared: the look is checked by eye only.
- Rust tests (a puppet is not in the repository), the user guide, the
  skill, and the editor were not touched.

## Checks

On macOS 26 on Apple silicon (Metal), with Aka (seagetch, CC BY 4.0) from
Inochi2D's example models, kept in the git-ignored
`plugins/inochi2d/assets/`:

- Aka's bindings are transform, deform, and zSort only (259), all of which
  Inox2D applies; it has 76 Parts, 22 Parts with masks, 3 composites, 4
  ClipToLower Parts, and 19 SimplePhysics nodes. The model has 76 meshes,
  26 of them masked (the 22 and the 4 ClipToLower).
- `cargo run --release -p celesta-plugin-inochi2d --example check --
  <Aka.inx>` (from `plugins/`): 60 frames asked in order and out of order
  are equal bit for bit, the hair keeps moving after the head stops, and
  two runs (two processes) print the same hash.
- `celesta-exporter --react plugins/inochi2d/demo.tsx` with
  `--plugin-dir plugins/dist`: stills, and a 180-frame 1920x1080 MP4 in
  about 3.6 s through the `avfoundation` media plugin. Frame 100 exported in
  six separate runs gave the same PNG.
- `Mouth:: Shape` at (0, 0) draws a closed mouth, at (1, 1) an open one.
- `cargo clippy -p celesta-plugin-inochi2d --all-targets -- -D warnings`
  and `cargo fmt` in `plugins/`.
- `pnpm --filter celesta-plugin-inochi2d-js test` (the data `<Inochi2D>`
  sends, and the demo type-checked) and `pnpm --dir scripts/plugins test`
  (its plugin inputs test now lists `inochi2d`).
- The 0.9 findings above come from building Inochi2D 0.9 as a dynamic
  library with LDC 1.43 and reading its draw list for Aka.

Midori, the other example model (updated for 0.8 in 2023-04), shows what
the prototype cannot draw yet:

- 81 Parts, 8 MeshGroups (the body, face, lips, and both eyes deform their
  Parts through them), 3 composites, 20 SimplePhysics nodes, blends Normal
  65, Multiply 8, LinearDodge 7, ClipToLower 4; no opacity or tint
  bindings, no automation, no animations.
- Drawn by the first version of the prototype, the eyes were wrong (one
  closed, the other its white without the iris) and the hair's LinearDodge
  highlights blew out to white (drawn additively; 0.8.7's LinearDodge is
  `ONE, ONE_MINUS_SRC_COLOR`, which is screen).
- With the mesh features (ordered mask and dodge sources with their own
  thresholds, LinearDodge as `screen`), both eyes draw open with their
  irises at rest and the highlights are not white; checked by eye at frame
  0. Two of its composites sit under MeshGroups and still draw nothing as
  composites.
- Its metadata strings are padded with NULs, which the plugin's credit
  notice trims.
- No example model uses opacity, tint, or screen tint bindings, or
  animations; a puppet that does was not found to test with.

After the mesh features (`check` from `plugins/`): Aka opens with 76
meshes, 22 masked, 3 groups; Midori with 81 meshes, 23 masked, 1 group;
for both, 60 frames asked in order and out of order are equal bit for bit.
`cargo test -p celesta-plugin-inochi2d` runs the blend tables, the JSON
reader, and (with Aka present) the node ids against the JSON's UUIDs.
