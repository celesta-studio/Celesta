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
- **Masks.** Inochi2D clips at mask alpha > threshold, where the threshold
  belongs to each mask source, and mixes mask and dodge sources in order.
  Celesta's masks are a union of the sources' alpha used as coverage, all
  masking or all inverted.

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
- A mask is an ordered list of sources, each masking or dodging, each with
  an optional threshold; a source is a mesh (a group as a source is part of
  the wire format but not drawn yet).
- Meshes that use none of this draw as fast as today.

## Non-goals

- New blend modes for layers. The three added color blends are for meshes
  only; layers keep `BlendMode` as it is.
- Matching a format's own quirks beyond these formulas. A blend a format
  draws with a fixed-function state that is none of the formulas is drawn
  as the nearest formula, with a warning from the plugin. The
  multiply/screen order stays Celesta's (multiply, then screen), while
  Inochi2D screens first; the difference shows only where a mesh sets
  both.
- Groups as mask sources (accepted on the wire, refused when drawn, until a
  later change draws them).
- Thresholds that change per frame (Inochi2D can animate a mask source's
  threshold; Inox2D does not read that either).
- The CPU reference renderer and `@celesta/web`, which refuse plugin
  content as before.
- A per-frame canvas for meshes frames (scene frames have one). A puppet
  that leaves its canvas is still clipped.
- 3D scene content.
- A new protocol version (see Compatibility).

## Anti-goals

- Format names in the core (crates, protocol, docs): `ClipToLower`,
  `Composite`, and the like stay in plugins.
- Slowing down models that use only normal, additive, and multiplicative
  meshes with no groups.
- A plugin that sends today's messages drawing differently.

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
  `multiplicative` is `dst·src + dst·(1 − a)` and keeps the canvas's alpha
  (it equals `{ "color": "multiply", "alpha": "atop" }`).

The blended result, with the source's straight color `Cs` and alpha `as`
(after its multiply and screen colors, opacity, and mask), and the
backdrop's straight color `Cb` and alpha `ab`, in the stored (sRGB-encoded)
values as layer blending uses:

```text
color (premultiplied) = X·B(Cs, Cb) + Y·Cs + Z·Cb
alpha                 = X + Y + Z
```

`B` is the color blend; `(X, Y, Z)` the alpha blend:

| alpha | operator | X | Y | Z |
| --- | --- | --- | --- | --- |
| `over` | source-over | `as·ab` | `as·(1 − ab)` | `ab·(1 − as)` |
| `atop` | source-atop | `as·ab` | 0 | `ab·(1 − as)` |
| `out` | destination-out | 0 | 0 | `ab·(1 − as)` |
| `conjoint` | conjoint over (`NV_blend_equation_advanced`) | `min(as, ab)` | `max(as − ab, 0)` | `max(ab − as, 0)` |
| `disjoint` | disjoint over (`NV_blend_equation_advanced`) | `max(as + ab − 1, 0)` | `min(as, 1 − ab)` | `min(ab, 1 − as)` |

`over` with any color blend is W3C source-over with that blend mode, which
is what layers do. `atop` keeps the backdrop's coverage (the source shows
only where something is below); `out` removes the source's coverage from
the backdrop and draws nothing of its own (its color blend is ignored).

**Straight colors.** `Cs = cs / as` and `Cb = cb / ab` from the
premultiplied values, each clamped to [0, 1] (after `additive` or
`addGlow` a premultiplied color can exceed its alpha), and 0 where the
alpha is 0. Where `as = 0` the backdrop is kept as it is, color and alpha
(every alpha blend's `Z` is then `ab` and `X = Y = 0`), so a transparent
texel of a formula-blended mesh changes nothing, including color without
alpha that `additive` left. Where `as > 0` such color is replaced by the
formula's (it has no alpha, so it would not show when the layer composites
anyway: layers drop color where alpha is 0).

