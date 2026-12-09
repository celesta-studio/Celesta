# MMD plugin and the scene features it needs

Builds on the 3D plugin content design
(`2026-11-03-plugin-3d-content-vrm-design.md`) and its handoff notes
(`docs/handoff/2026-11-03-plugin-scene-content.md`,
`2026-11-03-plugin-scene-materials.md`,
`2026-11-27-plugin-outside-repo-docs.md`) and on the shared 3D space design
(`2026-12-09-shared-3d-space-design.md`), which comes first.

## Intent

A plugin draws MikuMikuDance models (PMX, PMD) driven by existing MMD data
(VMD motions, cameras, and lights; VPD poses), so that:

- an MMD model can stand in a video as a talking character, as a VRM avatar
  does today, and
- existing dance motions play as they do in MMD, physics included, so a music
  video can be made in Celesta.

Both uses need the whole runtime: models are built for MMD's physics (hair
and skirts hang by gravity even in a still pose), so there is no useful
"without physics" first version.

The plugin lives in a repository of its own, like the Inochi2D plugin. What
Celesta lacks for it is added to Celesta only where another format could use
it too; everything that names MMD stays in the plugin.

## Goals

- PMX 2.0 and 2.1 and PMD models; VMD bone, morph, camera, light,
  self-shadow, and IK keyframes; VPD poses.
- Look like MikuMikuDance's own renderer: toon, sphere maps, edges, material
  draw order, self-shadow, and its gamma-space colour.
- Behave like MikuMikuDance at run time: deform layers, append transforms,
  IK, every morph kind that changes the picture, and rigid-body physics.
- Frames are a pure function of the model, the data, and the time, in any
  request order, as for every plugin.
- Checked against many real models of different kinds, not one sample.

## Non-goals

- MikuMikuEffect (`.fx`) effects and suites built on them (ray-mmd,
  AutoLuminous). Post effects such as bloom belong to Celesta's layer
  effects, a separate project.
- PMX 2.1 soft bodies, and point and line drawing. A model that has them
  opens with a `warning` notice and draws without them.
- Ground shadows (the flat shadow MMD projects onto its floor): a layer has
  no floor. In a shared 3D space a stage model receives the shadow map
  instead.
- Accessories (`.x`), and writing or editing any MMD file.
- Drawing in the CPU renderer or `@celesta/web`, as for all scene content.
- Bit-identical physics across machines. The same machine and build must
  reproduce a frame exactly; different operating systems may differ in the
  last bits.

## Anti-goals

- Celesta's crates learning an MMD concept (toon, sphere, SDEF, PMX flags).
- A plugin that only looks right with the one model it was developed on.
- Shipping or committing third-party models, motions, or textures whose
  terms do not allow it.

## Approaches

### Where each missing piece goes

The test, from the mesh blend design: Celesta stays generic, so a feature
goes into Celesta only if a consumer other than MMD would use it.

| Need | Decision | Why |
| --- | --- | --- |
| Additional UVs, per-vertex edge scale | Celesta: custom vertex attributes | glTF has `TEXCOORD_1` and `COLOR_0` |
| UV morphs | Celesta: morph targets for `uv0` and custom attributes | glTF morph targets may carry `TEXCOORD` |
| SDEF and QDEF skinning | Celesta: a deformer written in WGSL by the plugin | chosen over drawing SDEF as BDEF2; the same idea as custom materials, and dual-quaternion skinning is a general technique |
| Standing in one space with other models (a stage, other dancers, a VRM avatar) | Celesta: the shared 3D space, a design of its own | every 3D plugin needs it |
| Self-shadow | Celesta: a shadow map for the main light, offered to materials | already phase 5 of the 3D content design |
| Gamma-space shading and blending | Celesta: a model states that its materials return encoded colour, and a space may blend in it | Unity gamma-space projects, and any format authored for a gamma pipeline |
| Edges drawn after every surface | Celesta: a material chooses its cull face, so outlines can be draws of the plugin's own | a general render state; `doubleSided` is a special case of it |
| Toon, sphere, edge colour and width, material morphs | Plugin: its WGSL material and per-frame `params` | names MMD |
| Material draw order | Plugin: every material `blend` with `depthWrite`, one shared `center` | `draw_queue` already breaks ties by draw index |
| BMP, TGA, DDS, `.sph`, `.spa` textures | Plugin: decoded and cached, sent by path | it must resolve MMD's paths itself anyway (Shift_JIS, backslashes, case) |
| IK, append, physics, VMD evaluation | Plugin | names MMD |

### Physics engine

