# Plugin meshes: blend modes, offscreen groups, and clear borders

Date: 2026-11-29. Extends the 2D meshes of content plugins
(`docs/handoff/2026-11-01-plugin-system.md`).

## Why

2D puppet formats draw their parts with more than Celesta's meshes can
express today. The Inochi2D prototype (`plugins/inochi2d`,
`docs/handoff/2026-11-29-inochi2d-prototype.md`) works around each gap in
the plugin, and the workarounds either cost fidelity or should not be the
plugin's job:

- **Blend modes that read what is below.** Puppets use Screen, Overlay,
  Lighten and the rest of the separable and non-separable modes, and
  "clip to what is below" modes (Inochi2D's ClipToLower and
  SliceFromLower). Mesh blending today is GPU fixed-function: normal,
  additive, multiplicative. Midori's hair highlights (LinearDodge, which is
  Screen) blow out to white when drawn additively.
- **Offscreen groups.** A puppet groups parts (an Inochi2D Composite) that
  are drawn onto a canvas of their own and then composited as one: with the
  group's opacity, multiply and screen colors, blend mode, and mask. Group
  opacity over overlapping parts cannot be expressed per mesh; the
  prototype flattens composites and warns.
- **Sampling outside a texture.** Inochi2D samples outside a texture as
  transparent (`CLAMP_TO_BORDER`, border 0), and its meshes' UVs reach past
  [0, 1]. Celesta clamps to the edge texel, which smeared edges into streaks
  and blocks; the prototype pads every texture with a clear border.
- **Hard-edged masks.** Inochi2D clips at mask alpha > threshold (0.5 by
  default); Celesta's masks use the alpha as coverage.

The core stays generic: nothing here names a format. Each is a feature any
2D mesh plugin can use, defined by the standard formulas below, and each
plugin maps its format onto them.

## Goals

- Mesh and group blending defined as one formula: a **color blend** (what
  color the overlap takes) and an **alpha blend** (how much of source,
  backdrop, and overlap remain), the model of the W3C Compositing and
  Blending spec and of `KHR`/`NV_blend_equation_advanced`.
- Color blends: the 17 the composition's `BlendMode` already has (the same
  formulas, `celesta_composition::blend`), plus `addGlow`, `linearBurn`,
  `linearLight`.
- Alpha blends: `over`, `atop`, `out`, `conjoint`, `disjoint`.
- The two fixed-function blends meshes have today (`additive`,
  `multiplicative`, on premultiplied color) stay, as compatible blends.
- Offscreen groups that nest, each composited with opacity, multiply and
  screen colors, a blend, and a mask; opacity and colors per frame.
- A texture can be sampled as transparent outside [0, 1].
- A mask can clip at a threshold instead of by coverage.
- Meshes that use none of this draw as fast as today.

## Non-goals

- New blend modes for layers. The three added color blends are for meshes
  only; layers keep `BlendMode` as it is.
- Matching a format's own quirks beyond these formulas. Known differences
  that stay: a legacy fixed-function blend that is not one of the formulas
  (Inochi2D 0.8.7's ColorDodge without `KHR_blend_equation_advanced` is
  `DST_COLOR, ONE`, which is not color dodge; its Subtract and
  DestinationIn) is drawn as the nearest formula or normally, with a
  warning; the multiply/screen order stays Celesta's (multiply, then
  screen), while Inochi2D screens first; the difference shows only where a
  mesh sets both.
- The CPU reference renderer and `@celesta/web`, which refuse plugin
  content as before.
- A per-frame canvas for meshes frames (scene frames have one). A puppet
  that leaves its canvas is still clipped.
- 3D scene content.

## Anti-goals

- Format names in the core (crates, protocol, docs): `ClipToLower`,
  `Composite`, and the like stay in plugins.
- Slowing down models that use only normal, additive, and multiplicative
  meshes with no groups.
- A protocol break for existing plugins: a plugin that sends today's
  messages draws as today.

## Approaches

1. **Copy the backdrop before each mesh that reads it** (chosen). Meshes
   with fixed-function blends draw as today, batched. Before a mesh whose
   blend reads the backdrop, the pass ends, the canvas region under that
   mesh is copied, and the mesh is drawn with a shader that reads the copy
   and writes the blended result. Offscreen groups are a stack of canvases:
   entering a group starts a clear canvas, leaving it composites that canvas
   onto the one below through the same blending. Cost is paid only where a
   blend mode reads the backdrop. A mesh's own overlapping triangles all
   read the same copy, so where they overlap the later triangle wins, as on
   GPUs without coherent advanced blending.
