# Scene vertex attributes, UV morphs, and deformers Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A scene plugin can send custom per-vertex attributes, morph a geometry's UVs and attributes, and replace the built-in skinning with WGSL of its own.

**Architecture:** Three additions to protocol 1 and the GPU scene renderer, each its own pull request stacked on the shared 3D space (`scene3d/shadows`). Custom attributes are one interleaved vertex buffer per geometry, read by materials in both stages. UV and attribute morphs run in a second, small compute pass, because the skinning pass already binds eight storage buffers. A deformer is a second compute pipeline assembled from the plugin's WGSL, with its extra streams packed beside the joints and weights. Nothing requests a device limit above wgpu's defaults.

**Tech Stack:** Rust, wgpu 30, naga 30, WGSL; `celesta-plugin` (protocol), `celesta-gpu-renderer` (scene renderer).

**Spec:** `docs/superpowers/specs/2026-12-09-mmd-plugin-design.md`, "Celesta additions" 1 to 3. Additions 4 and 5 shipped with the shared 3D space. Addition 6 (a material's cull face) is not in this plan: see Rulings.

## Global Constraints

- Celesta's crates learn no MMD concept: no name, comment, or test mentions toon, sphere, SDEF, or PMX.
- Each addition extends protocol 1 in place: new header fields are `#[serde(default)]` and left out when empty, so a model without them encodes to the same bytes as today.
- A scene that uses none of the additions draws the same pixels as before, through the same pipelines: no new vertex buffer, varying, pass, or bind group for it.
- wgpu's default limits only: at most 8 storage buffers per shader stage, 8 vertex buffers, 16 vertex attributes, 16 inter-stage variables. The device descriptor stays `..Default::default()`.
- CI proves Vulkan on lavapipe (Linux, `CELESTA_REQUIRE_GPU=1`). No workflow runs WARP; Windows and macOS runners skip GPU tests without an adapter. Say so in each pull request.
- Errors name what is wrong as today's do: `geometry {i}…`, `material {m}'s shader {s}…`, `deformer {d}…: {line}:{column}: …`.
- Each pull request updates `packages/website/content/{en,ja}/docs/06-(more)/05-(plugins)/05-plugin-development.md`, `skills/celesta/references/plugins.md`, and its own section of `docs/handoff/2026-12-09-scene-attributes-morphs-deformers.md`.
- Tests are Rust (`cargo test`), written first and watched failing. Renderer tests follow `crates/gpu-renderer/src/tests/scene.rs` (`one_square`, `skinned_square`, `custom`, `shader`, `bytes`, `render_scenes`, `invalid`, `assert_pixel`).
- Commits are never amended. Branches are added with `gh stack add`; pushing needs the maintainer's word.

## Rulings

- **Addition 6 waits.** The edge order was to be settled from the compatible players' sources. They disagree: saba draws all of a model's surfaces and then all its edges; babylon-mmd draws each sub-mesh's outline right after it; three.js draws every outline after the whole scene; nanoem draws edges first. MikuMikuDance's own order is unverified. The cull face is decided after a reference render on the maintainer's Windows machine, in the plugin's plan.
- **Stream counts are exact for deformers, at least for attributes.** A geometry drawn with a shader that reads `n` attributes has `n` or more (the spec's rule). A geometry that names a deformer has exactly the deformer's stated number of streams: the plugin writes both, and an exact match keeps one buffer layout per deformer.

- **What was built differs from the tasks below in places** (six planar
  attribute streams, not eight interleaved; a bit mask per target in place
  of the two header keys; the stream pass's parameters in the skinning
  pass's buffer). `docs/handoff/2026-12-09-scene-attributes-morphs-deformers.md`
  describes what was built and why.

## Review Focus

1. A geometry with attributes drawn by two shaders that read different counts (2 of 3, and 0): each draws correctly, and the shader reading none gets no extra vertex buffer.
2. A draw with UV morph targets whose weights are all zero, and a geometry with UV targets used by two members of a space: the UVs at rest, and each member its own morphed UVs.
3. A deformer on a geometry with no skin (`joints` absent), and one whose WGSL declares a binding or an entry point: the first deforms with the streams alone, the second is refused naming the deformer and the line.
4. A morph target that has attribute deltas for a stream the geometry does not have, or deltas of the wrong length: refused naming the geometry and the target.
5. A geometry whose interleaved attribute buffer, or UV delta buffer, passes the GPU's largest buffer: refused by name, as the other streams are.

---

## Layer 1: `scene/vertex-attributes`

### Task 1: Attributes in the protocol

**Files:**
- Modify: `crates/plugin/src/scene.rs` (`Geometry`, `SceneShader`, constants)
- Modify: `crates/plugin/src/protocol.rs` (`GeometryHeader`, `encode_scene_model`, `decode_scene_model`)

**Interfaces:**
- Produces: `pub const MAX_VERTEX_ATTRIBUTES: usize = 8;` `Geometry.attributes: Vec<Vec<[f32; 4]>>` (one inner `Vec` per stream, one entry per vertex, empty by default); `SceneShader.attributes: u32` (how many streams the shader reads, default 0, `skip_serializing_if` zero); `GeometryHeader.attributes: u32` (default 0).
- Payload: a geometry's attribute streams follow its weights and precede its targets, stream by stream, 16 bytes a vertex.

- [ ] **Step 1: Write the failing tests** in `protocol.rs`'s tests:
  - `attributes_round_trip`: `scene_model()` with two streams on geometry 0 and `attributes: 2` on a shader encodes and decodes to an equal model.
  - `a_model_without_attributes_encodes_as_before`: the header JSON of `scene_model()` contains neither `"attributes"` key.
  - `attributes_shorter_than_the_payload_says_are_malformed`: a header claiming 3 streams over a payload with 2 is refused.
- [ ] **Step 2: Run** `cargo test -p celesta-plugin attributes` — Expected: FAIL (no field `attributes`).
- [ ] **Step 3: Implement** the fields, the header key, and the payload read and write.
- [ ] **Step 4: Run** `cargo test -p celesta-plugin` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(plugin): custom vertex attributes on scene geometries`.

### Task 2: Attributes checked and uploaded

**Files:**
- Modify: `crates/gpu-renderer/src/scene.rs` (`invalid_scene`, `GeometryBuffers`, `scene_buffer_bytes`, `LoadedScene::load`)

**Interfaces:**
- Consumes: Task 1's fields.
- Produces: `GeometryBuffers.attributes: Option<wgpu::Buffer>` (`VERTEX | STORAGE`, interleaved: vertex `v`'s stream `k` at byte `(v × n + k) × 16`), `GeometryBuffers.attribute_count: u8`.

- [ ] **Step 1: Write the failing tests** (`scene::tests`, and `tests/scene.rs` for the messages):
  - `attribute_streams_are_checked`: more than 8 streams → `"geometry 0 has 9 attribute streams, more than 8"`; a stream of the wrong length → `"geometry 0 has 3 attribute 1 values for 4 vertices"`; a NaN → refused as other streams' are; a shader stating 9 → `"shader 0 reads 9 attributes, more than 8"`; a draw whose shader reads 2 on a geometry with 1 → `"draw 0's geometry 0 has 1 attribute streams, but material 0's shader 0 reads 2"`.
  - `scene_buffer_bytes_counts_attributes`: two streams on a 4-vertex geometry add 128 bytes.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer attribute` — Expected: FAIL.
- [ ] **Step 3: Implement** the checks, the interleaved upload (checked against `largest_buffer` under the name `"attributes"`), and the byte count.
- [ ] **Step 4: Run** the same command — Expected: PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): check and upload vertex attributes`.

### Task 3: Materials read attributes

**Files:**
- Modify: `crates/gpu-renderer/src/scene_material_prelude.wgsl` (`Vertex`, `Fragment`)
- Modify: `crates/gpu-renderer/src/scene_material.rs` (assembly: the vertex input and varying fields for `n` attributes)
- Modify: `crates/gpu-renderer/src/scene_material_entry.wgsl`, `scene_material_outline_entry.wgsl`
- Modify: `crates/gpu-renderer/src/scene.rs` (`PipelineKey`, `draw_pipeline`, `prepare`, the colour pass's vertex buffers)
- Test: `crates/gpu-renderer/src/tests/attributes.rs` (new; declared in `tests.rs`)

**Interfaces:**
- Consumes: Task 2's buffer.
- Produces, for material authors: `Vertex.attributes: array<vec4f, 8>` and `Fragment.attributes: array<vec4f, 8>`; entries at or past the shader's stated count are zero. Fragment values are interpolated.
- Internals: a shader that reads `n > 0` attributes gets vertex locations `4..4+n` from buffer slot 2 and varyings `4..4+n`, written into the assembled entry code; `PipelineKey` gains `attribute_stride: u8` (the drawn geometry's stream count, 0 when the shader reads none), since the buffer's stride is part of a pipeline. `prepare` makes the pipelines for each (material, geometry stream count) pair the model's draws use, counted against `MAX_MODEL_PIPELINES`.

- [ ] **Step 1: Write the failing tests** in `tests/attributes.rs`:
  - `a_fragment_reads_an_interpolated_attribute`: a square whose stream 0 is red at the left vertices and blue at the right, drawn with `return vec4f(fragment.attributes[0].rgb, 1.0)` and `attributes: 1`: red at the left edge, blue at the right, an even mix at the centre.
  - `a_vertex_hook_reads_an_attribute`: `material_vertex` returns `VertexOffset(vertex.attributes[0].xyz, vec2f(0.0))` with stream 0 = (0.5, 0, 0, 0): the square is drawn half a metre to the right.
  - `an_outline_hook_reads_an_attribute`: the outline's width comes from `vertex.attributes[1].x`; with 0 no outline pixel, with a width an outline pixel beside the square.
  - `shaders_reading_fewer_attributes_share_a_geometry` (Review Focus 1): three draws of one geometry with 3 streams, through shaders reading 2, 3, and 0: each shows its expected colour.
  - `a_scene_without_attributes_makes_the_pipelines_it_made`: `one_square()`'s pipeline count and allocation count are what they were before this layer (pin the numbers measured at Step 2).
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer attributes::` — Expected: FAIL (unknown field `attributes` in WGSL).
- [ ] **Step 3: Implement.** The assembler writes `CelestaVertexInput` and `CelestaVarying`'s extra fields and the copies between them and the prelude's arrays; everything else in the entry files stays static text.
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer` — Expected: PASS, every existing pixel test unchanged.
- [ ] **Step 5: Docs.** The plugin development guide (en, ja), `skills/celesta/references/plugins.md`, the handoff note's first section, and the turntable sample if an attribute makes its checker simpler (otherwise leave it).
- [ ] **Step 6: Commit** `feat(gpu-renderer): scene materials read custom vertex attributes`, then `docs: custom vertex attributes`.

---

## Layer 2: `scene/uv-morphs`

### Task 4: UV and attribute deltas in the protocol

**Files:**
- Modify: `crates/plugin/src/scene.rs` (`MorphTarget`), `crates/plugin/src/protocol.rs`

**Interfaces:**
- Produces: `MorphTarget.uvs: Vec<[f32; 2]>` (empty when the target leaves UVs alone) and `MorphTarget.attributes: Vec<Vec<[f32; 4]>>` (empty, or one inner `Vec` per stream of the geometry, each empty or one delta per vertex). `GeometryHeader.target_uvs: bool` and `target_attributes: u32` (a bit per stream that some target moves), both default.
- Payload: after a target's normal deltas, its UV deltas when `targetUvs` (zeros for a target without), then for each set bit its attribute deltas (zeros likewise).

- [ ] **Step 1: Failing tests** in `protocol.rs`: `uv_and_attribute_deltas_round_trip` (one target with UVs only, one with stream 1 only, one with neither); `a_model_without_them_encodes_as_before`.
- [ ] **Step 2: Run** `cargo test -p celesta-plugin deltas` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p celesta-plugin` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(plugin): morph targets for UVs and vertex attributes`.

### Task 5: The stream morph pass

**Files:**
- Create: `crates/gpu-renderer/src/scene_stream_morph.wgsl`
- Modify: `crates/gpu-renderer/src/scene.rs` (`invalid_scene`, `GeometryBuffers`, `DrawBuffers`, `ScenePipelines`, the frame's passes, `scene_buffer_bytes`)
- Test: `crates/gpu-renderer/src/tests/attributes.rs`

**Interfaces:**
- Consumes: Task 4's deltas; the frame's morph pairs already in `frame_data` (`[target, weight bits, 0, 0]` per non-zero weight) and `SkinParams.counts` (first pair, pair count).
- Produces: one compute pipeline, `cs_stream_morph`, that treats a stream as `width` floats a vertex: bindings `base: array<f32>` (read), `deltas: array<f32>` (read, element `(target × vertices + vertex) × width`), `morphed: array<f32>` (read-write) in group 0; the frame's `frame` and a dynamic `params` (`vertices`, `width`, first pair, pair count) in group 1. Four storage buffers.
- `GeometryBuffers.morph_uvs: Option<wgpu::Buffer>`, `morph_attributes: Option<wgpu::Buffer>` (all streams' deltas interleaved as the base is; zeros for streams no target moves). `DrawBuffers.uvs` and `DrawBuffers.attributes: Option<wgpu::Buffer>`: a draw's own morphed copy per instance, made only for a geometry that has such deltas; the colour pass binds it in place of the geometry's.
- The pass runs after skinning and before the shadow map, once per queued draw and stream kind that has deltas, also when every weight is zero (the copy must hold the rest values).

- [ ] **Step 1: Write the failing tests:**
  - `a_uv_morph_moves_the_texture`: a square textured half red, half blue, with a target shifting every `u` by 0.5: weight 0 shows red at the left, weight 1 blue at the left.
  - `an_attribute_morph_changes_what_the_material_reads`: stream 0 black, a target adding (1, 0, 0, 0): weight 0.5 draws half red.
  - `zero_weights_draw_the_rest_values` (Review Focus 2).
  - `two_members_of_one_model_morph_their_own_uvs` (Review Focus 2), in a space, following `tests/space.rs`.
  - `stream_deltas_are_checked` (Review Focus 4, 5): wrong lengths, deltas for a stream the geometry lacks, a NaN, and a delta buffer past `largest_buffer`, each refused naming the geometry and target.
  - `a_scene_without_stream_morphs_runs_no_such_pass`: `one_square()`'s allocation count is unchanged.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer attributes::` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer` — Expected: PASS.
- [ ] **Step 5: Docs** as in Task 3, second section of the handoff note.
- [ ] **Step 6: Commit** `feat(gpu-renderer): morph UVs and vertex attributes`, then `docs: UV and attribute morph targets`.

---

## Layer 3: `scene/deformers`

### Task 6: Deformers in the protocol

**Files:**
- Modify: `crates/plugin/src/scene.rs`, `crates/plugin/src/protocol.rs`

**Interfaces:**
- Produces: `pub const MAX_SCENE_DEFORMERS: usize = 8;` `pub const MAX_DEFORMER_STREAMS: usize = 4;` `SceneDeformer { name: Option<String>, wgsl: String, streams: u32 }`; `SceneModel.deformers: Vec<SceneDeformer>`; `Geometry.deformer: Option<u32>` and `Geometry.deformer_streams: Vec<Vec<[f32; 4]>>`. Header keys default; the streams follow the attribute streams in the payload.

- [ ] **Step 1: Failing tests:** `deformers_round_trip`; `a_model_without_deformers_encodes_as_before`.
- [ ] **Step 2: Run** `cargo test -p celesta-plugin deformer` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p celesta-plugin` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(plugin): scene deformers`.

### Task 7: Checking a deformer

**Files:**
- Create: `crates/gpu-renderer/src/scene_deformer.rs`, `scene_deform_prelude.wgsl`, `scene_deform_entry.wgsl`
- Modify: `crates/gpu-renderer/src/scene_skin.wgsl` (only to share text with the prelude, if that is cleaner than a copy), `crates/gpu-renderer/src/wgsl.rs` if a check needs a new allowance

**Interfaces:**
- Produces: `pub(crate) fn check_deformer(wgsl: &str, streams: u32) -> Result<naga::Module, String>`, as `check_material` is: the prelude, the author's code, the entry point; refused for an entry point, a binding, an override, a `celesta`-prefixed name, a redeclared predeclared name, more than `MAX_SHADER_BYTES`, more than 4 streams, or no `deform`; errors located as `{line}:{column}` in the author's code.
- For deformer authors (the prelude):

```wgsl
struct DeformVertex {
    position: vec3f,            // morphed, in the geometry's space
    normal: vec3f,
    tangent: vec4f,             // xyz, and the bitangent's sign in w
    joints: vec4u,              // all 0 without a skin
    weights: vec4f,
    streams: array<vec4f, 4>,   // the geometry's deformer streams; 0 past its count
};
struct Deformed { position: vec3f, normal: vec3f, tangent: vec3f };
// The skin's matrix for a joint: the identity without a skin.
fn joint_matrix(joint: u32) -> mat4x4f
// The built-in four-joint linear blend, to fall back on.
fn linear_blend(vertex: DeformVertex) -> Deformed
// The author defines:
fn deform(vertex: DeformVertex) -> Deformed
```

- Bindings are the skinning pass's own eight. The skin-vertex buffer of a geometry with a deformer is `joints, weights, streams[n]` per vertex (`32 + 16n` bytes), declared by the assembled code for the deformer's `n`.

- [ ] **Step 1: Failing tests** in `scene_deformer.rs`: `a_deformer_that_calls_linear_blend_is_accepted`; `deformers_are_refused_as_materials_are` (each refusal above, asserting the line number for a syntax error on line 2); `the_stream_count_is_limited`.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer scene_deformer` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the same — Expected: PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): check scene deformers`.

### Task 8: Deforming

**Files:**
- Modify: `crates/gpu-renderer/src/scene.rs` (`invalid_scene`, `LoadedScene::load`, `ScenePipelines`/model pipelines, the skinning pass)
- Test: `crates/gpu-renderer/src/tests/deformers.rs` (new)

**Interfaces:**
- Consumes: Tasks 6 and 7.
- Produces: one compute pipeline per deformer of a model, made at load and cached by the WGSL's digest as shaders are; the skinning pass sets a draw's deformer pipeline when its geometry names one, else the built-in.

- [ ] **Step 1: Write the failing tests:**
  - `a_deformer_replaces_the_blend`: `skinned_square()` with a deformer returning `vertex.position + vec3f(0.5, 0.0, 0.0)`: drawn half a metre right; without it, where it was.
  - `linear_blend_equals_the_built_in`: a deformer that returns `linear_blend(vertex)` draws the same bytes as no deformer, on a skinned and morphed square.
  - `a_deformer_reads_its_streams`: stream 0 holds an offset per vertex.
  - `a_deformer_without_a_skin` (Review Focus 3).
  - `deformer_models_are_checked`: a geometry naming deformer 3 of 1; stream counts that differ from the deformer's (`"geometry 0 has 1 deformer streams, but deformer 0 reads 2"`); more than 8 deformers; broken WGSL (`"deformer 0 (name): 2:…"`).
  - `the_shadow_map_and_outline_follow_the_deformed_vertices`: the deformed square's shadow falls where it is drawn.
  - `a_scene_without_deformers_makes_no_deformer_pipeline`.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer deformers::` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer`, `cargo test -p celesta-plugin -p celesta-plugin-host -p celesta-plugin-turntable`, and `cargo clippy --workspace --all-targets -- -D warnings` — Expected: PASS, clean.
- [ ] **Step 5: Docs** as in Task 3, third section of the handoff note; the guide gets a short deformer example (a dual-quaternion blend).
- [ ] **Step 6: Commit** `feat(gpu-renderer): deformers written by the plugin`, then `docs: scene deformers`.

---

## After the last task

- Run the VRM plugin's suite (`cargo test --manifest-path plugins/Cargo.toml -p celesta-plugin-vrm`): it uses none of the additions and must be unchanged.
- One fresh review of the three layers together, then the pull requests, each with the pixels of one test scene as its picture where it draws something new.
