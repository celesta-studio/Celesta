# Shared 3D Space Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Several plugin scenes, from any plugins, are drawn into one colour and depth target with one camera and one set of lights, each placed by coordinates, through a `<Scene3D>` layer.

**Architecture:** A new `LayerContent::Space` holds the canvas, an optional camera and lights, and typed members. The GPU renderer asks each member's plugin for its frame (telling it the settled camera and lights through a new `space` request field), then draws every member's draws in one skinning pass and one render pass. A scene layer used alone goes through the same draw path as a space of one member, with today's requests and pictures.

**Tech Stack:** Rust (`celesta-plugin`, `celesta-plugin-host`, `celesta-composition`, `celesta-gpu-renderer`, wgpu, WGSL), TypeScript (`@celesta.studio/react`, the VRM plugin's JS), Vitest, `cargo test`.

**Spec:** `docs/superpowers/specs/2026-12-09-shared-3d-space-design.md`, all five steps of its order of work. Layer 5 (the blend space and shadows) also implements additions 4 and 5 of `docs/superpowers/specs/2026-12-09-mmd-plugin-design.md`; that design's other additions and the plugin itself are later plans.

## Global Constraints

- Protocol stays version 1, extended in place: every new field is optional on the wire.
- A scene layer outside `<Scene3D>` sends the requests it sends today (no `space` field) and draws the same pixels. The existing scene tests and VRM pictures are the regression check.
- At most 16 members in a space (`MAX_SPACE_MEMBERS`).
- Member `scale` is one number (uniform).
- A failing member fails the render under the member's own layer id.
- Tests: Rust in Rust (`cargo test`); JS in TypeScript with Vitest, importing `../src`.
- No Celesta crate learns a plugin's or a format's name.
- Rendering pull requests attach before/after screenshots of the same scene.
- User guide changes go to both `packages/website/content/en/` and `packages/website/content/ja/`, and to `skills/celesta/` and `plugins/vrm/skills/celesta-vrm/`.
- Stacked pull requests through `gh stack`, one per layer below; never amend, never `git rebase` by hand.

## Layers (one pull request each)

1. **Types:** Tasks 1–3.
2. **Renderer:** Tasks 4–8.
3. **React:** Tasks 9–10.
4. **VRM plugin, example, docs:** Tasks 11–12.
5. **Blend space and shadows:** Tasks 13–16.

## Review Focus

- **Two members of the same model with different `data`** (two copies of one avatar in different poses): each must show its own pose. Pinned in Task 7.
- **A member whose plugin was written before spaces** (ignores `space`, always answers with a camera and lights, declares no offers): draws correctly with the space's camera; its camera is ignored. Pinned in Task 7.
- **A space inside a perspective plane** (a `<Scene3D>` with `rotationY` and `perspective`): the measuring pass must not ask any plugin, and the drawing pass asks each member once. Pinned in Task 7.
- **A member placed with a negative or zero `scale`, or a non-finite position:** refused with an error naming the member, not a panic or a flipped model. Pinned in Tasks 3 and 9.
- **A space whose every member is absent this frame** (all outside their sequences): draws a transparent layer of the space's size; no camera error. Pinned in Task 7.

---

### Task 1: Space inputs and optional camera and lights in `celesta-plugin`

**Files:**
- Modify: `crates/plugin/src/scene.rs` (types, near `SceneFrame` at 422)
- Modify: `crates/plugin/src/provider.rs` (`ContentProvider::frame`, 114)
- Modify: `crates/plugin/src/protocol.rs` (`content_answer` at 1281; the scene frame's encoding and decoding; its tests)
- Modify: every `impl ContentProvider`: `crates/gpu-renderer/src/tests/{scene,plugin,plugin_mesh}.rs`, `crates/plugin-host/src/host.rs`, `examples/plugins/{turntable,flag}/src/lib.rs`, `plugins/vrm/src/provider.rs`

**Interfaces:**
- Produces:

```rust
// crates/plugin/src/scene.rs
pub const MAX_SPACE_MEMBERS: usize = 16;

/// What a member of a shared 3D space is told with a frame request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInputs {
    /// The space's canvas in pixels.
    pub canvas: [f32; 2],
    /// The space's camera in the member's own coordinates, once settled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<Camera>,
    /// The space's lights in the member's own coordinates, once settled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lights: Option<Lights>,
}

pub struct SceneFrame {
    pub canvas: Option<[f32; 2]>,
    pub camera: Option<Camera>,   // was Camera
    pub lights: Option<Lights>,   // was Lights
    // time, draws, skins unchanged
}

// crates/plugin/src/provider.rs
fn frame(
    &mut self,
    model: ModelId,
    time: f64,
    data: &serde_json::Value,
    space: Option<&SpaceInputs>,
) -> Result<ContentFrame, PluginError>;
```

- [ ] **Step 1: Write the failing tests** in `crates/plugin/src/protocol.rs`'s test module:

```rust
#[test]
fn a_frame_request_carries_the_space() {
    // A provider that records `space`; serve one frame request whose header
    // has "space": {"canvas":[1920,1080],"camera":{…perspective…}}.
    // assert_eq!(recorded, Some(SpaceInputs { canvas: [1920.0, 1080.0], camera: Some(camera), lights: None }));
}

#[test]
fn a_frame_request_without_space_gives_none() { /* recorded == None */ }

#[test]
fn a_scene_frame_without_camera_or_lights_round_trips() {
    // encode then decode a SceneFrame { camera: None, lights: None, .. }; assert equal.
}

#[test]
fn a_scene_frame_with_camera_and_lights_encodes_as_before() {
    // The bytes of a frame with Some(camera), Some(lights) equal the bytes
    // the encoder produced before this change (keep one fixture from the
    // existing round-trip test).
}
```

- [ ] **Step 2: Run** `cargo test -p celesta-plugin a_frame_request a_scene_frame` — expected: does not compile (`SpaceInputs` missing).
- [ ] **Step 3: Implement.** Add the types; make the frame's `camera` and `lights` keys optional in the encoder and decoder (absent key ⇔ `None`); in `content_answer`, read `request.header["space"]` (absent or null ⇒ `None`; present and malformed ⇒ `error_message("invalid space: …")`) and pass it on. Update every `impl ContentProvider` to the new signature; each existing provider ignores `space` and wraps its camera and lights in `Some`. The host's provider in `crates/plugin-host/src/host.rs` adds `"space"` to the frame request's header only when it is `Some`.
- [ ] **Step 4: Run** `cargo test -p celesta-plugin -p celesta-plugin-host` — expected: pass. Then `cargo check --workspace` and `cargo check --manifest-path plugins/Cargo.toml -p celesta-plugin-vrm` — expected: errors only where `frame.camera`/`frame.lights` are read in `crates/gpu-renderer`; make those compile by requiring both (`InvalidPluginContent`: `"a scene used alone needs a camera"`; lights `None` ⇒ `Lights::default()`), which stays the rule for a scene used alone (Task 7).
- [ ] **Step 5: Commit** `feat(plugin): space inputs and optional camera and lights in scene frames`.

### Task 2: A model with no draws

**Files:**
- Modify: `crates/gpu-renderer/src/scene.rs` (`invalid_scene`, 1586; `LoadedScene::load`, 2277)
- Test: `crates/gpu-renderer/src/tests/scene.rs`

**Interfaces:**
- Produces: a `SceneModel` whose `geometries`, `materials`, and `draws` are all empty is valid and loads.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn a_scene_with_no_draws_is_valid_and_draws_nothing() {
    // Scenes whose model has canvas [64, 64] and no geometries, materials or
    // draws, and whose frame has a camera and no draws.
    // let frame = render_scenes(scenes).unwrap();
    // every pixel is the background's.
}
```

- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer a_scene_with_no_draws` — expected: fail (refused as invalid, or a zero-sized buffer panic). If it already passes, keep the test and skip Step 3.
- [ ] **Step 3: Implement:** let `invalid_scene` accept the empty model; make `load` create no zero-sized buffers.
- [ ] **Step 4: Run** the same command — expected: pass.
- [ ] **Step 5: Commit** `feat(gpu-renderer): accept a scene model with no draws`.

### Task 3: `LayerContent::Space` in `celesta-composition`

**Files:**
- Modify: `crates/composition/src/model.rs` (`LayerContent`, beside `Plugin` at 609; its validation in `Deserialize`, 634)
- Modify: each site that handles `LayerContent::Plugin` (found with `grep -rn "LayerContent::Plugin" crates --include='*.rs'`):
  - `crates/renderer/src/layer.rs:322`: refuse `Space` with the same `UnsupportedPlugin` error.
  - `crates/exporter/src/project.rs:109` (`absolutize_layer_content`): absolutize every member's assets. Without this a member's file is not found at render.
  - `crates/exporter/src/quality/scene.rs:623`: `Space` joins `Plugin` in that arm.
  - `crates/gpu-renderer/src/prepare.rs:1071`: a temporary `UnsupportedContent { content: "space" }` arm that Task 7 replaces.
- Check: the layer walkers that never name `Plugin` and so have wildcard or `if let` arms the compiler will not report: `crates/editor-core/src/document.rs`, `crates/react-bridge/src/animated_images.rs`, `crates/react-bridge/src/props_edit.rs`, `crates/editor/src/source.rs`, `crates/evaluator/src/lib.rs`. Read each `match`/`if let` on `LayerContent`; where the walk recurses into `Group` to reach layers by id or by asset, decide whether members must be reached too, and say what you decided in the commit message.
- Regenerate: `packages/react/src/generated/` with `cargo test -p celesta-project -p celesta-composition --features codegen`
- `packages/web`: it has no branch for `plugin` content (`packages/web/src/scene-canvas.ts`, the chain at 912 draws nothing for it); `space` falls through the same way. No change unless the generated type makes a `switch` there non-exhaustive.

**Interfaces:**
- Produces (serde `camelCase`, `type`-tagged enums as the file's others are):

```rust
LayerContent::Space {
    canvas: [f32; 2],
    camera: Option<SpaceCamera>,
    lights: Option<SpaceLights>,
    members: Vec<SpaceMember>,
}

pub struct SpaceCamera {
    pub position: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],                 // default [0, 1, 0]
    pub projection: SpaceProjection,
}
pub enum SpaceProjection {
    Perspective { fov: f32, near: f32, far: f32 },     // fov: vertical, degrees
    Orthographic { height: f32, near: f32, far: f32 }, // height: metres
}
pub struct SpaceLights {
    pub directional: Vec<SpaceLight>, // linear colour
    pub ambient: [f32; 3],            // flat, linear; default black
}
pub struct SpaceLight { pub direction: [f32; 3], pub color: [f32; 3], pub intensity: f32 }

pub struct SpaceMember {
    pub id: String,                   // the member's layer id
    pub content: SpaceMemberContent,
    pub position: [f32; 3],           // default [0, 0, 0], metres
    pub rotation: [f32; 4],           // quaternion x, y, z, w; default [0, 0, 0, 1]
    pub scale: f32,                   // default 1
    pub draw_order: i32,              // default 0
    pub offers: Vec<SpaceOffer>,      // default empty
}
pub enum SpaceMemberContent {
    Plugin { plugin: String, assets: BTreeMap<String, ResolvedAsset>, time: f64, data: Value },
}
pub enum SpaceOffer { Camera, Lights }
```

- [ ] **Step 1: Write the failing tests** in `model.rs`'s test module:

```rust
#[test]
fn a_space_round_trips_with_defaults() {
    // {"type":"space","canvas":[1920,1080],"members":[{"id":"a","content":{"type":"plugin","plugin":"p","time":0}}]}
    // parses; the member has position [0,0,0], rotation [0,0,0,1], scale 1, draw_order 0, no offers;
    // serialising it again leaves the defaults out.
}

#[test]
fn a_space_refuses_what_cannot_be_drawn() {
    // Each is a deserialisation error naming the member id or "canvas":
    // 17 members; scale 0; scale -1; scale NaN; a non-finite position;
    // a zero-length rotation; a canvas side below 1; two members with one id.
}
```

and in `crates/exporter/src/project.rs`'s tests:

```rust
#[test]
fn a_space_members_assets_are_made_absolute() {
    // A Space with one member whose assets are {"model": relative "a.vrm"}:
    // after absolutize_layer_content(&mut content, Path::new("/root")) the
    // member's asset is "/root/a.vrm".
}
```

- [ ] **Step 2: Run** `cargo test -p celesta-composition a_space` — expected: does not compile.
- [ ] **Step 3: Implement** the types and the checks (in the same place `instance_column_error` is called from). The member limit is the literal 16 here: `celesta-composition` does not depend on `celesta-plugin`.
- [ ] **Step 4: Run** `cargo test -p celesta-composition`, the codegen command, then `cargo check --workspace` and fix each non-exhaustive match as listed under Files — expected: pass, clean check, generated TypeScript has `SpaceMember`.
- [ ] **Step 5: Commit** `feat(composition): space layer content`.

### Task 4: Placement and settling, as pure functions

**Files:**
- Create: `crates/gpu-renderer/src/space.rs` (and `mod space;` in `lib.rs`)

**Interfaces:**
- Consumes: Task 1's `SpaceInputs`, `Camera`, `Lights`; Task 3's `SpaceCamera`, `SpaceLights`, `SpaceMember`, `SpaceOffer`.
- Produces:

```rust
/// position, rotation (x, y, z, w), uniform scale → column-major matrix T·R·S.
pub(crate) fn placement(position: [f32; 3], rotation: [f32; 4], scale: f32) -> [f32; 16];
/// A camera given in a member's coordinates, in the space's: view × placement⁻¹.
pub(crate) fn camera_to_space(camera: &Camera, placement: &[f32; 16]) -> Camera;
/// The space's camera in a member's coordinates: view × placement.
pub(crate) fn camera_to_member(camera: &Camera, placement: &[f32; 16]) -> Camera;
/// Directions turned by the placement's rotation. The ambient is kept whole
/// when the rotation is the identity; otherwise only its flat term
/// (`ambient[3]`) is kept and the other eight are zero.
pub(crate) fn lights_to_space(lights: &Lights, rotation: [f32; 4]) -> Lights;
pub(crate) fn lights_to_member(lights: &Lights, rotation: [f32; 4]) -> Lights;
pub(crate) fn camera_of(camera: &SpaceCamera) -> Result<Camera, String>; // look-at, right-handed, −Z forward
pub(crate) fn lights_of(lights: &SpaceLights) -> Lights;                 // ambient → ambient[3]
/// The lights of a space that names none and is offered none.
pub(crate) fn default_lights() -> Lights;

pub(crate) enum Source { Space, Member(usize), Default }
pub(crate) struct Sources { pub camera: Option<Source>, pub lights: Source }
/// Who supplies the camera and lights (the space's prop, else the first
/// member in order declaring the offer, else the default; no camera source
/// is `None`), and the order to ask members in: the member whose camera is
/// taken, then the member whose lights are taken (if another), then the
/// rest in member order. So only the camera's supplier is ever asked
/// without a camera.
pub(crate) fn sources(has_camera: bool, has_lights: bool, members: &[SpaceMember]) -> (Sources, Vec<usize>);
```

`default_lights()` is the VRM plugin's reference scene, copied (not imported): one directional light, direction `[-0.3213938, -0.7660444, -0.5566704]`, intensity 1, colour sRGB (255, 244, 214) in linear; ambient `[3]` sRGB (54, 58, 66) in linear (`plugins/vrm/src/camera.rs:101-130` has the linear values).

- [ ] **Step 1: Write the failing tests** in `space.rs`:

```rust
#[test] fn placement_composes_translation_rotation_scale() {
    // placement([1,2,3], quarter turn about +Y, 2) applied to (1,0,0) gives (1, 2, 1) (within 1e-6).
}
#[test] fn a_camera_goes_to_the_space_and_back() {
    // camera_to_member(&camera_to_space(&c, &p), &p) == c within 1e-5.
}
#[test] fn a_member_camera_moves_with_its_member() {
    // A camera at the member's origin looking down −Z, member placed at [5,0,0]:
    // in the space its eye (camera_position of the view) is [5,0,0].
}
#[test] fn lights_turn_with_the_member_and_keep_only_flat_ambient_when_turned() {
    // direction [0,0,-1] under a quarter turn about +Y becomes [-1,0,0];
    // ambient[0] = [1,1,1] is zeroed, ambient[3] kept. With the identity
    // rotation, ambient is unchanged.
}
#[test] fn the_space_prop_outranks_offers_and_the_first_offer_wins() {
    // members: 0 offers nothing, 1 offers camera, 2 offers camera and lights.
    // sources(false, false, ..) == (camera Member(1), lights Member(2)), order [1, 2, 0].
    // sources(true, false, ..)  == (camera Space,     lights Member(2)), order [2, 0, 1].
    // members: 0 offers lights, 1 offers camera: order [1, 0] (the camera's supplier first).
    // sources(false, true, &[no offers]) == (camera None, lights Space), order [0].
    // sources(true, false, &[no offers]).lights == Default.
}
#[test] fn a_space_camera_looks_at_its_target() {
    // camera_of({ position [0,1,5], target [0,1,0], up [0,1,0], Perspective{fov 30, near 0.01, far 100} }):
    // yfov == 30°.to_radians(); the view takes [0,1,0] to [0,0,-5].
    // position == target, fov outside (0,180), near <= 0 or near >= far: Err.
}
```

- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer space::` — expected: does not compile.
- [ ] **Step 3: Implement** with the crate's existing `multiply` and `f64` intermediates; no new dependency.
- [ ] **Step 4: Run** the same command — expected: pass.
- [ ] **Step 5: Commit** `feat(gpu-renderer): placement and camera and light settling for spaces`.

### Task 5: Draw several members in one pass

**Files:**
- Modify: `crates/gpu-renderer/src/scene.rs` (`scene_texture` at 2899, `draw_queue` at 2770, `frame_uniform` at 2714, `draw_uniform` at 2846, `DrawUniform` at 760, `FrameUniform` at 734)
- Modify: `crates/gpu-renderer/src/scene_material_prelude.wgsl` (`Frame`, `Draw`)
- Modify: `crates/gpu-renderer/src/mesh.rs` (the one call of `scene_texture`, near 1996)
- Test: `crates/gpu-renderer/src/scene.rs`'s test module (queue order, uniforms)

**Interfaces:**
- Produces:

```rust
/// One member's part of a space's frame.
pub(crate) struct MemberDraws<'a> {
    /// The layer id errors name.
    pub(crate) layer: &'a str,
    pub(crate) scene: &'a LoadedScene,
    pub(crate) frame: &'a SceneFrame,
    pub(crate) placement: [f32; 16],
    pub(crate) draw_order: i32,
    /// Which copy of the model's per-draw buffers this member writes (Task 6); 0 here.
    pub(crate) instance: usize,
}

impl GpuRenderer {
    /// Every member's draws on one `width` by `height` canvas, seen through
    /// `camera` and lit by `lights`, both in the space's coordinates.
    pub(crate) fn space_texture(
        &self,
        layer: &str,
        members: &[MemberDraws<'_>],
        camera: &Camera,
        lights: &Lights,
        width: u32,
        height: u32,
        resources: &mut SceneFrameResources,
    ) -> Result<LayerTexture, GpuRenderError>;
}

/// (member index, draw) in drawing order.
fn space_queue<'a>(members: &[MemberDraws<'a>], camera: &Camera) -> Vec<(usize, &'a DrawState)>;
```

- `scene_texture` is removed; its caller builds one `MemberDraws` (identity placement, `draw_order` 0) and passes the frame's own camera and lights.
- Order of `space_queue`: by render queue; in the opaque queues (below `TRANSPARENT_QUEUES`) by member index, then draw index; in the transparent queues by `draw_order` ascending, then farthest first by the sort centre (the draw's `center`, else the geometry's rest centre moved by `world`, **then moved by the member's placement**), then member index, then draw index.
- A draw's world matrix on the GPU is `placement × state.world`; `normal_matrix` and `handedness` are taken from that product.
- `time` moves from `Frame` to `Draw`: `DrawUniform.reserved: [f32; 2]` becomes `time: f32, reserved: f32`, holding the member's `frame.time`; the prelude's `Draw` gains `time: f32` at that offset, and `Frame.time` becomes `reserved0: f32` (same offset, always 0). No WGSL in this repository reads `frame.time` (checked: `plugins/vrm/src/*.wgsl`, `examples/plugins/*/src/*.wgsl`). Record the rename in the handoff note (Task 12).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn opaque_draws_go_member_by_member_and_transparent_ones_by_order_then_distance() {
    // Three members built from bare models; camera at the origin looking down −Z.
    //   member 0: one opaque draw; one blend draw, centre z = −2, draw_order 0
    //   member 1: one opaque draw; one blend draw, centre z = −5, draw_order 0
    //   member 2: one blend draw, centre z = −1, draw_order −1
    // space_queue gives (member, draw index):
    //   [(0, opaque), (1, opaque), (2, blend), (1, blend), (0, blend)]
}

#[test]
fn a_member_with_one_centre_keeps_its_draws_in_order() {
    // One member, three depth-writing blend draws all with center Some([0,0,-3]):
    // queue order is draw index 0, 1, 2.
}

#[test]
fn placement_moves_the_sort_centre() {
    // Two members, same model, one blend draw each with no `center`; member 0
    // placed at z = −1, member 1 at z = −4: member 1's draw comes first.
}

#[test]
fn the_draw_uniform_carries_the_members_time_and_placed_world() {
    // draw_uniform with placement = translation(1,0,0) and state.world = translation(0,2,0), frame.time 1.5:
    // world column 3 == [1, 2, 0, 1]; time == 1.5.
}
```

Extend `frame_and_draw_uniforms_match_the_prelude` (3768) for the moved field.

- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer space_queue opaque_draws a_member_with placement_moves the_draw_uniform` — expected: does not compile.
- [ ] **Step 3: Implement.** `space_texture` validates each member's frame (`invalid_scene_frame`, errors under the member's `layer`), builds the queue, writes the shared buffers for all queued draws of all members (skin matrices and morph pairs per member, one draw slot per queued draw), runs one compute pass and one render pass binding each draw's own model's material group, and converts once. An empty queue returns a transparent texture, as today. `frame_uniform` takes `(camera, lights, aspect)`.
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer` — expected: every existing scene test passes unchanged (a lone scene is a space of one), and the new ones pass.
- [ ] **Step 5: Commit** `refactor(gpu-renderer): draw scene members through one space pass`.

### Task 6: Per-member skinned buffers

**Files:**
- Modify: `crates/gpu-renderer/src/scene.rs` (`LoadedScene.draws` at 186, `DrawBuffers` at 223, `LoadedScene::load`, `scene_buffer_bytes` at 1849)
- Test: `crates/gpu-renderer/src/tests/scene.rs`

**Interfaces:**
- Consumes: `MemberDraws.instance` (Task 5).
- Produces:

```rust
impl LoadedScene {
    /// Makes the model's per-draw skinned buffers exist for instances
    /// `0..count`; instance 0 exists from `load`.
    pub(crate) fn ensure_instances(&mut self, device: &wgpu::Device, pipelines: &ScenePipelines, count: usize);
}
// LoadedScene.draws: Vec<DrawBuffers> becomes instances: Vec<Vec<DrawBuffers>> (instance, then draw).
```

- The caller gives members of one model the instances 0, 1, 2… in member order.
- Extra instances count toward `SCENE_BUFFER_BUDGET`: a space whose loaded models' bytes plus their extra instances' skinned bytes pass it is refused, naming the space's layer: `"the space's models take {n} bytes, more than {SCENE_BUFFER_BUDGET}"`.
- Instances above the count a render used are dropped when the model is next drawn with fewer.

- Also produces `fn space_buffer_bytes(models: &[(u64, u64, usize)]) -> u64`: for each distinct model `(its scene_buffer_bytes, the bytes of one instance's skinned buffers, the instances the space uses)`, the sum of `bytes + skinned × (instances − 1)`.

- [ ] **Step 1: Write the failing tests** in `scene.rs`'s test module (the pixel test of two poses is Task 7's `two_members_of_one_model_show_their_own_poses`):

```rust
#[test]
fn extra_instances_are_counted_once_each() {
    // space_buffer_bytes(&[(1000, 100, 1), (2000, 300, 3)]) == 1000 + 2000 + 600
}

#[test]
fn ensure_instances_grows_and_shrinks_to_the_count() {
    // On the test device (skip without one, as the file's GPU tests do): a
    // loaded skinned_square model has instances.len() == 1; after
    // ensure_instances(.., 3) it is 3, each with draws.len() == model.draws.len();
    // after ensure_instances(.., 1) it is 1.
}
```

- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer extra_instances ensure_instances` — expected: does not compile.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer` — expected: pass.
- [ ] **Step 5: Commit** `feat(gpu-renderer): skinned buffers per space member`.

### Task 7: Ask the members and draw a `Space` layer

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs` (`plugin_texture` at 1771; `AskedFrame` at 211; `PluginContent` at 33)
- Modify: `crates/gpu-renderer/src/prepare.rs` (the `LayerContent::Space` arm, beside `Plugin` at 1071)
- Modify: `crates/gpu-renderer/src/error.rs` (one variant)
- Test: `crates/gpu-renderer/src/tests/space.rs` (new; `mod space;` in `tests.rs`), reusing `tests/scene.rs`'s helpers (make the ones it needs `pub(super)`)

**Interfaces:**
- Consumes: Tasks 1, 3, 4, 5, 6.
- Produces:

```rust
// mesh.rs — split out of plugin_texture: open (or find) the model, report its
// notices, ask for the frame (through `asked`), and return it.
fn member_frame(
    &mut self,
    layer: &str,
    content: &PluginContent<'_>,
    space: Option<&SpaceInputs>,
) -> Result<(ModelKey, ContentFrame), GpuRenderError>;

// AskedFrame gains `space: Option<SpaceInputs>`; a cached answer is reused
// only when model, time bits, data, and space are all equal.

impl GpuRenderer {
    /// A `LayerContent::Space` as a texture and its canvas.
    pub(crate) fn space_layer_texture(
        &mut self,
        layer: &str,
        canvas: [f32; 2],
        camera: Option<&SpaceCamera>,
        lights: Option<&SpaceLights>,
        members: &[SpaceMember],
        density: f64,
    ) -> Result<(LayerTexture, [f32; 2]), GpuRenderError>;
}

// error.rs
GpuRenderError::InvalidSpace { layer: String, message: String }
```

Behaviour of `space_layer_texture`:

1. Texel size from `scene_canvas_size(canvas, density, max)`. When `self.measuring_plane`, return the stand-in texture of that size **without asking any plugin**. Otherwise `self.meshes.scene_frames.mark_used(size)` before any plugin is asked, as `plugin_texture` does for a scene, so a failing member does not cost the next frame its target.
2. No members: a transparent texture; no camera is needed.
3. `sources(…)` (Task 4). No camera source: `InvalidSpace { layer, message: "the space has no camera: give <Scene3D> a camera, or a member that offers one" }`.
4. Ask members in the returned order with `member_frame(member.id, content, Some(&inputs))`, where `inputs.canvas` is the space's and `inputs.camera`/`inputs.lights` are what is settled **so far**, moved into that member's coordinates (`camera_to_member`, `lights_to_member`). After a member whose offer is taken answers, settle from its answer (`camera_to_space`, `lights_to_space`).
5. Errors, under the member's id as `InvalidPluginContent`:
   - a meshes answer: `"a member of a 3D space must be a 3D scene; this plugin returned 2D meshes"`;
   - a taken offer missing from the answer: `"the member offers the space's camera but its frame has none"` (and `lights`);
   - a frame `canvas` is ignored.
6. An answer's `camera` or `lights` from a member that did not declare the offer, or whose offer was not taken, is ignored.
7. Build `MemberDraws` (placement from Task 4, instances from Task 6) in member order and call `space_texture`.

`plugin_texture` (a layer used alone) keeps its behaviour through `member_frame(layer, content, None)`: a scene frame must have a camera (`"a scene used alone needs a camera"`), and `None` lights are `Lights::default()`.

- [ ] **Step 1: Write the failing tests** in `tests/space.rs`, with a `Scenes`-like provider that records every `(model, space)` it is asked with:

```rust
#[test] fn the_nearer_member_hides_the_farther_by_position() {
    // Two members of one opaque unit square, red data and blue data (two
    // models), both at the origin in their own coordinates. Space camera on
    // +Z looking at the origin. Red placed at z = 0, blue at z = −1: the
    // centre pixel is red. Swap the positions: blue. Member order unchanged.
}
#[test] fn a_member_is_placed_rotated_and_scaled() {
    // One member at position [0.5, 0, 0], scale 0.5: the square covers the
    // expected pixels (centre of the right half is its colour, the left half
    // background, and its width is half the unplaced one's).
}
#[test] fn the_space_camera_outranks_a_members_offer() { /* pixel proves which camera drew */ }
#[test] fn a_declared_offer_supplies_the_camera_moved_by_its_placement() {
    // Member 0 has no draws and offers a camera at its own origin; placed at
    // [0, 0, 5] looking down −Z. Member 1's square at the origin is drawn centred.
}
#[test] fn members_are_told_what_is_settled() {
    // Recorded requests: the offering member got space.canvas and no camera;
    // the other got the camera in its own coordinates (its placement undone).
    // Each member was asked exactly once.
}
#[test] fn an_undeclared_camera_in_an_answer_is_ignored() {
    // A member that always answers with a camera (as plugins written before
    // spaces do) and declares nothing: the picture is the space camera's.
}
#[test] fn a_space_without_a_camera_is_an_error() { /* InvalidSpace, the message above */ }
#[test] fn an_empty_space_is_transparent_and_needs_no_camera() {}
#[test] fn a_meshes_member_and_a_broken_offer_are_errors_under_the_members_id() {}
#[test] fn default_lights_light_a_space_that_names_none() {
    // A lit test material returns its N·L for the main light: the pixel
    // matches default_lights()'s direction against the square's normal.
}
#[test] fn draw_order_puts_a_stage_before_a_nearer_centred_dancer() {
    // "Stage": a big depth-writing blend quad at z = −2 whose centre is
    // given as [0,0,+1] (nearer the camera than the dancer's). "Dancer": a
    // depth-writing blend quad at z = −1 with alpha 0.5. Without drawOrder
    // the stage is rejected behind the dancer (pixel = dancer over
    // background). With the stage's draw_order = −1 the pixel is dancer over stage.
}
#[test] fn two_members_of_one_model_show_their_own_poses() {
    // skinned_square() model, one provider, two members with different
    // `data`: member 0's joint at x = −0.5, member 1's at x = +0.5.
    // Orthographic camera covering both. The left square's centre and the
    // right's are the material's colour; the middle is background.
}
#[test] fn a_space_past_the_buffer_budget_is_refused_under_its_own_id() {}
#[test] fn measuring_a_space_asks_no_plugin() {
    // The space layer under a perspective plane (rotationY + perspective):
    // after one render every member was asked exactly once.
}
#[test] fn a_lone_scene_layer_is_asked_without_space() { /* recorded space == None */ }
```

- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer tests::space` — expected: does not compile.
- [ ] **Step 3: Implement** as described; the `prepare.rs` arm mirrors `Plugin`'s (canvas-sized layer, the same transform rescale).
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer`, then `cargo test --workspace` — expected: pass.
- [ ] **Step 5: Commit** `feat(gpu-renderer): draw space layers`.

### Task 8: Member ids in the editor, screenshots, and the handoff note

**Files:**
- Create: `docs/handoff/2026-12-09-shared-3d-space.md` (specification, what was built, the `frame.time` → `draw.time` change, checks run)
- Modify: `HANDOFF.md` only if a workspace-map line names a changed responsibility (`celesta-plugin`: add "and the space inputs of a shared 3D space")
- Possibly modify: the editor's lookup of a layer by id (Step 2)

- [ ] **Step 1:** Render `plugins/vrm/demo.tsx` (or the `turntable` sample) at one frame with the exporter's `--frame`: on the base commit **twice**, then on this branch. If the two base renders are byte-identical, this branch's must be too (`cmp`). If they differ (celesta-studio/Celesta#673 reports 3D output varying between runs), compare instead with a per-channel difference of at most the largest difference between the two base renders, and say so in the pull request. Keep the images for `gh pr create --attach`.
- [ ] **Step 2:** Find how a render error's or a notice's `layer` id reaches the user: `grep -rn "plugin_notices\|InvalidPluginContent\|GpuRenderError::Plugin" crates/editor crates/editor-core crates/mcp crates/exporter --include='*.rs'`. Plugin notices are shown as text (`crates/editor/src/preview.rs:650`, `crates/exporter/src/render.rs:379`), which needs no change. If some path looks the id up in the layer tree to select or describe a layer, make a member's id resolve to its space's layer there, with a test on that function; if none does, record in the handoff note that member ids appear as text only.
- [ ] **Step 3:** Write the handoff note.
- [ ] **Step 4: Commit** (the lookup change, if any, in its own commit; then `docs: shared 3D space handoff note`).

### Task 9: `<Scene3D>` and member props in `@celesta.studio/react`

**Files:**
- Create: `packages/react/src/scene3d.ts`
- Modify: `packages/react/src/plugin-layer.ts`
- Modify: `packages/react/src/host-elements.ts` (`HostWalk`), `packages/react/src/render.ts` (`hostWalk`)
- Modify: `packages/react/src/index.ts` (exports)
- Test: `packages/react/test/scene3d.test.mts`

**Interfaces:**
- Consumes: the generated `SpaceMember`, `SpaceCamera`, `SpaceLights` types (Task 3).
- Produces:

```ts
// scene3d.ts
export interface Scene3DCamera {
  position: [number, number, number];
  target: [number, number, number];
  up?: [number, number, number];            // default [0, 1, 0]
  fov?: number;                             // vertical degrees, default 30; perspective
  height?: number;                          // metres; orthographic. Giving both is an error
  near?: number;                            // default 0.01
  far?: number;                             // default 100
}
export interface Scene3DLights {
  directional?: { direction: [number, number, number]; color?: string; intensity?: number }[]; // ≤ 4
  ambient?: string;                         // #rgb or #rrggbb (sRGB); default black
}
export interface Scene3DProps extends CommonProps {
  width: number;
  height: number;
  camera?: Scene3DCamera;
  lights?: Scene3DLights;
  children?: React.ReactNode;
}
export function Scene3D(props: Scene3DProps): React.ReactElement;
/** The enclosing space's canvas, or null outside one. */
export function useScene3D(): { width: number; height: number } | null;

