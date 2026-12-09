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