Color blends: `normal`, `multiply`, `screen`, `overlay`, `darken`,
`lighten`, `colorDodge`, `colorBurn`, `hardLight`, `softLight`,
`difference`, `exclusion`, `hue`, `saturation`, `color`, `luminosity`,
`add` (`min(Cs + Cb, 1)`), as `BlendMode`; and

- `addGlow`: `Cs + Cb`, not clamped before compositing (the stored result
  clamps);
- `linearBurn`: `max(Cs + Cb − 1, 0)`;
- `linearLight`: `clamp(Cb + 2·Cs − 1, 0, 1)`.

**Fixed-function equivalents.** A blend whose formula equals a GPU blend
state on premultiplied color (for sources with `cs ≤ as`, which textures
times multiply and screen colors keep) draws with that state, batched,
without a backdrop copy:

| blend | color factors (src, dst) | alpha factors (src, dst) |
| --- | --- | --- |
| `normal`+`over` | `One, OneMinusSrcAlpha` | `One, OneMinusSrcAlpha` |
| `screen`+`over` | `One, OneMinusSrc` | `One, OneMinusSrcAlpha` |
| `exclusion`+`over` | `OneMinusDst, OneMinusSrc` | `One, OneMinusSrcAlpha` |
| `normal`+`atop` | `DstAlpha, OneMinusSrcAlpha` | `Zero, One` |
| `screen`+`atop` | `DstAlpha, OneMinusSrc` | `Zero, One` |
| any color + `out` | `Zero, OneMinusSrcAlpha` | `Zero, OneMinusSrcAlpha` |
| `addGlow`+`over` | `One, One` | `One, OneMinusSrcAlpha` |
| `multiply`+`atop` | as `multiplicative` | as `multiplicative` |

The two paths agree within one 8-bit step wherever the backdrop's color
does not exceed its alpha; they may differ where it does (color without
alpha), which the formula path clamps and the fixed path keeps.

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

### Masks

A mask (a mesh's or a group's) is:

- `sources`: an ordered list, each
  - `mesh` or `group`: the source (one of the two);
  - `mode`: `"mask"` (default) or `"dodge"`;
  - `threshold`: optional, in [0, 1];
- `inverted` (default false).

Its coverage at a pixel: start at 0 if any source masks, else at 1; for
each source in order, with `a` its texture alpha there (or, with a
threshold, 1 where that alpha is greater than the threshold and 0
elsewhere: 0 means wherever the texture is not clear, 1 nowhere),
`c = c + a·(1 − c)` when it masks and `c = c·(1 − a)` when it dodges; then
`1 − c` when `inverted`. With hard sources this is Inochi2D's stencil
(sources write 1 or 0 in order over a start of 0 or 1); with soft ones it
is today's union. A source's visibility, opacity, and colors never matter,
as today.

Today's `{ "meshes": [..], "inverted": b }` still decodes, as sources that
mask with no threshold, which gives today's coverage exactly. A mask with
`sources` encodes as `sources`; one whose sources all mask, without
thresholds, on meshes, encodes as `meshes` so an older Celesta reads it.

A `group` source is part of the wire format so that drawing it later needs
no change to it; until then a model with one is refused when drawn
(`masks by groups are not drawn yet`).

### Offscreen groups

The model gains `groups`, each:

