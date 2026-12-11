# What a scene material's vertex stage hands its fragment stage

## Why

A scene material's fragment functions read the fragment Celesta makes for
them: a position, a renormalised normal and tangent, texture coordinates,
and the geometry's attribute streams. Nothing a material works out for a
vertex reaches its fragments.

Some formats are drawn by renderers that shade at the vertices.
MikuMikuDance works out a sphere map's texture coordinate and the specular
highlight for each vertex and interpolates them. Worked out at each pixel
instead, from the renormalised normal, they differ wherever a model's
normals turn sharply between two vertices: a bright line down the middle
of a face that MikuMikuDance does not draw. The renormalised normal cannot
be turned back into the interpolated one, so a plugin could not follow
such a renderer.

## What

A material may define

```wgsl
fn material_varyings(vertex: Vertex) -> array<vec4f, 4>
```

Celesta calls it for each vertex, with the vertex `material_vertex` sees
(in world space, before any offset), and interpolates the four vectors
across the triangle. The fragment functions of the surface pass and of the
outline pass read them as `fragment.varyings[k]`. They are interpolated as
they are: nothing is renormalised.

A material that does not define the function reads zeros, and its
pipelines are what they were: the four varyings are made only for a
material that defines it, at the locations after its attribute streams
(`scene_material.rs`'s `entry_streams`). With six attribute streams and
the four, a material has fourteen varyings, within WebGPU's sixteen.

Nothing in the protocol changes: the function's presence in the WGSL says
it all, as an outline's functions do.

## Decisions

- **A function of its own, not a field of `VertexOffset`.** Materials
  build `VertexOffset` by position, so a new field would break each one.
- **Four vectors, fixed.** The count is part of the function's type, so a
  material cannot get it wrong in a way the checker has to explain, and
  four leaves room beside six attribute streams.
- **The same values in both passes.** One function serves the surface and
  the outline; a material that wants different values for its outline can
  tell by what its outline functions read.
- **The vertex before its offset.** `material_vertex` and
  `material_varyings` read the same vertex, and neither sees the other's
  result.

## Checks

- `scene_material.rs`: the varyings follow the attribute streams only for
  a material that defines the function; a wrong return type names the
  interface.
- `tests/varyings.rs` (drawn): a fragment reads the interpolated values;
  a material without the function reads zeros; the values arrive beside
  an attribute stream; the outline reads them too. Passing zeros in place
  of the varyings turns three of the four red.
- `cargo test -p celesta-gpu-renderer`: 568 passed.