// plugin-layer.ts — added to PluginLayerProps
position?: [number, number, number];
rotation?: [number, number, number] | [number, number, number, number];
scale?: number;
visible?: boolean;
drawOrder?: number;
offers?: ('camera' | 'lights')[];

// host-elements.ts — added to HostWalk
/** The layer id `node` gets at `path` (its `id` prop, prefixed, else `path`), recorded for `layerSource`. */
memberId(node: HostNode, path: string): string;
```

Rules (each violation throws an `Error` whose message names the element or prop):

- `<Scene3D>` renders host element `scene-3d`; its `content` returns `{ type: 'space', canvas: [width, height], camera?, lights?, members }`.
- Members are collected from the element's host children in tree order. A `plugin-layer` child is a member. A `sequence` or `freeze-frame` child is walked into (its children are collected the same way) and must carry no prop besides its timing props and `children`. Any other host child: `<Scene3D> holds 3D plugin layers only; found <${type}>`.
- A member's props may be only `plugin`, `assets`, `time`, `data`, `position`, `rotation`, `scale`, `visible`, `drawOrder`, `offers`, `id`, `children`; any other: `a <Scene3D> member does not take "${prop}"`.
- `visible === false` leaves the member out.
- `rotation` of three numbers is degrees about x, y, z, composed as `q = qY · qX · qZ` (roll about z first, then pitch about x, then yaw about y); of four numbers a quaternion `x, y, z, w`, normalised. `[0, 90, 0]` is `[0, 0.70710678, 0, 0.70710678]`.
- `scale` must be finite and > 0; `position` finite; `drawOrder` an integer; more than 16 members throws.
- Outside a space, `<PluginLayer>` given any of `position`, `rotation`, `scale`, `visible`, `drawOrder`, `offers` throws: `<PluginLayer> ${prop} applies inside <Scene3D>`. `<PluginLayer>` learns where it is from the context `useScene3D` reads.
- Colours: `#rgb`/`#rrggbb` to linear, as `linearColor` in `plugins/vrm/js/src/index.ts:500` does; export it from `scene3d.ts` as `linearColor` so plugins stop copying it.
- Camera: `height` given makes it orthographic; otherwise perspective with `fov` (default 30). Giving both throws, as does `position` equal to `target`.
- A member whose plugin waits for approval renders nothing (its stand-in component returns no element), so it is simply not a member that frame and its offers fall to the next source; no code is needed for it beyond a test.

