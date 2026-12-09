# Shared 3D space

Several plugin scenes drawn together: one colour and depth target, one
camera, one set of lights, each member placed by coordinates. Design:
[`docs/superpowers/specs/2026-12-09-shared-3d-space-design.md`](../superpowers/specs/2026-12-09-shared-3d-space-design.md).
Follow-up: celesta-studio/Celesta#990 (2D layers as planes in a space).

## Specification

- **`LayerContent::Space`** (`celesta-composition`): `canvas`, an optional
  `camera` (`SpaceCamera`: position, target, up, a perspective `fov` in
  degrees or an orthographic `height` in metres) and `lights`
  (`SpaceLights`: directional lights and a flat ambient, linear colour),
  and `members`.
- **A member** (`SpaceMember`) has the layer `id` errors name, its
  `content` (typed; today plugin content only), a placement (`position` in
  metres, `rotation` as a quaternion, one `scale` above 0), a `drawOrder`,
  and the `offers` it declares (`camera`, `lights`). A space has at most 16
  members with distinct ids; a space that breaks a rule does not
  deserialize.
- **The camera and the lights** are each the space's own when it has
  them; else those of the first member, in order, that declares the offer;
  else, for the lights, `space::default_lights` (Unity's default
  directional light and ambient colour, the VRM plugin's reference scene).
  A space with no camera from either is `GpuRenderError::InvalidSpace`.
  An offer is in the member's own coordinates and moves with its
  placement: the camera's eye and direction move and turn, its distances
  (depth range, orthographic height) grow with the member's scale, and the
  view stays unscaled. Offered lights turn with the member; their ambient
  keeps only its flat term unless the member is unturned.
- **What a member is told.** A frame request carries `space`
  (`SpaceInputs`): the space's canvas, and the camera and lights settled by
  then, in the member's own coordinates. The camera's supplier is asked
  first (told no camera), then the lights', then the rest in member order;
  each member is asked once. A `camera` or `lights` in the answer of a
  member whose offer is not taken is ignored, so a plugin that knows
  nothing of spaces is a plain member. A declared offer that is taken and
  missing from the answer is an error under the member's id.
- **A scene used alone** is asked without `space`, exactly as before, and
  drawn as the one member of its own space through the same code. Its
  frame needs a `camera`; without `lights` nothing lights it.
- **Drawing.** Every member's draws go into one queue: by render queue;
  in the opaque queues by member, then draw index; in the transparent ones
  by the member's `drawOrder`, then back to front by the sort centre
  (moved by the member's placement), then member, then draw index. A
  member's placement is multiplied into its draws' `world`. Members of one
  model skin into an instance of the model's per-draw buffers each.
- **Not told: the placement.** A plugin's own physics runs in the member's
  coordinates.
- **Errors.** A failing member fails the render under its own id, as a
  plugin layer does. A meshes plugin as a member is refused before it is
  asked for a frame.
- **Measuring** a space (a plane's first pass) asks no plugin: the canvas
  is the space's own.

## The material interface changed

`frame.time` is gone (`Frame::celesta_reserved0` holds its place) and
`draw.time` replaces it: members run on their own clocks. A material that
animates by time reads `draw.time`. MToon (`plugins/vrm/src/mtoon.wgsl`)
does.

## The plugin interface changed

- `ContentProvider::frame` takes a fourth argument, `space:
  Option<&SpaceInputs>`. A plugin that ignores it works as before.
- `SceneFrame::camera` and `SceneFrame::lights` are `Option`s. On the wire
  the keys are left out when absent; protocol 1 still.

## Where it lives

| Piece | Where |
| --- | --- |
| Types | `crates/composition/src/model.rs` (`Space`, `SpaceMember`, …), `crates/plugin/src/scene.rs` (`SpaceInputs`) |
| Placement, camera and light conversion, who supplies what | `crates/gpu-renderer/src/space.rs` |
| Asking the members, instances, the buffer budget | `GpuRenderer::space_layer_texture`, `open_model`, `ask_frame` in `crates/gpu-renderer/src/mesh.rs` |
| The queue and the draw | `space_queue`, `sort_queue`, `sort_depth`, `GpuRenderer::space_texture` in `crates/gpu-renderer/src/scene.rs` |

The per-render answer cache (`AskedFrame`) keys on `space` too, so the
same member in two spaces is asked for each.

## Compositions: `<Scene3D>`

- `<Scene3D width height camera? lights?>` (`packages/react/src/scene3d.ts`)
  renders host element `scene-3d`, whose content is the `space`. It walks
  its host children: a `plugin-layer` is a member; a `sequence` or
  `freeze-frame` is walked into (timing only, no layer props); anything
  else throws. `useScene3D()` reads the context the component provides,
  and `linearColor` is exported for plugin components that take colours.
- `<PluginLayer>` takes the member props (`position`, `rotation`, `scale`,
  `visible`, `drawOrder`, `offers`). `rotation` is three angles in degrees,
  composed `qY · qX · qZ`, or a quaternion. Outside a space `scale` and a
  numeric `rotation` are the layer's own, as before, and the others throw.
  A member takes none of the common layer props but `id`.
- A member's id follows the layer rule (authored `id`, else its path), and
  the node is recorded for `layerSource` (`HostWalk::memberId`).

## Plugins as members

- **The pattern**, shown by `examples/plugins/turntable`: the component
  asks `useScene3D()`, passes the placement through, and declares `offers`
  only for what its user asked for, repeating it in `data`; the program
  answers with a camera or lights only alone, or when `data` asks.
- **`<Vrm>`** inside a space sends no `canvas` (`width`, `height`, and
  `aspect` throw), and offers a camera or lights when its `camera` or
  `lights` prop is given. The plugin frames a member's presets for the
  space's canvas with `far` 1000 m (`camera::SPACE_FAR`), and
  `lookAt="camera"` looks at the space's camera, else at the avatar's own
  (it is asked first when it supplies the camera), else it is an error.
- `plugins/vrm/demo-space.tsx` is the example: two avatars, one walking a
  circle around the other. `examples/synthetic-avatar.rs` writes the tests'
  avatar to a file to try it without a model.

## Member ids outside the renderer

A member's id reaches the user as text only: in a render error's message
and in a plugin notice (`crates/editor/src/preview.rs`,
`crates/exporter/src/render.rs`). Nothing looks a reported layer id up in
the layer tree, so the editor and the MCP server needed no change.

## Checks

- `cargo test --workspace --no-fail-fast`: every binary passes.
- `crates/gpu-renderer/src/tests/space.rs`: occlusion by position,
  placement, each camera and light source and their order, what members
  are told, an undeclared offer ignored, the errors, `drawOrder` against a
  nearer-centred model, two members of one model in their own poses,
  measuring, and a lone layer asked without `space`.
- The VRM plugin's suite (`cargo test --manifest-path plugins/Cargo.toml
  -p celesta-plugin-vrm`) passes unchanged, MToon's UV animation included.
- `examples/plugins/turntable/demo.tsx`, frame 30, rendered on the base
  commit twice and on this branch: the three PNGs are byte-identical.
- `packages/react/test/scene3d.test.mts`: the members and their defaults,
  rotations, timing wrappers, ids, the camera and lights, every refusal.
- `examples/plugins/turntable/tests/process.rs`: two members through the
  plugin's real process. `plugins/vrm/js/test/vrm.test.mts` and the
  plugin's `camera` and `look_at` tests: `<Vrm>` as a member.
- A React entry with two `<Turntable>` members, and `demo-space.tsx` with
  the synthetic avatar, rendered through the exporter and looked at.

## Not done

- The buffer budget's refusal for a space has no rendering test (it needs
  over 1 GiB of models); `space_buffer_bytes` is unit-tested.
- Offered ambient light loses its directional terms under a turned member.