2. **Draw each backdrop-reading mesh onto a canvas of its own, then
   composite it like a layer group.** Reuses group isolation almost as is,
   but costs a full canvas and a composite per such mesh, and changes how a
   mesh's own overlapping triangles combine (they would source-over each
   other first).
3. Rejected: reading the render target in the fragment shader
   (framebuffer fetch, rasterizer-order attachments) is not available on
   every backend wgpu targets; letting plugins draw pixels themselves gives
   up the same look on every platform and GPU, which is why meshes exist.

## The model

### Blending

A mesh or group has a `blend`, one of:

- `{ "color": <color>, "alpha": <alpha> }`, both optional (`normal`,
  `over`).
- `"normal"` (= `{ "color": "normal", "alpha": "over" }`), `"additive"`, or
  `"multiplicative"`: today's values, unchanged on the wire and in meaning.
  `additive` adds premultiplied color and keeps the canvas's alpha;
  `multiplicative` is `dst·src + dst·(1 − a)` and keeps the canvas's alpha.

The blended result, with the source's straight color `Cs` and alpha `as`
(after its multiply and screen colors, opacity, and mask), and the
backdrop's straight color `Cb` and alpha `ab`, in the stored (sRGB-encoded)
values as layer blending uses:

```text
color (premultiplied) = X·B(Cs, Cb) + Y·Cs + Z·Cb
alpha                 = X + Y + Z
```

`B` is the color blend; `(X, Y, Z)` the alpha blend:

| alpha | X | Y | Z |
| --- | --- | --- | --- |
| `over` | `as·ab` | `as·(1 − ab)` | `ab·(1 − as)` |
| `atop` | `as·ab` | 0 | `ab·(1 − as)` |
| `out` | 0 | 0 | `ab·(1 − as)` |
| `conjoint` | `min(as, ab)` | `max(as − ab, 0)` | `max(ab − as, 0)` |
| `disjoint` | `max(as + ab − 1, 0)` | `min(as, 1 − ab)` | `min(ab, 1 − as)` |

`over` with any color blend is W3C source-over with that blend mode, which
is what layers do. `atop` keeps the backdrop's coverage (the source shows
only where something is below); `out` removes the source's coverage from
the backdrop and draws nothing of its own.

**Premultiplied terms.** Where a weight carries the backdrop's or the
source's alpha as a factor (`over`, `atop`, `out`: `Z = ab·(1 − as)`; and
`Y = as·(1 − ab)` for `over`), the term is evaluated on the premultiplied
color instead (`Z·Cb = (1 − as)·cb`, `Y·Cs = (1 − ab)·cs`). This is the
same value wherever alpha is above 0, and keeps premultiplied color that
has no alpha of its own: `additive` keeps the canvas's alpha, so on a clear
canvas it leaves color with alpha 0 (a glow), which a straight-color
formula would erase when a later mesh or the group's composite reads it.
`conjoint` and `disjoint` weights do not factor this way; they use straight
colors, and such a glow under them is lost (accepted).

**Fixed-function equivalents.** A blend whose formula equals a GPU blend
state on premultiplied color draws with that state, batched, without a
backdrop copy: `normal`+`over` (`ONE, ONE_MINUS_SRC_ALPHA`), `screen`+`over`
(`ONE, ONE_MINUS_SRC_COLOR`; alpha `ONE, ONE_MINUS_SRC_ALPHA`),
`normal`+`atop` (`DST_ALPHA, ONE_MINUS_SRC_ALPHA`; alpha `ZERO, ONE`), any
color with `out` (`ZERO, ONE_MINUS_SRC_ALPHA`), `addGlow`+`over` (color
`ONE, ONE`; alpha `ONE, ONE_MINUS_SRC_ALPHA`). The builder may add others
that are exact. Tests compare the two paths within one 8-bit step.

Color blends: `normal`, `multiply`, `screen`, `overlay`, `darken`,
`lighten`, `colorDodge`, `colorBurn`, `hardLight`, `softLight`,
`difference`, `exclusion`, `hue`, `saturation`, `color`, `luminosity`,
`add` (`min(Cs + Cb, 1)`), as `BlendMode`; and

- `addGlow`: `Cs + Cb`, not clamped before compositing (the stored result
  clamps);
- `linearBurn`: `max(Cs + Cb − 1, 0)`;
- `linearLight`: `clamp(Cb + 2·Cs − 1, 0, 1)`.

Rust: `MeshBlend` becomes

```rust
pub enum MeshBlend {
    Blend { color: MeshColorBlend, alpha: MeshAlphaBlend },
    Additive,
    Multiplicative,
}
```