- [ ] **Step 1: Write the failing tests** (`renderScene`-style helper from `test/helpers.mts`):

```ts
test('a space lists its members with their placement', () => {
  // <Scene3D width={640} height={360} camera={cam}>
  //   <PluginLayer plugin="p" time={0} position={[1, 0, 0]} rotation={[0, 90, 0]} scale={2} drawOrder={-1} offers={['camera']} />
  //   <PluginLayer plugin="q" time={0} />
  // </Scene3D>
  // content.type === 'space'; canvas [640, 360]; members[0] has position [1,0,0],
  // rotation ≈ [0, 0.70710678, 0, 0.70710678], scale 2, drawOrder -1, offers ['camera'];
  // members[1] carries none of those keys (defaults left out).
});
test('a sequence between the space and a member gives the member its clock and range', () => {
  // <Scene3D …><Sequence from={30}><PluginLayer plugin="p" /></Sequence></Scene3D> at fps 30:
  // frame 15: no members. frame 45: one member with time 0.5.
});
test('a loop and a freeze frame between the space and a member set its time', () => {
  // <Loop durationInFrames={30}><PluginLayer plugin="p" /></Loop> at frame 45, fps 30: time 0.5.
  // <FreezeFrame frame={15}><PluginLayer plugin="p" /></FreezeFrame> at frame 45: time 0.5.
});
test('a member takes an id and it is its layer id', () => { /* id="dancer" → members[0].id ends with 'dancer' */ });
test('an invisible member is left out', () => {});
test('a quaternion rotation is normalised', () => { /* [0, 2, 0, 0] → [0, 1, 0, 0] */ });
test.each([
  ['<Text> child', /holds 3D plugin layers only; found <text>/],
  ['<Group> child', /found <group>/],
  ['member opacity', /member does not take "opacity"/],
  ['sequence with x', /sequence/i],
  ['scale 0', /scale/], ['scale NaN', /scale/], ['position Infinity', /position/],
  ['17 members', /16/], ['fov and height', /fov/], ['position equal to target', /target/],
  ['5 directional lights', /4/], ['colour "red"', /#rgb/],
])('refuses %s', …);
test('placement props outside a space throw', () => { /* /applies inside <Scene3D>/ */ });
test('useScene3D is null outside and the canvas inside', () => {});
test('the space takes the common layer props', () => { /* opacity 0.5 on <Scene3D> reaches the layer */ });
```