| | Bullet, vendored, through a C API | Rapier | A Rust port of the Bullet subset |
| --- | --- | --- | --- |
| Behaves like MMD | Yes: MMD and every compatible player use Bullet, and models are tuned to it | No: springs, limits, and damping are computed differently | Only after long differential testing |
| Exact resume from a checkpoint | Not by saving state (contact history and pair order are internal); by making every checkpoint a cache reset in every run | Likely | Trivial |
| Build | A C++ compiler on three targets | Rust only | Rust only |
| Effort | Low to medium | Medium, then open-ended tuning | High (about 28,000 lines of source to port from) |

**Chosen: Bullet, vendored.** Existing dance motions have to behave. The
Rust port stays an option should bit-identity across machines ever be
required.

### Depending on unreleased Celesta

The plugin's features need Celesta changes that are not released when the
plugin is written. Rather than releasing the plugin in stages, it depends on
`celesta-plugin` by git revision (and builds its JS module against the same
pinned checkout, as the Inochi2D plugin already does) until a Celesta
release contains them, then moves to the crates.io version. The registry
publishes only once that release is out, since the manifest's `celesta`
range must name a released version.

## Celesta additions

Each is independent of the others and of MMD, lands as its own pull request
with renderer tests against a fake provider, and extends protocol 1 in
place. A plugin that uses one states a `celesta` range that has it, because
an older host ignores unknown fields.

### 1. Custom vertex attributes

- A geometry may carry up to six extra static streams, each `vec4f` per
  vertex, with no meaning to Celesta. (Six, not the eight first written
  here: each is a vertex buffer of its own, beside the two Celesta draws
  with, of WebGPU's default eight. A format with more packs two `vec2`
  into one stream.)
- A material reads them in both stages: the prelude's `Vertex` and
  `Fragment` gain `attributes` (interpolated for fragments). The outline
  hooks read them too, which is how a per-vertex outline scale arrives.
- They are ordinary vertex buffers, like `uv0`, outside the skinning pass.
  A shader states how many it reads; a geometry drawn with it must have at
  least that many.

### 2. Morph targets for UVs and attributes

- A morph target may carry deltas for `uv0` and for each custom attribute,
  beside positions and normals.
- The skinning pass already binds eight storage buffers, WebGPU's default
  limit, so these morphs run in a pass of their own, only for geometries
  that have such targets. Left to the builder: one pass or one per stream.

### 3. Deformers

- A model may bring `deformers`: WGSL that replaces the built-in four-joint
  linear blend for the geometries that name one. It defines
  `fn deform(vertex: DeformVertex) -> Deformed`, given the morphed position,
  normal, and tangent, the vertex's joints and weights, the skin's matrices,
  and up to four per-vertex `vec4f` deformer streams of the geometry's own
  (SDEF's C, R0, and R1 here), and returns the skinned position, normal, and
  tangent.
- Checked and limited as materials are (naga before any pipeline, no
  resources or entry points of its own, a size limit, a count limit per
  model), with errors naming the deformer and the line.
- The extra streams have to fit the storage-buffer limit: packed with the
  joints and weights, or a higher limit requested where the adapter has it.
  Left to the builder, with one rule: it must run on lavapipe and WARP.

### 4. Main-light shadows

Who turns the map on, whose projection it uses, and how members of one
space shadow each other are the shared 3D space design's. What a material
sees is this:

- A material states `castShadow` and `receiveShadow`. Celesta draws the
  casters' depth from the main light into the map, after skinning, before
  the colour pass.
- A plugin may offer the projection as a light view-projection matrix. A
  matrix, not a box, so it can reproduce a reference renderer's own
  projection (MMD's is not a plain orthographic box, and its shadow
  constants assume its depth scale).
- The prelude gives a receiving material whether a map exists this frame,
  a filtered visibility, and the raw pair of depths (the receiver's and the
  map's), since MMD's formula works on their difference. A material that
  does not receive pays nothing.

### 5. Encoded colour output

Which space a target blends in is the shared 3D space design's: a model
states its materials' `colorOutput`, `linear` (today's behaviour, the
default) or `encoded`, and a space blends in one of the two, converting
what differs. What it means for a model:

- With `colorOutput: encoded`, materials return sRGB-encoded colour, and an
  `srgb` texture is sampled without decoding, keeping what Celesta does for
  colour textures (alpha-weighted mipmaps, filled transparent texels). A
  plugin does not mark colour textures `linear` to get their bytes, which
  would lose that.
- In a space that blends encoded values (an MMD model alone, or a space of
  MMD models), half-transparent MMD materials (blush, lenses, hair over a
  face) blend as they do in MMD. In a `linear` space, shared with models
  made for linear blending, those pixels differ slightly from MMD; opaque
  ones do not.

### 6. A material's cull face

- A material states `cull`: `back`, `front`, or `none`, replacing
  `doubleSided` (which stays readable as `back` or `none`).
- With `front` and the `material_vertex` hook, a plugin can draw outlines as
  draws of its own, placed where it wants them in the order, rather than
  right after each surface as the outline pass does.

### Not added

- Sparse morph storage. PMX vertex morphs are sparse and models carry many,
  but the 128 MiB limit is per geometry, and the plugin splits geometry by
  material and keeps, per geometry, only the targets that touch it. If the
  model survey finds a model past the limit, this becomes a sixth addition.
- Additive blend modes, point and spot lights: MMD's renderer needs neither.

## The plugin

### Repository

Laid out as the Inochi2D plugin is: one Rust package with an empty
`[workspace]`, the component in `js/`, `plugin.json`, a pinned Celesta
checkout for the build script and JS module, CI on Linux, macOS, and
Windows, and a release workflow that publishes through the registry's
Trusted Publishing. It also ships an Agent Skill for the component, as the
VRM plugin does.

Licence: MIT OR Apache-2.0 for the plugin; Bullet's zlib licence (with the
altered-source notice for the patch below); MIT notices for code ported from
babylon-mmd and saba.

