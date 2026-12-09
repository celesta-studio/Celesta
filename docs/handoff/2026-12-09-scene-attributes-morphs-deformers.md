# Scene vertex attributes, UV morphs, and deformers

What the MMD plugin design's Celesta additions 1 to 3 added to scene
content (`docs/superpowers/specs/2026-12-09-mmd-plugin-design.md`). None
names MMD; each extends protocol 1 in place, and a scene that uses none of
them is drawn through the pipelines and passes it was.

## Custom vertex attributes

- **Protocol.** `Geometry.attributes`: up to `MAX_VERTEX_ATTRIBUTES` (6)
  streams of `[f32; 4]` per vertex. `SceneShader.attributes`: how many the
  shader reads. The geometry header's `attributes` counts the streams,
  which follow the weights in the payload. Both keys are left out at zero.
- **Why six.** Each stream the shader reads is a vertex buffer of its own
  (slots 2 and up, beside the skinned vertices and the texture
  coordinates), so that a pipeline depends on the shader's count alone and
  not on how many streams the geometry happens to have. WebGPU's default
  is 8 vertex buffers. The design said eight streams; interleaving them in
  one buffer would have put the geometry's count in every pipeline's key.
- **Checks** (`invalid_scene`): the count, each stream's length and
  finiteness, a shader's count, and that a draw's geometry has at least
  the streams its material's shader reads.
- **Upload.** One buffer per geometry, stream after stream
  (`GeometryBuffers.attributes`); a draw binds stream `k`'s range to slot
  `2 + k` for each `k` the shader reads.
- **The material interface.** `Vertex.attributes` and `Fragment.attributes`
  are `array<vec4f, 6>`, zero past the shader's count. The vertex input
  and varying structs, and the functions that read and fill their streams,
  are written per material by `scene_material.rs`'s `entry_streams`
  (locations 4 and up); the rest of the entry code stays one file.
- **The shadow map** reads positions only, so attributes do not reach it.

## Morph targets for UVs and attributes

- **Protocol.** `MorphTarget.uvs` and `MorphTarget.attributes` (entry `k`
  for stream `k`), each empty where the target leaves the stream alone. The
  geometry header's `targetStreams` has a bit mask per target (bit 0 the
  UVs, bit `1 + k` stream `k`), left out when no target moves any; a
  target's offsets for them follow its normals in the payload, and only
  those it moves are sent. Unlike normals, nothing is padded with zeros:
  few targets move UVs, and a row each for every target would be most of
  a model's bytes.
- **Storage.** `StreamDeltas`: one buffer of rows (a row is one offset per
  vertex) for the UVs and one for the attribute streams, with a table from
  (target, stream) to the row, and the streams some target moves.
- **The pass.** The skinning pass binds eight storage buffers, WebGPU's
  default limit, so these streams are morphed by a second compute
  pipeline in the same pass (`scene_stream_morph.wgsl`): three storage
  buffers (rest values, rows, the result) and the frame's. It reads a
  stream as `width` floats a vertex, so the UVs (2) and an attribute
  stream (4) share it. Its parameters are `SkinParams`-shaped slots after
  the draws' in the same buffer, and its morph pairs (a row's first
  element and a weight) follow the draws' in `frame_data`.
- **Per draw.** A draw of a geometry with such offsets has its own copy of
  the UVs, and of the attribute buffer, per instance (`DrawBuffers`), as
  it has its own skinned vertices: two members of one model morph apart.
  The pass runs for every stream a target moves, also when every weight
  is zero, since the draw reads its copy. The colour pass binds the copy
  for the UVs and for each moved stream, and the geometry's buffer for
  the streams no target moves.
- **Checks.** Lengths, finiteness, and that a target moves no stream the
  geometry lacks (`invalid_scene`); `scene_buffer_bytes` counts the rows,
  and `skinned_bytes` each draw's copies.

## Deformers

- **Protocol.** `SceneModel.deformers` (`SceneDeformer { name, wgsl,
  streams }`, at most `MAX_SCENE_DEFORMERS`, 8); `Geometry.deformer` names
  one, and `Geometry.deformer_streams` are its streams (at most
  `MAX_DEFORMER_STREAMS`, 4, and exactly as many as the deformer states).
  The streams follow the attribute streams in the payload.
- **Checking** (`scene_deformer.rs`'s `check_deformer`), as a material is:
  the skin vertex struct written for the stream count, the prelude
  (`scene_deform_prelude.wgsl`), the author's code, the entry point
  (`scene_deform_entry.wgsl`); naga before any pipeline; no entry point,
  binding, override, `celesta` name, or redeclared built-in; errors as
  `deformer {i} ({name}): {line}:{column}: …`. Everything the prelude
  declares for itself is `celesta_`-prefixed, the entry point too; the
  interface is `DeformVertex`, `Deformed`, `joint_matrix`, `linear_blend`,
  `deform`. The deformer's own functions may not use a global variable at
  all (naga's `Expression::GlobalVariable` in a function of the author's
  range): the frame's buffer holds every member's matrices in a shared
  space, and a write to another vertex would race.
- **The same as the built-in where it says so.** `joint_matrix` clamps to
  the skin's last joint (its count is `SkinParams.flags.w`, which the
  built-in shader does not read); `linear_blend` divides the position by
  the `w` the weighted matrices give, since the built-in keeps that `w`
  for the projection to divide by.
- **Running.** A deformer is a second pipeline for the skinning pass, over
  the same two bind group layouts: the entry point morphs as
  `scene_skin.wgsl` does and calls `deform` where the blend is. The
  streams are packed after each vertex's joints and weights in the skin
  vertex buffer (`32 + 16n` bytes), so the pass stays at eight storage
  buffers; a geometry with a deformer and no joints has that buffer too,
  its joints and weights zero, and `joint_matrix` is then the identity.
  Pipelines are cached by the WGSL's digest and stream count
  (`ScenePipelines::deformer`), held by the models loaded with them.
- **What follows.** Everything after skinning reads the same skinned
  vertices: the shadow map, the surface and outline passes.
- **`LoadedScene.model` is boxed**, so that `LoadedModel`'s variants stay
  near each other in size.

## Not done

- A material's cull face (the design's addition 6) waits for the order
  MikuMikuDance itself draws edges in: the compatible players disagree.
- CI proves these on lavapipe (Vulkan). No workflow runs WARP (DX12).
