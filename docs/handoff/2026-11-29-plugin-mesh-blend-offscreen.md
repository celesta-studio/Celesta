# Plugin meshes: blends, offscreen groups, clear edges, mask sources (2026-11-29)

Mesh plugins can now ask for more than `normal`, `additive`, and
`multiplicative`: color blends with an alpha operator, offscreen groups
composited as one, textures that read clear outside [0, 1], and masks made
of ordered mask and dodge sources with alpha thresholds. The design, its
formulas, and the reasons are in
`docs/superpowers/specs/2026-11-29-plugin-mesh-blend-offscreen-design.md`;
this note says what landed and how it was checked.
`2026-11-01-plugin-system.md`'s "Meshes" section is updated to match.

## The model

- **Blends** (`MeshBlend`): `Blend { color, alpha }`, or today's
  `Additive` and `Multiplicative`. Twenty color blends (`MeshColorBlend`:
  the 17 of `BlendMode`, plus `addGlow`, `linearBurn`, `linearLight`) and
  five alpha blends (`MeshAlphaBlend`: `over`, `atop`, `out`, `conjoint`,
  `disjoint`). The result is `X·B(Cs, Cb) + Y·Cs + Z·Cb` with alpha
  `X + Y + Z`, on straight colors clamped to [0, 1]; where the source's
  alpha is 0 the backdrop is kept.
- **Groups** (`MeshModel::groups`, `MeshGroup { parent, blend, mask }`,
  `MeshInfo::group`): a group's members draw on a clear canvas of their
  own, which is composited onto the parent's with the group's colors,
  opacity, mask, and blend. Parents come before their groups, nesting is
  at most 8 deep, and a group's drawn members must be contiguous among
  the frame's drawn meshes. A frame's `groups` (`GroupState`) sets their
  visibility, opacity, and multiply and screen colors; a group the frame
  does not list draws as visible, opaque, uncolored.
- **Clear edges** (`MeshTexture { source, outside }`,
  `TextureOutside::{Edge, Clear}`): `clear` samples as transparent outside
  [0, 1], through a one-texel clear ring added on the CPU and cleared on
  every mip level, not `ClampToBorder`. The mip chain stops before a
  level under 3 texels a side, which would be all ring: a thin texture
  minified further samples the last level kept instead of vanishing.
- **Mask sources** (`MeshMask { sources, inverted }`, `MaskSource { target,
  mode, threshold }`): coverage starts at 0 if any source masks, else at 1;
  each source in order adds its alpha (mask) or removes it (dodge),
  thresholded to 0 or 1 when it has a threshold. `MeshMask::meshes` builds
  today's union. A source may name a group: that is in the wire format,
  and refused when drawn (`masks by groups are not drawn yet`).

`MeshInfo`, `MeshModel`, `MeshFrame`, `MeshMask`, `MeshGroup`, and
`GroupState` implement `Default`. This breaks `celesta-plugin`'s Rust API
(`MeshModel::textures`, `MeshInfo::mask`, and `MeshInfo::blend` changed
type; `MeshBlend` and `MeshMask` are no longer serde types, and
`MeshMask` is no longer `Eq`), not the wire.

## The wire

The protocol stays version 1. `blend` is a string as before, or
`{ "color", "alpha" }`; a mask is `{ meshes, inverted }` as before, or
`{ sources: [{ mesh | group, mode?, threshold? }], inverted? }`; textures
gain `outside`, meshes `group`, models `groups: [{ parent?, blend?,
mask? }]`, frames `groups: [{ index, visible, opacity, multiply, screen
}]`. Today's messages decode to the same values, and what today's form can
carry is encoded in it, so a plugin that uses none of the new features
sends what it sent before.

An older Celesta fails to decode an object `blend` or a mask with
`sources` (a clear error), but ignores `outside`, `group`, and `groups`,
so it would draw a plugin that uses them wrong. The guard is the
manifest's `celesta` range: `scripts/plugins/build.mts` writes it from
the Celesta it builds against. That leaves out the released 0.10.0 only
once the workspace's version is past it; at `0.10.0` the range it writes
(`>=0.10.0, <0.11.0`) includes 0.10.0, which lacks these fields. A plugin
built by hand must declare such a range too.