### Loading

- PMX 2.0/2.1 (UTF-16LE or UTF-8) and PMD (Shift_JIS), parsed by the
  plugin's own reader; the existing Rust parsers are unmaintained and the
  formats are small. PMD is converted to the PMX model on load (knee limits
  by bone name, its toon list, its combined texture and sphere names), so
  everything after loading knows one model.
- VMD names are matched in Shift_JIS bytes truncated to the field's length,
  since long names are cut mid-character in the file.
- Space: MMD's is left-handed with units of about 8 cm. The runtime and
  physics work in MMD's space and units (gravity and every model's tuning
  assume them); the plugin converts to Celesta's right-handed metres when it
  writes a frame.
- Textures are resolved beside the model (backslashes, case-insensitively,
  Shift_JIS names), decoded by the plugin (BMP, TGA, DDS, PNG, JPEG; `.sph`
  and `.spa` are BMP), and passed by path from a content-addressed cache, as
  the VRM plugin's are. They stay `srgb`; the model's `colorOutput: encoded`
  brings their bytes to the shader undecoded.
- Geometry is split per material. BDEF1/2/4 map to Celesta's built-in
  skinning; a geometry with SDEF or QDEF vertices names the plugin's
  deformer.

### Material

One WGSL material, in gamma space (`colorOutput: encoded`), following
MikuMikuEffect's `full.fx`, which reproduces MMD's built-in shader:

```text
base   = saturate(diffuse.rgb × lightColor + ambient)
color  = base × tex            (texture tint from material morphs)
color  = color × sphere  or  color + sphere     (by sphere mode)
color  = color × toon(v = ½ − ½ · dot(N, L))   (clamped addressing)
color += pow(max(0, dot(N, H)), power) × specular × lightColor   (power > 0)
alpha  = diffuse.a × tex.a
```

- Sphere UV is the view-space normal's xy; sub-texture mode samples with
  additional UV 1.
- Material morphs (multiply and add, including the texture, sphere, and
  toon tints) are accumulated by the plugin into each frame's `params`.
- With self-shadow on, the shadowed path replaces the toon lookup, as
  `full.fx` does: `lerp(shadowColor, color, min(saturate(dot(N, L) × 3),
  comp))`, with `comp` from the depth difference and the VMD's mode and
  distance.
- Edge: draws of the plugin's own after every surface, in material order,
  with `cull: front` and a clip-space offset along the projected normal, in
  the edge colour. MMD and saba are understood to draw all edges after all
  materials, so an edge behind a later translucent material is hidden by
  its depth; Celesta's outline pass, drawn right after each surface, would
  show it through. This order is not verified yet: saba's draw loop and the
  reference renders decide it. If MMD turns out to draw each edge with its
  material, the plugin uses the outline pass and addition 6 is dropped.
- Edge width: the material's edge size × the vertex's edge scale × the
  component's `edgeScale`, as a share of the canvas's height, so it scales
  with the output's resolution. The share that equals MMD's edge size 1 is
  calibrated once against a reference render at a stated viewport height.
- Order and blending: every material is `blend` with `depthWrite`, and every
  draw is given one shared `center`, so draws go in file order, which
  authors rely on. Culling follows the no-cull flag.
- Light: one directional light, MMD's default (154/255 grey, direction
  (−0.5, −1, 0.5) in MMD's space) unless a VMD or a prop gives another. The
  ambient (SH) and additional lights are not read; MMD has neither.