with `MeshBlend::NORMAL` and `Default` the normal blend. `MeshColorBlend`
is its own enum (the 17 plus three), not `BlendMode`, so layers do not gain
the three; `celesta-plugin` depends on serde only, so there is no
conversion from `BlendMode`. This is a breaking change to the crate's Rust
API (0.x), not to the wire.

### Offscreen groups

The model gains `groups`, each:

- `parent`: the group it is in, or none (the layer's canvas);
- `blend`: as above, used to composite the group's canvas onto its
  parent's;
- `mask`: optional, as a mesh's (below), clipping the group as one.

A mesh gains `group`: the group it is in, or none. A group's `parent` must
come earlier in the list than the group (so the tree has no cycles and
resolves in one pass).

A frame gains `groups`, one state per group it lists: `index`, `visible`,
`opacity`, `multiply`, `screen`. A group the frame does not list is drawn
with opacity 1, white multiply, black screen, visible.

**Drawing order** stays the frame's `meshes` list. A group is drawn where
its first member (a mesh in it or in a group under it) appears, and all of
its members must be contiguous in the list; otherwise the frame is
`InvalidPluginContent`. Walking the list: entering a group (and any groups
between it and the current one) pushes a clear canvas; a mesh outside the
current group pops (composites) groups until its own is current.

**Compositing a group** onto its parent: the group's canvas, premultiplied,
is the source, after the group's multiply and screen colors (on its color,
as a mesh's are on its texture) and its opacity and mask; then its blend.
A hidden group, or one with opacity 0, draws nothing and skips its
members, but its members still mask (a mask's visibility never matters, as
today).

**Masks inside groups** reference meshes anywhere in the model; a mask is
the masking meshes' texture alpha at their positions on the layer's canvas,
whatever group they are in, as today. Every canvas in the stack is the
layer canvas's size and position, so masks line up.

### Clear borders

A mesh texture gains `outside`: `"edge"` (today: clamp to the edge texel)
or `"clear"` (transparent outside [0, 1], as `CLAMP_TO_BORDER` with a
border of 0, including when filtering across the edge). Default `"edge"`.

Not with wgpu's `ClampToBorder`, which needs
`ADDRESS_MODE_CLAMP_TO_BORDER` that not every backend has. Acceptance:

- At full size (no minification), equal to clamp-to-border bilinear
  sampling: past the edge the texture fades to clear over one texel, then
  is clear.
- Minified (mip levels), no edge texel is smeared past the edge by more
  than one texel of the level sampled; exactness to a per-level
  clamp-to-border is not required (the format that needs this, Inochi2D,
  samples without mipmaps).

How is the builder's: a one-texel clear border at the base level with UVs
remapped is exact at full size; padding the base for every mip level is
not feasible (a level-k footprint needs `2^k` base texels, up to the
texture's own size), so minified sampling needs a shader-side fade or a
bounded padding with a capped mip chain.

### Mask thresholds

A mask (a mesh's or a group's) gains `threshold`, optional, in [0, 1].
Without it, a masking mesh contributes its texture alpha as coverage
(today). With it, each masking mesh contributes 1 where its texture alpha
is greater than the threshold and 0 elsewhere, so the mask's edges are
hard (0: wherever the texture is not clear; 1: nowhere). `inverted`
applies after.

## Wire format

Protocol version stays 1; every field is optional and defaults to today's
behavior, so old plugins' messages decode as before and old Celesta ignores
nothing a plugin needs unless the plugin uses the new fields.

- `opened` (meshes): `textures[i].outside`; `meshes[i].blend` as a string
  (today) or `{ color, alpha }`; `meshes[i].group`;
  `meshes[i].mask.threshold`; `groups: [{ parent?, blend?, mask? }]`.
- `frame` (meshes): `groups: [{ index, visible, opacity, multiply, screen }]`.
- A plugin that uses the new fields needs a Celesta that has them: its
  manifest's `celesta` range starts at the release that ships this
  (`docs/handoff/2026-11-06-plugin-celesta-range.md`). An older Celesta
  given the object form of `blend` refuses the model (it fails to decode),
  which is the right failure.

Validation, as `InvalidPluginContent`:

- When the model loads (`invalid_model`): group and mesh `group` indices in
  range, parents earlier than their groups, mask thresholds finite and in
  [0, 1], mask mesh indices in range (as today).
- Per frame (beside today's checks in `plugin_texture`): group states
  listing groups the model has, each once, with finite numbers; each
  group's members contiguous in the frame's order.

## The renderer

`crates/gpu-renderer/src/mesh.rs`, `mesh.wgsl`:

- Masks are built as today (one R8 canvas per distinct mask set and
  threshold), before drawing.
- The draw walks the frame's meshes, batching runs of meshes that blend
  with fixed function (`additive`, `multiplicative`, and the fixed-function
  equivalents above) into one pass, as today.
- A mesh with any other blend: end the pass, copy the current canvas's
  region under the mesh's bounds (clamped to the canvas, rounded out to
  whole texels) into a backdrop texture, and draw the mesh with a pipeline
  whose fragment shader samples the backdrop at its own pixel, applies the
  formula, and writes the result with blending off.
- Groups: a canvas stack, pooled per frame. Compositing a group is drawing
  a quad of the group's bounds (or the whole canvas) through the same
  blend path, with the group's colors, opacity, and mask.
- The blend functions come from `layer.wgsl`'s (shared, not copied), with
  the three new ones added beside them.
- Canvases stay `Rgba8Unorm` (the plugin canvas's format today); the
  formula runs in float in the shader.

Left to the builder: the backdrop copy's pooling and sizing; whether group
canvases are bounded to their members' bounds; batching across groups; how
`layer.wgsl`'s functions are shared (an include, a common module).

## The Inochi2D plugin

`plugins/inochi2d` moves its workarounds onto the core. The reference is
the Inochi2D 0.8.7 runtime (`inSetBlendModeLegacy` and the
`KHR_blend_equation_advanced` path in `core/nodes/common.d`), not Inox2D's
OpenGL renderer, which differs for LinearDodge (`ONE, ONE`) and
SliceFromLower (a reverse subtract).

- Composites become groups: blend, opacity, tint as multiply, screen tint
  as screen, masks.
- Blend modes, each exact against 0.8.7 unless marked:

  | Inochi2D | Mesh blend | 0.8.7 |
  | --- | --- | --- |
  | Normal | `normal` | `ONE, ONE_MINUS_SRC_ALPHA` |
  | Multiply | `multiplicative` | `DST_COLOR, ONE_MINUS_SRC_ALPHA` (legacy); the advanced path's W3C multiply equals it over an opaque backdrop |
  | Screen, LinearDodge | `screen` | `ONE, ONE_MINUS_SRC_COLOR` (alpha `ONE, ONE_MINUS_SRC_ALPHA` for LinearDodge) |
  | AddGlow | `addGlow` | color `ONE, ONE`, alpha `ONE, ONE_MINUS_SRC_ALPHA` |
  | ClipToLower | `{ alpha: "atop" }` | `DST_ALPHA, ONE_MINUS_SRC_ALPHA` |
  | SliceFromLower | `{ alpha: "out" }` | `ZERO, ONE_MINUS_SRC_ALPHA` |
  | Overlay, Darken, Lighten, ColorDodge, ColorBurn, HardLight, SoftLight, Difference, Exclusion | their color blends | the advanced path (W3C); without the extension 0.8.7 draws some of them differently or normally |
  | Subtract, Inverse, DestinationIn | `normal`, with a warning | no formula here |

- Inox2D's `BlendMode` reads seven of these and turns every other value
  into Normal, so the plugin reads each node's `blend_mode` from the
  puppet's JSON itself, by node UUID (my call; it moves into the Inox2D
  fork when there is one).
- Textures `outside: "clear"`; the padding goes.
- Masks with Inochi2D's threshold (`Masks::threshold`, default 0.5);
  mixed mask and dodge sources keep their warning.

## Checks

- `celesta-plugin`: round trips of every new field; old messages decode to
  today's values; bad indices, thresholds, and group orders are refused.
- `celesta-gpu-renderer` (`src/tests/plugin.rs`, fake provider): each color
  blend with `over` against `celesta_composition`'s `BlendMode::blend`
  (and the three new formulas) on a few pixels, opaque and translucent
  backdrop; each alpha blend against the table; nested groups with opacity
  over overlapping members (not equal to per-mesh opacity); a group's mask;
  an `additive` glow (color with alpha 0) surviving an `over` formula mesh
  and a group's composite; fixed-function equivalents against the formula
  path within one 8-bit step; `"clear"` texture edges with UVs past
  [0, 1], at full size and minified (the acceptance above); mask
  thresholds, 0 and 1 included; a model of only normal meshes produces the
  same pixels as before this change.
- The Inochi2D plugin with Aka and Midori (local; not in the repository):
  Midori's hair highlights no longer blow out, its composites draw as one,
  no texture smearing without padding; screenshots before and after.

## Docs

- `docs/handoff/2026-11-01-plugin-system.md`'s mesh and protocol sections,
  or a new dated note they point to.
- The plugins guide (`packages/website/content/{en,ja}/docs/05-(more)/05-plugins.md`)
  and `skills/celesta/references/plugins.md` where they describe what mesh
  plugins can draw.