- [ ] **Step 2: Run** `pnpm --dir packages/react test -- scene3d` — expected: fail (module not found).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `pnpm run build:runtime && pnpm --dir packages/react test` — expected: pass.
- [ ] **Step 5: Commit** `feat(react): Scene3D and space members`.

### Task 10: A space through a real plugin process

**Files:**
- Modify: `examples/plugins/turntable/src/lib.rs` (the `frame` signature is Task 1's; here it reads `space`), `examples/plugins/turntable/js/index.ts` (the member props pass through)
- Test: `examples/plugins/turntable/tests/process.rs` (beside the test that builds `LayerContent::Plugin` at line 80)

**Interfaces:**
- Consumes: `LayerContent::Space` (Task 3), `SpaceInputs` (Task 1), the member props (Task 9).
- Produces: the turntable sample, given `space`, answers without a camera or lights unless its `data` has them; its component passes `position`, `rotation`, `scale`, `visible`, `drawOrder` to `<PluginLayer>` and sets `offers` as `<Vrm>` does in Task 11. It is the sample plugin authors copy, so it shows the member pattern.

- [ ] **Step 1: Write the failing test:** a `Space` of two turntable members (the plugin's real process, as the file's existing test starts it), an explicit space camera, the members at z = 0 and z = −1 overlapping on screen: the centre pixel is the nearer member's colour; with the positions swapped, the other's.
- [ ] **Step 2: Run** the sample plugins' test command from `HANDOFF.md`'s validation section for `celesta-plugin-turntable` — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** it again — expected: pass.
- [ ] **Step 5: Commit** `feat(examples): the turntable sample as a space member`.

### Task 11: The VRM plugin as a member

**Files:**
- Modify: `plugins/vrm/js/src/index.ts` (`<Vrm>` at 269, `frameData` at 318, the canvas at 432, `lights`/`linearColor` at 487)
- Modify: `plugins/vrm/src/provider.rs` (the `frame` signature from Task 1; `PerformanceData` at 21), `plugins/vrm/src/camera.rs`, `plugins/vrm/src/model.rs` (`camera_eye`, 703)
- Test: `plugins/vrm/js/test/`, `plugins/vrm/src` tests

**Interfaces:**
- Consumes: `useScene3D`, `linearColor`, the member props (Task 9); `SpaceInputs` (Task 1).
- Produces: `<Vrm>` accepts `position`, `rotation`, `scale`, `visible`, `drawOrder` and passes them to `<PluginLayer>`.

Behaviour inside a space:

- `<Vrm>` sends no `canvas` in `data`, passes no common layer props (given any, it throws as Task 9's rule does), and sets `offers` to `camera` when its `camera` prop is given and `lights` when its `lights` prop is given. Without those props `data` has no `camera` or `lights` key.
- The plugin, given `space`: uses `space.canvas` as its canvas (presets frame for its aspect); answers `camera: None` unless `data.camera` is present, `lights: None` unless `data.lights` is present; `lookAt: "camera"` uses `space.camera` when there is one, else the camera it answers with, else it is an error: `lookAt "camera" needs a camera: the space has none yet`.
- A preset camera answered inside a space uses `far` 1000 instead of 100, so other members are not clipped.
- Without `space`, nothing changes.

- [ ] **Step 1: Write the failing tests.** JS: inside `<Scene3D>`, `<Vrm src=… position={[1,0,0]} />` yields a member with that position, `data` without `canvas`/`camera`/`lights`, and no `offers`; with `camera="bust"`, `offers` is `['camera']` and `data.camera` is `"bust"`; with `opacity` it throws. Rust: `frame(.., Some(&space))` with no `data.camera` answers `camera: None`; with `data.camera: "bust"` answers a camera whose `far` is 1000; `lookAt: "camera"` with `space.camera` set turns the eyes toward that eye position (compare with the same camera given through `data` alone); the same request with `space: None` equals today's answer (golden from the existing test).
- [ ] **Step 2: Run** `pnpm --dir plugins/vrm/js test` and `cargo test --manifest-path plugins/Cargo.toml -p celesta-plugin-vrm space` — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** both suites in full — expected: pass.
- [ ] **Step 5: Commit** `feat(vrm): Vrm as a member of a 3D space`.

### Task 12: Example, user guide, and skills

**Files:**
- Create: `plugins/vrm/demo-space.tsx`, beside `plugins/vrm/demo.tsx`: two VRM members in one `<Scene3D>` (official sample avatars only), one passing behind the other
- Modify, in both `packages/website/content/en/docs/` and `…/ja/docs/`:
  - `05-(packages)/09-vrm.md`: a "Several models in one space" section (`<Scene3D>`, the member props, how the camera and lights are settled, `drawOrder`, what a member cannot take, that physics does not follow `position`)
  - `04-(reference)/01-reference.md`: `<Scene3D>`, `useScene3D`, and `<PluginLayer>`'s new props
  - `06-(more)/05-(plugins)/05-plugin-development.md`: `ContentProvider::frame`'s `space` argument, optional `camera` and `lights`, declaring offers from the component, and `draw.time` replacing `frame.time`
- Modify: `skills/celesta/SKILL.md`, `skills/celesta/references/plugins.md`, `skills/celesta/references/vrm.md`, `plugins/vrm/skills/celesta-vrm/SKILL.md`, and `examples/plugins/README.md`, `examples/plugins/turntable/README.md` where they describe the frame request
- Modify: `docs/handoff/2026-12-09-shared-3d-space.md` (React and VRM parts, checks run)

- [ ] **Step 1:** Write the example; render one frame with the exporter; look at it: both avatars lit alike, the nearer one hiding the farther. Attach it to the pull request.
- [ ] **Step 2:** Write the guide sections (English, then Japanese with the same structure; Japanese uses the API names and standard terms such as カメラ, ライト, メンバー).
- [ ] **Step 3:** Update the two skills.
- [ ] **Step 4: Run** the website's and skills' own checks as `HANDOFF.md`'s validation section lists them — expected: pass.
- [ ] **Step 5: Commit** `docs: Scene3D example, guide, and skills`.

### Task 13: The blend space

**Files:**
- Modify: `crates/plugin/src/scene.rs` (`SceneModel`), `crates/plugin/src/protocol.rs` (its encoding)
- Modify: `crates/composition/src/model.rs` (`LayerContent::Space`)
- Modify: `crates/gpu-renderer/src/scene.rs` (`PipelineKey` at 517, `draw_pipeline` at 1385, texture upload in `LoadedScene::load`, the convert pass in `space_texture`), `scene_material_entry.wgsl`, `scene_material_outline_entry.wgsl`, `scene.wgsl`
- Modify: `crates/gpu-renderer/src/mesh.rs` (`space_layer_texture`, `plugin_texture`)
- Modify: `packages/react/src/scene3d.ts`
- Test: `crates/gpu-renderer/src/tests/space.rs`, `packages/react/test/scene3d.test.mts`

**Interfaces:**
- Produces:

```rust
// celesta-plugin
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorOutput { #[default] Linear, Encoded }
// SceneModel gains: pub color_output: ColorOutput   (absent on the wire ⇒ Linear)

// celesta-composition: LayerContent::Space gains
blend_space: Option<BlendSpace>,          // enum BlendSpace { Linear, Encoded }

// gpu-renderer
/// The space's prop; else the members' common colour output; else linear.
pub(crate) fn blend_space(prop: Option<BlendSpace>, members: &[ColorOutput]) -> BlendSpace;
// space_texture gains a `blend: BlendSpace` parameter.
```

```ts
// Scene3DProps gains
blendSpace?: 'linear' | 'encoded';
```

Behaviour:

- A material's result is converted by Celesta's entry points when its model's `color_output` differs from the space's blend space: sRGB-encode a linear result for an encoded space, decode an encoded result for a linear one (rgb only, before the alpha mode is applied). The conversion is a pipeline constant like `CELESTA_SAMPLES`, and part of `PipelineKey`.
- In an encoded space the convert pass to the layer texture skips its linear→sRGB step (`scene.wgsl`): un-premultiply, clamp, re-premultiply only.
- A model with `ColorOutput::Encoded` samples its `srgb` textures without decoding (a non-sRGB view of the same texels); their mipmaps are still built as colour textures' are (alpha-weighted, transparent texels filled).
- A scene used alone blends in its own model's output space.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn blend_space_follows_the_prop_then_the_members() {
    // blend_space(None, &[Encoded, Encoded]) == Encoded; (None, &[Encoded, Linear]) == Linear;
    // (None, &[]) == Linear; (Some(Encoded), &[Linear]) == Encoded; (Some(Linear), &[Encoded]) == Linear.
}
#[test] fn an_encoded_model_alone_blends_encoded_values() {
    // Opaque black quad, then a white quad of alpha 0.5 over it (blend).
    // color_output Encoded: the pixel is 128 ± 1 per channel. The same
    // scene with Linear: 188 ± 1.
}
#[test] fn opaque_colours_are_the_same_in_either_space() {
    // A space of one Linear member returning linear 0.5 and one Encoded
    // member returning encoded 0.5, side by side, opaque: in a linear space
    // and in an encoded one the first is 188 ± 1 and the second 128 ± 1.
}
#[test] fn an_encoded_model_reads_its_srgb_texture_bytes() {
    // A 1×1 srgb texture of value 64, opaque; the material returns texel × 2,
    // which shows what the material read (returning the texel itself gives 64
    // either way).
    // Encoded model: it read 64/255, doubled is 128 ± 1.
    // Linear model: it read the decoded 0.0513, doubled is 0.1026, encoded 90 ± 1.
}
```

React: `blendSpace="encoded"` reaches the content; another string throws.

- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer blend_space an_encoded opaque_colours` and `pnpm --dir packages/react test -- scene3d` — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p celesta-plugin -p celesta-composition -p celesta-gpu-renderer`, the codegen command, `pnpm --dir packages/react test` — expected: pass, and every earlier test unchanged.
- [ ] **Step 5: Commit** `feat: a space blends linear or encoded colour`.

### Task 14: The shadow map

**Files:**
- Modify: `crates/plugin/src/scene.rs` (`Material` at 155, `SceneFrame`), `crates/plugin/src/protocol.rs`
- Create: `crates/gpu-renderer/src/scene_shadow.wgsl` (the casters' depth-only vertex stage)
- Modify: `crates/gpu-renderer/src/scene.rs` (frame bind group layout in `ScenePipelines::new` at 923, `space_texture`), `scene_material_prelude.wgsl`
- Test: `crates/gpu-renderer/src/scene.rs`'s tests, `crates/gpu-renderer/src/tests/space.rs`

**Interfaces:**
- Produces:

```rust
// celesta-plugin
pub const MAX_SHADOW_MAP_SIZE: u32 = 4096;
pub const DEFAULT_SHADOW_MAP_SIZE: u32 = 2048;
// Material gains (both default false, left out of the wire when false):
pub cast_shadow: bool,
pub receive_shadow: bool,
/// The main light's shadow projection: world space to its clip space
/// (depth 0 nearest the light, 1 farthest), and the map's side in texels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShadowProjection { pub view_projection: [f32; 16], pub size: u32 }