- Shared toons `toon01`–`toon10` are needed by most models; see
  Decided.

### Per step and per frame

Following saba and babylon-mmd:

1. VMD and tracks → local bone transforms, morph weights, IK on/off.
2. Morphs: group morphs expand; bone morphs add to their bones; vertex, UV,
   and material morphs accumulate.
3. Bones not flagged "after physics", ordered by deform layer then index:
   local transform, append, IK (CCD with the per-iteration limit, the
   single-axis solver for limited links, other limits by Euler clamp).
4. Physics step: kinematic bodies follow their bones; the world steps;
   dynamic bodies write their bones (rotation only for the bone-aligned
   mode).
5. Bones flagged "after physics", as step 3.

Steps 1–5 run once per physics step from 0 s, reading the motion at the
step's time. A frame, as in the VRM plugin, is posed again at its own time
(steps 1–3 and 5), with the bones physics drives taken from the last whole
step at or before it, so the body moves smoothly at any frame rate while
the physics keeps its fixed step. The camera and light are read at the
frame's time.

A bone physics drives is carried from the step to the frame's pose as its
transform relative to its parent, not in world space, so hair stays attached
to a head that has moved since the step.

What the steps see follows the VRM plugin: the motions and `tracks`, which
are keyframe animations sent whole and so readable at any step's time (a
head nod through `tracks` swings the hair), and a VMD's morph keys. Values
from `morphs`, `mouth`, and `blink` are known for the requested frame only,
so the steps do not see them: a bone morph set through `morphs` moves its
bone in the frame but does not swing the hair.

Several motions layer: entries that overlap in time combine, as MMD users combine a body, a face, and
a lip-sync VMD, a later entry replacing the bones and morphs it has keys for
and leaving the rest; each entry takes `from`, `loop`, and `fadeIn` as the
VRM component's do, the fade applying to the bones and morphs it replaces.

### Physics

