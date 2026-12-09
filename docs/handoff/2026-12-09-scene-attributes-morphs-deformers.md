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
