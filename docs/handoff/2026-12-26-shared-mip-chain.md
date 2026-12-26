# One mip chain for layers, meshes, and scenes

Part of #701 ("One CPU mip generator"). Layer images (`texture.rs`), 2D
plugin meshes (`mesh.rs`), and 3D plugin scenes (`scene.rs`) each had their
own mip loop. The mesh and scene loops dropped the last row or column of
every level with an odd side, so a small texture lost its right and bottom
edges.

## Specification

- `texture.rs` has the one chain, `mips_below`: sizes halve rounding down to
  1x1. `box_mips` is that chain by `box_downscale`.
- Every path takes its blocks from `resample::box_span`, so the last row or
  column of an odd side folds into its neighbour, as layer images already
  did. `resample::reduce_blocks` is the loop over those blocks.
- What a block averages to stays each path's own:
  - layers: bytes as they are, color weighted by alpha;
  - meshes: premultiplied bytes, each channel plainly;
  - scenes: sRGB in linear light in `f32`, weighted by alpha or not by the
    texture's `Coverage`, then `fill_transparent`; linear data (normals,
    masks) plainly.
- The GPU chain for video frames (`video_mip.wgsl`) already used the same
  partition and is unchanged.

## What changes

- A level made from one with two even sides has the same bytes, apart from
  the color of fully transparent texels in a scene's cut-out texture: that
  is filled from the coarser levels, which may be odd.
- Layer (2D) mip levels do not change.
- Scene levels made from one a single texel wide or high can differ by 1 in
  a byte: two texels are summed once rather than twice, which rounds
  differently in `f32`. It was 57 of 3,145,728 bytes over every pair of
  channel values, all in sRGB textures.
- Mesh textures with a clear outside do not change: each level's outermost
  ring, where the folded texels go, is cleared.
- Folding weighs the last block's three texels equally, so an odd level is
  still stretched by up to one texel. A filter weighted by exact overlap
  would remove that, but would change layer images too.

## Checks

- `odd_sized_mips_keep_the_last_row_and_column` (`scene.rs`) and
  `odd_sized_mips_keep_the_last_column` (`mesh.rs`) failed before the change:
  the levels were black and clear.
- A harness, not committed, compared the old and new functions over 289 sizes
  (sides from 1 to 128) with opaque, cut-out, near-tie, and random pixels.
- Before and after renders on lavapipe, in squares 1/2 to 1/16 the texture's
  size. With a 512x512 texture nothing differs. A photo at 511x511 or 333x333
  differs by at most 4 levels. A texture with a thin red frame differs by up
  to 56 levels in a scene and 102 in a mesh, along the right and bottom edges,
  mostly at 1/8 and smaller.
- Time for the whole chain of a 2048x2048 random texture, median of 9 on a
  shared 4-CPU VM: meshes 15.6 ms before and 19.4 ms after; scenes 57.6 to
  61.1 ms before and 53.8 to 58.2 ms after. It is spent once, when a model
  loads.
- `cargo fmt --all --check`, workspace clippy with `-D warnings`, and nextest
  for `celesta-renderer`, `celesta-gpu-renderer`, and `celesta-mcp` with
  `CELESTA_REQUIRE_GPU=1` (lavapipe). No existing test's expected image
  changed.