- Bullet 3.25, vendored and compiled by `cc` with the plugin's own C API,
  set up as the compatible players set it up: `btGeneric6DofSpringConstraint`
  (and PMX 2.1's other joint kinds) with the frame offset off and
  babylon-mmd's one-line 6DOF correction, stop ERP 0.475, additional damping
  on, deactivation off, gravity −98 in MMD units, PMX groups and masks.
- For reproducibility: one fixed step per call, the scalar row solver (no
  SIMD or run-time FMA path), deterministic overlapping pairs, and
  floating-point contraction off.
- Checkpoints as in the VRM plugin (a cursor and a checkpoint every 30
  steps per performance, keyed by a hash of what the steps read, a memory
  ceiling, a work budget, refusals that depend only on the model, data, and
  time). The difference: Bullet's contact cache and pair order cannot be
  saved exactly, so every checkpoint boundary clears them, in a run that
  never stops as well. A resumed run and an uninterrupted run are then the
  same computation. Joints carry no history in Bullet, and MMD physics is
  mostly joints, so the cost to the picture should be small; spike 2
  measures it.
- The bodies start at the pose of 0 s, at rest, and the physics then runs a
  pre-roll holding that pose (two seconds of steps by default, `preroll` to
  change it or turn it off), so a video does not open with hair and skirts
  dropping into place. The pre-roll's steps count toward the work budget and
  its length is part of the performance's key. The VMD's per-key physics
  toggle makes a body kinematic while it is off.
- `physics={false}` leaves dynamic bodies following their bones.

### Spikes, before the physics is planned in detail

MMD is closed, and compatible players disagree on the step (1/60, 1/65,
1/120). These decide it:

1. **Exact resume.** 3,000 steps uninterrupted against the same run resumed
   from checkpoints, compared bit for bit, in one process and across
   restarts.
2. **The look.** A long-hair and a skirt model with boundary resets every 30
   steps against none, and a 1/60 against a 1/120 step, side by side with
   a compatible player's output of the same motion, and MikuMikuDance's own
   where they disagree (see Decided).
3. **Cost.** Milliseconds per step on the three targets, for the work
   budget.

The spikes come before any other plugin work, since they decide its largest
branch. Spike 1 passes on bit equality. Spike 2 is judged by the maintainer
from the side-by-side clips: it fails if the resets can be seen at normal
playback. If either fails, the fallback is the Rust port of the Bullet
subset, and the design returns here.

### The `<Mmd>` component

A sketch; the plan settles the names.

```tsx
<Mmd
  src="./model.pmx"
  motions={[{ src: './dance.vmd' }, { src: './wave.vmd', from: 600 }]}
  pose="./stand.vpd"
  morphs={{ 'まばたき': 0.3 }}
  mouth={vowelTrack}            // あ/い/う/え/お morphs, e.g. from VOICEVOX lip sync
  blink="auto"                  // seeded, deterministic
  tracks={{ '頭': { rotation: … } }}
  camera="./camera.vmd"         // or a preset, or explicit
  light="./light.vmd"           // or explicit; MMD's default otherwise
  selfShadow
  edgeScale={1}
  physics
/>
```

- `plugin.json` offers it in the Add menu with `src: "model"` and the
  extensions `pmx` and `pmd`.
- A talking character needs no motion: a pose, `mouth`, `blink`, and
  `tracks` over physics at rest.
- Used alone, `<Mmd>` is a layer with its own camera, light, and shadow,
  as `<Vrm>` is.

In a shared 3D space (the shared 3D space design), `<Mmd>` is a member: it
takes the placement props and `drawOrder`, and offers a camera, light, or
shadow projection only when its `camera`, `light`, or `selfShadow` prop is
given. A VMD camera or light belongs to no model, so the plugin also has a
member with no draws:

```tsx
<Scene3D width={1920} height={1080} shadows>
  <MmdCamera src="./camera.vmd" light="./light.vmd" />
  <Mmd src="./stage.pmx" drawOrder={-1} />
  <Mmd src="./dancer.pmx" motions={[{ src: './dance.vmd' }]} />
  <Vrm src="./avatar.vrm" position={[1, 0, 0]} />
</Scene3D>
```

- `<MmdCamera>` offers the camera, the light, and, from the VMD's
  self-shadow keys, the shadow projection, converted to Celesta's space.
- MMD's model draw order is the space's `drawOrder`: every MMD material
  blends and writes depth, so a stage has to be drawn before a dancer who
  stands on it.
- The space blends encoded values when all its members are MMD models, so
  a stage and dancers look as they do in MMD. With a VRM avatar in the
  space it blends linear values unless the space says otherwise.

### Usage terms

MMD models have no machine-readable terms; they are in a readme beside the
model, sometimes repeated in the model's comment. On open the plugin sends
the model's name and comment as an `info` notice, with a line that the terms
are in the files that came with the model. It parses and refuses nothing.

## Checks

- **Celesta:** each addition's renderer tests with a fake provider and small
  test materials and deformers, on lavapipe in CI.
- **Plugin, in CI:** models and motions built by the tests themselves
  (parsers, name matching, IK and append against hand-worked cases, each
  shader term on a lit square, frames requested out of order and after a
  restart equal frames in order).
- **Model survey, local:** a set of downloaded models chosen to differ:
  PMD and PMX; shared and own toons; each sphere mode; SDEF; material, UV,
  and bone morphs; heavy physics; models from different authoring tools and
  eras. Before a model is downloaded its terms are read; a model whose terms
  forbid this use (AI use, use outside MMD) is not downloaded. Nothing
  downloaded is committed: a manifest lists each model's source and what it
  covers, and the files stay in a git-ignored folder. Each is rendered in a
  rest pose and under a dance motion and looked at; differences from
  reference renders are recorded in the plugin's docs.

## Order of work

1. The shared 3D space, then Celesta additions 1–6, each on its own, in any
   order (4 and 5 are its last step).
2. The plugin, against a pinned Celesta revision: the physics spikes first;
   then parsers; skeleton, append, IK, and morphs; the material and edges;
   physics; VMD camera, light, and self-shadow; the component, docs, and
   skill; the model survey.
3. After the Celesta release: move to the crates.io version and publish.

Step 2 can start on today's Celesta (parsers, skeleton, a first material)
while step 1 is in review.

## Decided

- **Reference renders.** Compatible players (saba, babylon-mmd) first,
  side by side with the plugin, since they run anywhere. MikuMikuDance
  itself runs on Windows only; where the players disagree or a spike needs
  the real thing, it is rendered on a Windows machine the maintainer
  provides.
- **Shared toon textures.** `toon01`–`toon10` are part of MikuMikuDance's
  distribution (eleven 32×32 images with `toon0`: nine are flat white or
  white over one flat colour, and `toon05` and `toon06` are painted
  gradients). The plugin ships the original pixels, as saba, MMDAgent-EX,
  Blender's mmd_tools, nanoem, three.js, and babylon-mmd all do. The
  readme that could be read (v5.24) neither grants nor forbids
  redistribution; the plugin's notices name their origin.
- **Id and home.** The id is `celesta-studio.mmd`, in
  `celesta-studio/celesta-plugin-mmd`. The maintainer sets up the
  registry's side before the first release.