## The renderer

`crates/gpu-renderer/src/mesh.rs`, `mesh.wgsl`, and `blend.wgsl` (the blend
functions, moved from `layer.wgsl` and shared by both shaders):

- Blends that equal a GPU blend state on premultiplied color (`normal`,
  `screen`, and `exclusion` over; `normal` and `screen` atop; any `out`;
  `addGlow` over; `multiply` atop, which is `multiplicative`) draw in
  batched runs as before. Any other blend copies the canvas under the
  mesh's bounds into a backdrop texture (columns widened with
  `compositor.rs`'s `aligned_copy_columns`) and draws through the formula
  in `fs_formula`. A mesh with no texel on the canvas is skipped.
- Groups are a stack of canvases bounded to their drawn members' bounds,
  kept with the renderer and reused across frames. A canvas that does not
  fit replaces the largest kept one, so the renderer keeps no more of them
  than a frame has groups open at once. A group nothing drew on this frame
  composites nothing (its canvas would still hold an earlier frame's). A view uniform maps a
  group canvas's clip space onto the layer's, so masks, built in the
  layer's coordinates, line up. A group canvas can hold color beyond its
  alpha (additive members add color without alpha); composited by a color
  and alpha blend's fixed-function state, it is first taken as the formula
  takes a source (nothing without alpha, color clamped to alpha), so both
  paths keep the backdrop where the group has no alpha. `additive` and
  `multiplicative` groups composite the canvas as it is.
- Masks are one R8 canvas per distinct mask, as before; each source draws
  with a blend state (`One, OneMinusSrc` to mask, `Zero, OneMinusSrc` to
  dodge) and its threshold in `fs_mask`, read from a storage array by the
  draw's instance.
- New refusals, as `InvalidPluginContent`: a group or mask source out of
  range, a parent that is not an earlier group, groups nested more than 8
  deep, a threshold outside [0, 1]; a frame that lists a mesh or a group
  twice, a group state that is not finite, a group whose drawn meshes are
  not drawn together; a mask by a group.

## The Inochi2D plugin

The Inochi2D plugin prototype these features were made for
(`2026-11-29-inochi2d-prototype.md`) moved onto them: composites are
groups, blends follow the Inochi2D 0.8.7 runtime, masks keep each source's
threshold and mode, and textures are `clear` without padding. Midori's eyes
now draw open with their irises, and its hair highlights (LinearDodge,
drawn as `screen`) no longer blow out to white. The plugin then left this
repository for
[celesta-studio/celesta-plugin-inochi2d](https://github.com/celesta-studio/celesta-plugin-inochi2d),
with its history.

## Checks

On macOS 26 on Apple silicon (Metal):

- `cargo test --workspace`; `crates/gpu-renderer/src/tests/plugin_mesh.rs`
  draws through a fake provider: all twenty color blends over opaque and
  translucent backdrops against the formula; each alpha blend; each
  fixed-function blend against the formula path within one 8-bit step;
  color without alpha under a formula mesh; formula meshes off the canvas;
  ordered mask and dodge sources, and thresholds 0, 0.5, 1, and none;
  clear edges at full size, rotated 45°, and minified; group opacity,
  nesting, colors, mask, and a formula blend, a hidden group whose members
  still mask, and group canvases bounded to their members; groups nested
  in a hidden, transparent, or off-canvas group; a group left empty after
  a frame that drew in it; group canvases not piling up as bounds grow; an
  empty mask hiding its mesh as it did before; canvases reused across
  frames. `mesh.rs`'s unit tests cover the refusals above.
- `celesta-plugin`'s protocol tests: today's messages decode to today's
  values, today's forms are encoded when they fit, and groups and mask
  sources round-trip.
- The plugin's `cargo test` and its `check` example with Aka and Midori (76
  and 81 meshes, 3 and 1 groups at the time; 60 frames equal in and out of
  order).
- Aka and Midori exported before and after, compared by eye (local
  models, not in the repository).