- `parent`: the group it is in, or none (the layer's canvas);
- `blend`: as above, used to composite the group's canvas onto its
  parent's;
- `mask`: optional, as a mesh's, clipping the group as one.

A mesh gains `group`: the group it is in, or none. A group's `parent` must
come earlier in the list than the group (so the tree has no cycles and
resolves in one pass). Groups nest at most 8 deep (as group clips do).

A frame gains `groups`, one state per group it lists: `index`, `visible`,
`opacity`, `multiply`, `screen`. A group the frame does not list is drawn
with opacity 1, white multiply, black screen, visible.

**Drawing order** stays the frame's `meshes` list, which still lists every
mesh, each at most once (a mesh listed twice is now refused; it was
silently last-wins). A mesh is **drawn** when it is visible, its opacity is
above 0, and it has triangles. A group is drawn where its first drawn
member (a drawn mesh in it or in a group under it) appears, and its drawn
members must be contiguous among the drawn meshes; meshes that are not
drawn (such as mask-only meshes a plugin lists at the end) may be anywhere.
Otherwise the frame is `InvalidPluginContent`. Walking the drawn meshes:
entering a group (and any groups between it and the current one) pushes a
clear canvas; a mesh outside the current group pops (composites) groups
until its own is current.

**Compositing a group** onto its parent: the group's canvas, premultiplied,
is the source, after the group's multiply and screen colors (on its color,
as a mesh's are on its texture) and its opacity and mask; then its blend.
A hidden group, or one with opacity 0, draws nothing and skips its
members, but its members still mask.

**Masks inside groups** reference meshes anywhere in the model; a mask is
built from its sources' texture alpha at their positions on the layer's
canvas, whatever group they are in. Group canvases cover the layer
canvas's coordinates (bounded to their members' bounds), so masks line up.

### Clear borders

A mesh texture gains `outside`: `"edge"` (today: clamp to the edge texel)
or `"clear"` (transparent outside [0, 1], as `CLAMP_TO_BORDER` with a
border of 0). Default `"edge"`.

Not with wgpu's `ClampToBorder` (it needs
`ADDRESS_MODE_CLAMP_TO_BORDER`, which not every backend has), and not with
derivatives in the shader (they widen the fade on rotated meshes and vary
per GPU). Celesta builds mesh textures' mips on the CPU
(`premultiplied_mips`); for a `"clear"` texture it:

1. adds a one-texel clear ring around the base level and remaps the UVs
   onto it when it builds the vertices;
2. builds the mips from the padded base, then clears the outermost ring of
   texels of every level;
3. samples with clamp-to-edge as today, so past the ring every level reads
   clear.

At full size this equals clamp-to-border bilinear sampling exactly (the
ring is the border); minified, content fades to clear within one texel of
the level sampled, and the outermost texel of each level is lost. The
format that needs this (Inochi2D) samples without mipmaps.

## Compatibility

The protocol version stays 1. Every new field is optional, and its absence
is today's behavior.

| Plugin | Celesta | Result |
| --- | --- | --- |
| today's messages | new | Draws as today. |
| new, using none of the new fields | old | Draws as today (defaults are omitted when encoding). |
| new, with an object `blend` | old | The model fails to decode: a clear error. |
| new, with groups, `outside`, mask `sources`, or frame `groups` | old | **Drawn wrong without an error**: headers ignore unknown fields, so an old Celesta drops them. |

The guard is the manifest's `celesta` range
(`docs/handoff/2026-11-06-plugin-celesta-range.md`): a plugin that uses
these fields declares a range starting at the release that ships them,
which `scripts/plugins/build.mts` writes from the Celesta it builds
against, and an older Celesta skips the plugin. A hand-written range that
includes an older Celesta gets the last row; that is accepted rather than
bumping the protocol for an additive change.

Rust API: `MeshInfo`, `MeshModel`, `MeshFrame`, `MeshMask`, `MeshGroup`,
and `GroupState` implement `Default`, so plugins can build them with
`..Default::default()` and the next added field does not break them.

## Wire format

