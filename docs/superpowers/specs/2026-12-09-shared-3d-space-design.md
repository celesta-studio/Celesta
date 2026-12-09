# Shared 3D space design

Builds on the 3D plugin content design
(`2026-11-03-plugin-3d-content-vrm-design.md`,
`docs/handoff/2026-11-03-plugin-scene-content.md`,
`2026-11-03-plugin-scene-materials.md`). The MMD plugin design
(`2026-12-09-mmd-plugin-design.md`) depends on this one. Follow-up:
celesta-studio/Celesta#990 (2D layers as planes in a space).

## Intent

Today each 3D plugin layer is drawn alone, with a camera, lights, and depth
of its own, and flattened before it meets anything else. Two models can
only be stacked as pictures.

Models from different plugins, a VRM avatar and an MMD model for example,
have to share one space: placed by coordinates, seen through one camera, lit
by the same lights, hiding and shadowing each other by where they stand. A
dancer stands on a stage model; two characters stand side by side and one
passes behind the other.

## Goals

- Several plugin scenes, from any plugins, drawn into one colour and depth
  target with one camera, one set of lights, and one shadow map.
- Each member placed in the space by a position, rotation, and scale that
  its plugin does not need to know about.
- The camera and lights given by the composition, or offered by a member
  (a camera read from a motion file, a plugin's framing preset).
- A plugin scene used alone keeps working and looks as it does today.
- Frames stay a pure function of the composition and the time.

## Non-goals

- 2D layers as members (#990). This design keeps the door open: members are
  a typed list, and a child a space cannot hold is an error, never ignored.
- Per-member opacity, blend mode, effects, or masks. Those belong to a
  layer's texture, and a member has none; the space as a whole is the layer
  and takes them all.
- Groups inside a space, and one member following another's bone.
- Selecting or moving a member on the editor's canvas. The space is edited
  in source; the editor shows it as one layer.
- Depth shared between two spaces, or between a space and 2D layers.
- Physics or collisions between members.
- The CPU renderer and `@celesta/web`, as for all scene content.

## Anti-goals

- A plugin having to know which other plugins share its space.
- A composition that worked before changing its picture.

## Approaches

| | The host owns the space | Layers composited by depth | Several models inside one plugin |
| --- | --- | --- | --- |
| How | Members return draws; Celesta draws them all in one pass | Each layer keeps its own pass and also writes depth; the compositor picks the nearer pixel | A plugin's component takes a list of models |
| Different plugins together | Yes | Yes | No |
| Transparency, antialiased edges | Sorted across members | Wrong: one depth per pixel | Right within the plugin |
| Shadows between models | Yes | No | Within the plugin |
| Per-layer effects | On the space only | Kept | On the layer |

**Chosen: the host owns the space.** Compositing by depth cannot blend
hair or lenses over another model, and the in-plugin list does not meet the
requirement at all.

## Composition

```tsx
<Scene3D width={1920} height={1080} camera={…} lights={…} shadows>
  <Mmd src="./stage.pmx" />
  <Mmd src="./dancer.pmx" motions={…} position={[-1, 0, 0]} />
  <Vrm src="./avatar.vrm" position={[1, 0, 0]} rotation={[0, 30, 0]} />
</Scene3D>
```

A sketch; the plan settles the names.

- `<Scene3D>` is a layer like any other: it has a size, takes the common
  layer props, and composites as one texture.
- Its children are plugin layers that return scenes. Anything else as a
  child is an error naming the child: another kind of layer, a group, or a
  plugin layer whose content turns out to be 2D meshes.
- `<Sequence>`, `<Loop>`, and `<FreezeFrame>` may stand between the space
  and a member, for timing only: the member takes their clock and is absent
  outside their range. Their layer props (`x`, `opacity`, and the like) are
  an error there.
- A member takes `position` (metres), `rotation` (degrees about x, y, z,
  or a quaternion), and `scale` (one number: uniform, so widths a material measures in metres
  stay meaningful), `visible`, and `drawOrder` (below). Of the common layer
  props a member takes `id` only; the others are an error. The placement
  props outside a space are an error too.
- A member's layer id follows the usual rule (its path, or its `id`), so
  errors, notices, and "open source" name the member. In the editor a
  member's problem selects the space's layer.
- `<PluginLayer>` carries the placement; plugin components pass it through.
  A React context tells a component it is inside a space, so it can leave
  out what the space decides (its own canvas, a default camera).
- The space is `LayerContent::Space` in the composition model: the canvas,
  the optional camera, lights, shadow, and blend space, and `members`, a
  list of typed entries (today one kind: plugin content with a placement
  and the member's layer id).

### A plugin scene used alone

A scene layer outside any `<Scene3D>` is drawn as a space of one member,
through the same code, with the member's own canvas, camera, lights, and
shadow projection, all from its answer as today. Its requests carry no
`space`, so they are the requests of today. Existing compositions are
unchanged, and are the regression check for the renderer work: the same
pictures before and after.

## Camera, lights, and shadow

Each is settled per frame by the same rule:

1. the space's prop, if given;
2. else the first member, in tree order, that offers one;
3. else, for the camera, an error; for lights, one white directional light
   from the upper front and a flat ambient (the VRM plugin's reference
   scene); for the shadow, Celesta's own fit (below).

- **Offers are declared, not discovered.** `<PluginLayer>` takes `offers`,
  a list of `camera`, `lights`, and `shadow`, which a plugin's component
  sets from its own props (`<Vrm camera="bust">` offers a camera; without
  the prop it offers none). So Celesta knows who supplies what before it
  asks anyone, and asks each member once. A member that declares an offer
  and does not answer with it is an error; an undeclared `camera` or
  `lights` in an answer is ignored, which is what makes a plugin written
  before spaces a plain member.
- A member may have no draws at all: that is how a camera or light track
  from a file joins a space (the MMD plugin's camera component). An offer
  is in the member's own coordinates, and Celesta moves it by the member's
  placement.
- **Telling the members.** In a space, a frame request gains `space`: the
  canvas, and the camera and lights settled so far, in the member's own
  coordinates. A member uses them for what its own logic needs (a gaze at
  the camera, a framing preset's aspect). The members whose offers are
  taken are asked first, in tree order, each told what was settled before
  it; the rest are then told everything. `space` is part of the key of the
  renderer's per-render answer cache.
- **Not told: the placement.** A plugin's physics runs in the member's own
  coordinates: a tilted member's gravity follows its own down, and
  animating `position` does not swing hair. A placement is one frame's
  value, which earlier physics steps could not be given. A model that
  should move with its physics moves through its motion or tracks.
- **The camera's depth range** is used as given. A plugin's framing preset
  inside a space should reach past its own model.

### Shadow

- The space's `shadows` turns the main light's shadow map on and may give
  its size (2048 by default, up to a limit). Members' materials state
  `castShadow` and `receiveShadow`; casters of every member are drawn into
  one map, and every receiver reads it, so members shadow each other.
- A scene used alone has its map when its answer carries a shadow
  projection (with a size), frame by frame.
- The prelude tells a material whether a map exists this frame.
- The projection follows the rule above: the space's prop, else a member's
  offer (a light view-projection matrix, for a plugin that reproduces a
  reference renderer's own shadow projection), else Celesta fits an
  orthographic box around the members' bounds along the main light.
- For the fit, a member's answer may carry its bounds for the frame;
  without them Celesta uses the model's rest bounds moved by the placement,
  which may clip a pose that reaches far.
- Materials read the map as the MMD plugin design's addition 4 describes
  (a filtered visibility, and the raw pair of depths).

## Rendering

- **Target.** One colour and depth target of the space's canvas at the
  layer's density, as a scene layer has today, resolved and converted to the
  layer texture once.
- **Placement.** Celesta multiplies a member's placement into its draws'
  `world` (which the vertex stage applies after skinning) and its sort
  centres. Plugins send what they send today.
- **One queue.** Every member's draws go into one queue: by render queue;
  within the opaque queues by member order, then draw index; within the
  transparent queues by the member's `drawOrder` (lower first, 0 by
  default), then back to front by sort centre across members, ties by
  member order, then draw index. A model that gives all its draws one
  centre therefore stays together and in its own order.
- **Why `drawOrder`.** A model whose materials all blend and write depth
  (every MMD model) is ordered against another as a whole, by its one
  centre. A stage's centre can be nearer the camera than a dancer standing
  on it; drawn second, the stage is then rejected behind the dancer's
  translucent hair. MMD has the same rule and the same control, its model
  draw order: the stage takes `drawOrder={-1}`.
- **Per-member values.** `time` moves from the frame's uniform to the
  member's, since members may run on different clocks. Left to the builder:
  how materials reach it; the in-tree materials are updated with it.
- **The same model twice.** Two members with the same plugin and assets
  share one loaded model today, including the buffers its skinned vertices
  are written to. Drawn in one pass they need those buffers per member.
- **Blend space.** A space blends in `linear` or `encoded` (sRGB-encoded)
  values. A scene model states which its materials return, `colorOutput`,
  and Celesta's entry points convert a material's result when the space
  differs, so a plugin writes one shader. The space's `blendSpace` prop
  decides; without it, the members' common `colorOutput` if they agree,
  else `linear`. A model used alone therefore blends in its own space.
  (This replaces the per-model `blendSpace` of the MMD plugin design's
  addition 5; the rule there for sampling `srgb` textures follows the
  model's `colorOutput`.)
- **Limits.** At most 16 members. The scene buffer budget and the canvas
  texel cap apply to the space as a whole.

## Errors

- A member that fails (its plugin, its model, its content) fails the render
  under its own layer id, exactly as a failing plugin layer does today.
- A space whose camera cannot be settled fails the same way, naming the
  space.
- A member whose plugin waits for approval is absent, as today; what it
  declared to offer falls to the next source in the rule.

## Protocol and API changes

Protocol 1, extended in place: every field is optional on the wire, and a
plugin's serve loop already ignores request fields it does not know.

| Where | Change |
| --- | --- |
| Frame request | `space`: canvas, camera, lights |
| `SceneFrame` | `camera` and `lights` optional; optional `bounds`; optional shadow projection |
| `SceneModel` | may have no draws; `colorOutput` |
| `ContentProvider::frame` | receives the space inputs (a source-breaking change for Rust plugins) |
| `LayerContent` | `Space` |
| `@celesta.studio/react` | `<Scene3D>`; placement props, `drawOrder`, and `offers` on `<PluginLayer>`; the space context |

A plugin that relies on `space` states a `celesta` range that has it.

## The VRM plugin

- `<Vrm>` takes the placement props and reads the context: inside a space
  it sends no canvas, and offers a camera or lights only when its `camera`
  or `lights` prop is given.
- `lookAt="camera"` reads the space's camera when it is given one.
- Its camera presets frame the model for the space's canvas.

## Checks

- **Renderer**, with fake providers: two members hiding each other by
  position; placement moving skinned and unskinned draws; transparent draws
  sorted across members; a one-centre model keeping its order; each
  camera, light, and shadow source and their precedence; a member with no
  draws; the same model twice with different poses; mixed `colorOutput` in
  each blend space; a failing member; the member limit.
- **No change alone:** the existing scene tests and the VRM plugin's
  pictures are identical before and after.
- **React:** the errors for children and props that are not allowed.
- **An example scene** with two VRM members in one space, with screenshots
  in the pull request; the user guide (English and Japanese) and the
  Celesta and VRM Agent Skills cover `<Scene3D>` and the placement props.

## Order of work

1. Protocol and model types: `space`, the optional fields, `Space` content.
2. The renderer: the merged pass, with a lone scene as a space of one and
   no change in its picture; then placement, the shared queue, per-member
   buffers.
3. `<Scene3D>`, the placement props, the context, and settling the camera
   and lights.
4. The VRM plugin; the example, guide, and skills.
5. Shadows and the blend space, which the MMD plugin design's additions 4
   and 5 become.

## Decided

- The component is `Scene3D`.
- `rotation` takes either form: three numbers are degrees about x, y, and
  z, as layers' `rotationX` is; four are a quaternion `x, y, z, w`.