// gpu-renderer: space_texture gains `shadow: Option<&ShadowProjection>`
// (in the space's coordinates). None draws no map.
```

Prelude additions (group 0; bindings after the frame's):

```wgsl
// True when this frame has a shadow map.
fn shadow_exists() -> bool
// 1 where `position` (world) is lit by the main light, 0 where another
// surface is nearer the light; 2×2 filtered. 1 without a map or outside it.
fn shadow_visibility(position: vec3f) -> f32
// x: `position`'s depth in the light's clip space; y: the map's depth
// there. (0, 1) without a map or outside it.
fn shadow_depths(position: vec3f) -> vec2f
```

Behaviour:

- With a projection, after the skinning pass and before the colour pass, every queued draw whose material has `cast_shadow` is drawn depth-only into a `Depth32Float` texture of `size` × `size` (clamped to `MAX_SHADOW_MAP_SIZE` and the device's limit) with the projection, culling as its material does, from the same skinned vertices.
- Without one, a 1×1 map of depth 1 is bound and `shadow_exists()` is false, so a material's code is one code path.
- A size of 0, a non-finite or singular matrix: `InvalidPluginContent` (a member's offer) or `InvalidSpace` (the space's own).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_caster_shadows_a_receiver() {
    // Light travelling −Y. A small caster quad at y = 1 over a large
    // receiver quad at y = 0 whose material returns vec4(vec3(shadow_visibility(position)), 1).
    // Camera from above, orthographic; projection: orthographic box around both, from the light.
    // The receiver's pixel under the caster is 0 ± 2; beside it, 255.
    // Caster with cast_shadow false: 255 everywhere.
}
#[test] fn the_raw_depths_differ_by_the_gap_in_shadow() {
    // Receiver material returns (depths.x − depths.y) × k as grey, with the
    // box's depth range 0..2 metres, gap 1 metre, k = 1: under the caster
    // 0.5 → 128 ± 2; elsewhere 0.
}
#[test] fn without_a_map_everything_is_lit_and_shadow_exists_is_false() {}
#[test] fn a_bad_projection_is_refused() { /* size 0; NaN; all-zero matrix */ }
```

- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer a_caster the_raw_depths without_a_map a_bad_projection` — expected: does not compile.
- [ ] **Step 3: Implement.** The prelude's functions and bindings are part of what `frame_and_draw_uniforms_match_the_prelude` and the material checks (`scene_material.rs`) cover: extend both.
- [ ] **Step 4: Run** `cargo test -p celesta-plugin -p celesta-gpu-renderer` — expected: pass.
- [ ] **Step 5: Commit** `feat(gpu-renderer): a main-light shadow map for scene materials`.

### Task 15: Who turns shadows on, and the fit

**Files:**
- Modify: `crates/plugin/src/scene.rs` (`SceneFrame`: `shadow`, `bounds`), `protocol.rs`
- Modify: `crates/composition/src/model.rs` (`Space.shadows`, `SpaceOffer::Shadow`)
- Modify: `crates/gpu-renderer/src/space.rs` (`sources`, the fit), `mesh.rs` (`space_layer_texture`, `plugin_texture`)
- Modify: `packages/react/src/scene3d.ts`, `plugin-layer.ts`
- Test: `space.rs` unit tests, `tests/space.rs`, `scene3d.test.mts`

**Interfaces:**
- Produces:

```rust
// celesta-plugin — SceneFrame gains
pub shadow: Option<ShadowProjection>,   // an offer, in the member's coordinates
pub bounds: Option<Bounds>,             // this frame's extent, in the member's coordinates
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds { pub min: [f32; 3], pub max: [f32; 3] }