- `opened` (meshes): `textures[i].outside`; `meshes[i].blend` as a string
  (today) or `{ color, alpha }`; `meshes[i].group`; `meshes[i].mask` as
  today's `{ meshes, inverted }` or `{ sources: [{ mesh | group, mode?,
  threshold? }], inverted? }`; `groups: [{ parent?, blend?, mask? }]`.
- `frame` (meshes): `groups: [{ index, visible, opacity, multiply, screen }]`.

Validation, as `InvalidPluginContent`:

- When the model loads (`invalid_model`): group and mesh `group` indices in
  range; parents earlier than their groups; nesting at most 8 deep; mask
  sources in range, each naming a mesh or a group (not both, not neither);
  thresholds finite and in [0, 1].
- When drawn: a mask with a `group` source (`masks by groups are not drawn
  yet`).
- Per frame (beside today's checks in `plugin_texture`): each mesh listed at
  most once; group states listing groups the model has, each once, with
  finite numbers; each group's drawn members contiguous among the drawn
  meshes.

## The renderer

`crates/gpu-renderer/src/mesh.rs`, `mesh.wgsl`:

- **Masks** are built as today, one R8 canvas per distinct mask (its
  sources, modes, thresholds, and inversion), before drawing, now storing
  coverage: cleared to the start value, each source drawn with
  `c + a·(1 − c)` (masking) or `c·(1 − a)` (dodging) as blend states, its
  alpha thresholded in the fragment shader when it has a threshold.
- **Fixed-function runs.** The draw walks the drawn meshes, batching runs
  of meshes whose blend has a fixed-function equivalent (above) into one
  pass, as today.
- **Formula blends.** A mesh with any other blend: end the pass, copy the
  current canvas's region under the mesh's bounds into a backdrop texture,
  and draw the mesh with a pipeline whose fragment shader reads the
  backdrop at its own pixel, applies the formula, and writes the result
  with blending off. The copy's columns are widened with
  `compositor.rs`'s `aligned_copy_columns` (the Metal fault of
  mika-f/Celesta#130 corrupted unaligned partial copies), and clamped to
  the canvas; a mesh with no texels on the canvas is skipped.
- **Groups.** A stack of canvases, each bounded to its group's drawn
  members' bounds (rounded out to whole texels and aligned as copies are).
  Compositing a group draws a quad of those bounds through the same
  fixed-function or formula path, with the group's colors, opacity, and
  mask.
- **Allocation.** The plugin canvas, group canvases, the backdrop, and mask
  canvases are kept with the loaded model and reused across frames (as
  scene frames keep theirs), grown when a frame needs more. A canvas that
  cannot be allocated is the layer's error, as for scene frames, not a
  crash.
- The blend functions come from `layer.wgsl`'s (shared through a common
  WGSL source, not copied), with the three new ones added beside them.
- Separate pipeline layouts for the mask, fixed-function, formula, and group
  pipelines (wgpu's default limit is 4 bind groups per layout).
- Canvases stay `Rgba8Unorm` (the plugin canvas's format today); the
  formula runs in float in the shader.

**Determinism.** On one GPU and driver, a frame's pixels are the same every
time it is drawn. Across GPUs they may differ by rounding (as layers' do).

Left to the builder: batching across groups; whether fixed-function runs
inside a group share a pass with the group's other members.

## The Inochi2D plugin

`plugins/inochi2d` moves its workarounds onto the core. The reference is
the Inochi2D 0.8.7 runtime (`core/nodes/common.d`, `part/package.d`,
`composite/package.d`), not Inox2D's OpenGL renderer, which differs for
LinearDodge (`ONE, ONE`) and SliceFromLower (a reverse subtract). 0.8.7
draws a Part's advanced modes through `KHR_blend_equation_advanced` when
the GPU has it and its legacy fixed-function states otherwise, and always
blits a Composite with the legacy states (`inSetBlendMode(blendingMode,
true)`). The plugin follows a GPU that has the extension for Parts (the
look the author saw in Creator), and the legacy states for Composites.

Parts:

| Inochi2D | Mesh blend | 0.8.7 path |
| --- | --- | --- |
| Normal | `normal` | legacy |
| Multiply | `{ color: "multiply" }` | `GL_MULTIPLY_KHR` |
| Screen | `screen` | `GL_SCREEN_KHR` |
| Overlay, Darken, Lighten, ColorDodge, ColorBurn, HardLight, SoftLight, Difference, Exclusion | their color blends | KHR |
| LinearDodge | `screen` | legacy `ONE, ONE_MINUS_SRC_COLOR` (alpha `ONE, ONE_MINUS_SRC_ALPHA`): exact |
| AddGlow | `addGlow` | legacy: exact |
| ClipToLower | `{ alpha: "atop" }` | legacy `DST_ALPHA, ONE_MINUS_SRC_ALPHA`: exact |
| SliceFromLower | `{ alpha: "out" }` | legacy `ZERO, ONE_MINUS_SRC_ALPHA`: exact |
| Subtract, Inverse, DestinationIn | `normal`, with a warning | legacy states with no formula here |

Composites (always legacy):

| Inochi2D | Group blend | 0.8.7 |
| --- | --- | --- |
| Normal | `normal` | exact |
| Multiply | `multiplicative` | exact |
| Screen, LinearDodge | `screen` | exact |
| AddGlow | `addGlow` | exact |
| ClipToLower, SliceFromLower | `atop`, `out` | exact |
| Overlay, Darken, ColorBurn, HardLight, SoftLight, Difference | `normal` | 0.8.7 has no legacy state for them and draws them normally: exact |
| Lighten | `lighten`, with a warning | `GL_MAX` |
| ColorDodge | `colorDodge`, with a warning | `DST_COLOR, ONE` |
| Exclusion | `exclusion`, with a warning | color as `exclusion`+`over`, alpha `ONE, ONE` |
| Subtract, Inverse, DestinationIn | `normal`, with a warning | no formula here |

Also:

- Composites become groups: blend, opacity, tint as multiply, screen tint
  as screen, masks.
- Inox2D's `BlendMode` reads seven of these and turns every other value
  into Normal, and reads one mask threshold per masked part, while 0.8.7
  uses each mask source's own (`maskAlphaThreshold`). The plugin reads
  each node's `blend_mode` and `mask_threshold` from the puppet's JSON
  itself, by node UUID; the UUID comes from Inox2D's `InoxNodeUuid` through
  its `Hash` implementation (it hashes its one `u32`), without `unsafe`.
  This moves into an Inox2D fork when there is one.
- Masks become `sources` in the part's order, each masking or dodging by
  its mode, each with its source's threshold.
- Textures `outside: "clear"`; the padding goes.

## Checks

- `celesta-plugin`: round trips of every new field; today's messages decode
  to today's values (a `meshes` mask to masking sources); masks and blends
  that today's form can carry encode in it; bad indices and group orders
  are refused.
- `celesta-gpu-renderer` (`src/tests/plugin.rs`, fake provider): each color
  blend with `over` against `celesta_composition`'s `BlendMode::blend`
  (and the three new formulas) on a few pixels, opaque and translucent
  backdrop; each alpha blend against the table; each fixed-function
  equivalent against the formula path within one 8-bit step; a formula
  mesh with `as` about 0.5 over color without alpha (clamped), and a
  transparent texel of it keeping that color; nested groups with opacity
  over overlapping members (not equal to per-mesh opacity); a group's mask;
  a group composited through a formula blend; ordered mask and dodge
  sources with thresholds (0 and 1 included) against the coverage rule;
  `"clear"` texture edges with UVs past [0, 1] at full size, rotated 45°,
  and minified; a mesh listed twice and group members drawn apart refused;
  a mask-only member listed at the end accepted; a backdrop-reading mesh
  off the canvas; a model of only normal meshes produces the same pixels
  as before this change.
- The Inochi2D plugin with Aka and Midori (local; not in the repository):
  Midori's hair highlights no longer blow out, its composites draw as one,
  no texture smearing without padding; screenshots before and after.

## Docs

- `docs/handoff/2026-11-01-plugin-system.md`'s mesh and protocol sections,
  or a new dated note they point to.
- The plugins guide (`packages/website/content/{en,ja}/docs/05-(more)/05-plugins.md`)
  and `skills/celesta/references/plugins.md` where they describe what mesh
  plugins can draw.