// celesta-composition
pub struct SpaceShadows { pub size: Option<u32>, pub projection: Option<[f32; 16]> }
// LayerContent::Space gains `shadows: Option<SpaceShadows>`; SpaceOffer gains `Shadow`.

// gpu-renderer/src/space.rs
// Sources gains `shadow: Source`; `sources` takes `has_shadow_projection: bool`.
/// An orthographic projection along `direction` (where the light travels)
/// that just holds `bounds` (space coordinates), depth 0 at the light's side.
pub(crate) fn fit_shadow(direction: [f32; 3], bounds: &[Bounds], size: u32) -> Option<ShadowProjection>;
pub(crate) fn bounds_to_space(bounds: &Bounds, placement: &[f32; 16]) -> Bounds; // the box of the 8 moved corners
```

```ts
// Scene3DProps gains
shadows?: boolean | { size?: number };
// PluginLayerProps.offers: ('camera' | 'lights' | 'shadow')[]
```

Behaviour:

- **In a space**, the map exists only when the space's `shadows` is given and there is a main light. Its projection: the space's `projection`; else the first member's declared `shadow` offer (its matrix moved by the placement: `view_projection × placement⁻¹`); else `fit_shadow` over the members' bounds, each the frame's `bounds` if given, else the model's rest bounds (the box of its geometries' positions moved by each draw's `world`), moved by the placement. The size is the space's (`DEFAULT_SHADOW_MAP_SIZE` without one); an offer's own size is ignored in a space.
- **A scene used alone** has a map exactly when its answer has `shadow`, with that projection and size.
- A member that declares the `shadow` offer may answer without one in a frame (a shadow keyed off): the next source is used. This differs from `camera` and `lights`, whose declared offer must be answered.
- No casting material, or no bounds at all: no map.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn the_fit_holds_the_bounds() {
    // direction [0,-1,0], one box min [-1,0,-1] max [1,2,1], size 1024:
    // each of the 8 corners maps to x, y in [-1, 1] and depth in [0, 1];
    // the top face (y = 2) has depth 0 ± 1e-5 and the bottom 1 ± 1e-5.
    // No bounds: None. A zero direction: None.
}
#[test] fn bounds_move_with_the_placement() { /* unit box, quarter turn + translation */ }
#[test] fn shadow_sources_follow_the_rule() { /* prop > declared offer > fit */ }
#[test] fn one_member_shadows_another() {
    // Task 14's caster and receiver as two members of a space with
    // `shadows: Some(default)`, no projection anywhere: the fitted map
    // shadows the receiver under the caster.
}
#[test] fn a_space_without_the_shadows_prop_has_no_map_even_with_an_offer() {}
#[test] fn a_lone_scene_has_a_map_exactly_when_its_frame_offers_one() {}
#[test] fn a_declared_shadow_offer_left_out_of_a_frame_falls_to_the_fit() {}
```

React: `shadows` (`true`, `{ size: 1024 }`, a size above 4096 or not a positive integer throws); `offers={['shadow']}`.

- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer space:: tests::space` and `pnpm --dir packages/react test -- scene3d` — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --workspace`, the codegen command, `pnpm --dir packages/react test` — expected: pass.
- [ ] **Step 5: Commit** `feat: shadows in a 3D space`.

### Task 16: Shadows in the VRM plugin, and the docs

**Files:**
- Modify: `plugins/vrm/src/mtoon.wgsl` (`atten`, which is 1 today), the plugin's material building (every material `cast_shadow` and `receive_shadow` true), `plugins/vrm/src/provider.rs` (`bounds` in the answer: the skinned model's box for the frame)
- Modify: `plugins/vrm/demo-space.tsx` (turn `shadows` on), the guide pages and skills of Task 12 (`shadows`, `blendSpace`, `castShadow`/`receiveShadow`, `colorOutput`, the prelude's shadow functions), `docs/handoff/2026-12-09-shared-3d-space.md`
- Test: `plugins/vrm/tests/mtoon.rs`

**Interfaces:**
- Consumes: Task 14's prelude functions; Task 15's `bounds`.
- Produces: MToon's `atten` is `shadow_visibility(fragment.position)` for the main light, as the 3D content design's phase 5 describes; without a map it is 1, so every picture without `shadows` is unchanged.

- [ ] **Step 1: Write the failing test** in `plugins/vrm/tests/mtoon.rs` (its one-lit-square style): a lit MToon square under a caster, in a space with `shadows`: the shaded value equals the formula with `atten = 0` (the shade colour side of `lerp(shadeColor, lit, shade × atten)`); without `shadows`, the existing expected value.
- [ ] **Step 2: Run** `cargo test --manifest-path plugins/Cargo.toml -p celesta-plugin-vrm --test mtoon` — expected: the new test fails.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the VRM plugin's whole suite (its parity pictures must not change), then render `plugins/vrm/demo-space.tsx` with and without `shadows` for the pull request.
- [ ] **Step 5: Commit** `feat(vrm): MToon receives the space's shadows`, then `docs: shadows and the blend space`.
