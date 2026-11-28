# Plugin meshes: blend modes, offscreen groups, clear borders — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Content plugins' 2D meshes gain color and alpha blends, nesting offscreen groups, textures sampled as clear outside [0, 1], and mask thresholds; the Inochi2D plugin uses them instead of its workarounds.

**Architecture:** `celesta-plugin` gains the types and their (optional, backward-compatible) wire fields. `celesta-gpu-renderer`'s mesh drawing keeps batching fixed-function blends, copies the backdrop only before a mesh or group whose blend reads it, and draws groups through a stack of canvases. Blend formulas are shared with layers through a new `blend.wgsl`.

**Tech Stack:** Rust 2024, wgpu, WGSL, serde; Inox2D (git, pinned) in `plugins/inochi2d`.

**Spec:** `docs/superpowers/specs/2026-11-29-plugin-mesh-blend-offscreen-design.md`

## Global Constraints

- Protocol version stays `1`; every new wire field is optional and defaults to today's behavior. A plugin sending today's messages draws exactly as today.
- No format name (Inochi2D, Composite, ClipToLower, …) in `crates/`, the protocol, or core docs.
- Layers' `BlendMode` is unchanged; the three new color blends are meshes' only.
- The CPU reference renderer and `@celesta/web` keep refusing plugin content.
- Canvases stay `Rgba8Unorm`; blend formulas run in float in the shader.
- Not with wgpu `ClampToBorder` / `ADDRESS_MODE_CLAMP_TO_BORDER`.
- Validation failures are `GpuRenderError::InvalidPluginContent`, never panics.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`; in `plugins/`, `node scripts/plugins/run-cargo.mts plugins clippy -p celesta-plugin-inochi2d -- -D warnings` (or `cargo clippy` from `plugins/`).
- Rust tests stay in Rust; GPU tests return early when no adapter (`renderer(...)` gives `None`).
- Committed docs are public: never mention Live2D or a private repository.

## Review Focus

1. A frame whose group members are not contiguous, or that lists a group twice or one the model lacks → `InvalidPluginContent` naming the group (Task 2).
2. A group whose members are all hidden still lets those members mask other meshes; a hidden group draws nothing (Task 7).
3. A backdrop-reading mesh partly or wholly off the canvas → the copy region is clamped (or skipped when empty), no wgpu validation error (Task 6).
4. A model of only today's blends, no groups, `edge` textures → the same pixels as before this change (Task 6, regression test on `Quads`).
5. An old-format message (`"blend": "additive"`, no `groups`, no `outside`) decodes to today's values, and a `Blend { Normal, Over }` encodes as `"normal"` so an older Celesta still reads it (Task 1).

---

### Task 1: Types and wire format in `celesta-plugin`

**Files:**
- Modify: `crates/plugin/src/mesh.rs`, `crates/plugin/src/protocol.rs`, `crates/plugin/src/lib.rs`
- Modify (compile only): `crates/gpu-renderer/src/mesh.rs`, `crates/gpu-renderer/src/tests/plugin.rs`, `crates/exporter/tests/runtime/export.rs`, `examples/plugins/flag/src/lib.rs`, `plugins/inochi2d/src/lib.rs`
- Test: `crates/plugin/src/protocol.rs` (its `tests` module)

**Interfaces:**
- Produces (all `pub`, re-exported from `lib.rs`):
  - `enum MeshColorBlend { Normal, Multiply, Screen, Overlay, Darken, Lighten, ColorDodge, ColorBurn, HardLight, SoftLight, Difference, Exclusion, Hue, Saturation, Color, Luminosity, Add, AddGlow, LinearBurn, LinearLight }` — serde camelCase, `Default = Normal`. No `From<BlendMode>`: `celesta-plugin` depends on serde only and must not gain `celesta-composition` (the spec's `From` is dropped for that reason).
  - `enum MeshAlphaBlend { Over, Atop, Out, Conjoint, Disjoint }` — camelCase, `Default = Over`.
  - `enum MeshBlend { Blend { color: MeshColorBlend, alpha: MeshAlphaBlend }, Additive, Multiplicative }` with `pub const NORMAL: MeshBlend` and `Default = NORMAL`; `Copy, Eq, Hash`.
  - `enum TextureOutside { Edge, Clear }` (camelCase, `Default = Edge`); `struct MeshTexture { pub source: TextureSource, pub outside: TextureOutside }` with `impl From<TextureSource> for MeshTexture` (outside `Edge`).
  - `MeshModel { canvas, textures: Vec<MeshTexture>, meshes: Vec<MeshInfo>, groups: Vec<MeshGroup> }`.
  - `struct MeshGroup { pub parent: Option<usize>, pub blend: MeshBlend, pub mask: Option<MeshMask> }`.
  - `MeshInfo` gains `pub group: Option<usize>`.
  - `MeshMask` gains `pub threshold: Option<f32>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`).
  - `struct GroupState { pub index: usize, pub visible: bool, pub opacity: f32, pub multiply: [f32; 3], pub screen: [f32; 3] }`; `MeshFrame { meshes, groups: Vec<GroupState> }`.

Wire (in `protocol.rs`):
- `MeshBlend` serializes `NORMAL` as `"normal"`, `Additive` as `"additive"`, `Multiplicative` as `"multiplicative"`, any other `Blend` as `{"color": …, "alpha": …}` (fields at their defaults omitted). It deserializes the three strings, or an object with optional `color`/`alpha`. Implement with an `#[serde(untagged)]` helper enum.
- `OpenedHeader.textures` entries: `{ ...TextureHeader (flattened), "outside"?: "edge"|"clear" }` (omitted when `edge`).
- `MeshHeader` gains `group: Option<usize>` (omitted when none). `OpenedHeader` gains `groups: Vec<MeshGroup>` (`#[serde(default, skip_serializing_if = "Vec::is_empty")]`).
- `FrameHeader` gains `groups: Vec<GroupState>` (same attributes).

Call sites: `MeshBlend::Normal` → `MeshBlend::NORMAL`; texture lists `.into()`; new fields `group: None`, `groups: vec![]`, `threshold: None`. In `gpu-renderer`, until Task 5/6, a mesh whose blend is not `NORMAL`, `Additive`, or `Multiplicative`, a model with groups, or a `Clear` texture is refused as `InvalidPluginContent` with message `"… is not drawn yet"` (temporary; removed by Tasks 4–7).

- [ ] **Step 1: Write failing tests** in `protocol.rs`'s tests:
  - `old_mesh_messages_decode_to_today` — a hand-written header `{"type":"opened","model":1,"canvas":[4,4],"textures":[{"path":"C:/a.png"}],"meshes":[{"texture":0,"blend":"additive","vertices":1,"indices":0}]}` with an 8-byte payload decodes to `blend == MeshBlend::Additive`, `group == None`, `groups.is_empty()`, `textures[0].outside == TextureOutside::Edge`; a frame header without `groups` decodes with `groups.is_empty()`.
  - `normal_blend_encodes_as_a_string` — encoding a model whose mesh has `MeshBlend::NORMAL` puts `"normal"` in `header["meshes"][0]["blend"]`; `Blend { color: Screen, alpha: Over }` puts `{"color":"screen"}`; `Blend { color: Normal, alpha: Atop }` puts `{"alpha":"atop"}`.
  - `groups_round_trip` — a model with `groups: [MeshGroup { parent: None, blend: Multiplicative, mask: Some(MeshMask { meshes: vec![0], inverted: true, threshold: Some(0.5) }) }, MeshGroup { parent: Some(0), blend: Blend { color: AddGlow, alpha: Disjoint }, mask: None }]`, a mesh with `group: Some(1)` and a `Clear` texture, and a frame with `groups: [GroupState { index: 1, visible: false, opacity: 0.25, multiply: [1.0, 0.5, 0.0], screen: [0.0, 0.0, 1.0] }]` round-trips through `serve_on` (as the existing round-trip tests do) to equal values.
- [ ] **Step 2: Run** `cargo test -p celesta-plugin` — expect compile errors / failures.
- [ ] **Step 3: Implement** the types and wire fields above; fix every call site so `cargo build --workspace --all-targets` and `cargo build` in `plugins/` succeed.
- [ ] **Step 4: Run** `cargo test -p celesta-plugin -p celesta-gpu-renderer` — PASS; `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] **Step 5: Commit** `feat(plugin): mesh color and alpha blends, groups, clear textures, mask thresholds on the wire`.

### Task 2: Model and frame validation

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs` (`invalid_model`, the per-frame checks in the meshes branch of `plugin_texture`)
- Test: `crates/gpu-renderer/src/mesh.rs` `#[cfg(test)]` (pure functions, no GPU)

**Interfaces:**
- Produces: `fn invalid_model(model: &MeshModel) -> Option<String>` (extended); `fn invalid_frame_groups(model: &MeshModel, frame: &MeshFrame) -> Option<String>`; `fn group_chain(model: &MeshModel, mesh: usize) -> Vec<usize>` (the mesh's groups, innermost first) used by Task 7.

Model rules: each group's `parent` < its own index; each mesh's `group` < `groups.len()`; each mask's (mesh or group) `threshold` finite and in [0, 1]; group masks' mesh indices < `meshes.len()`. Frame rules: each `GroupState.index` < `groups.len()`, listed once, `opacity`/`multiply`/`screen` finite; for each group, the positions in `frame.meshes` of meshes whose `group_chain` contains it are contiguous.

Messages (exact): `group {g}'s parent {p} is not an earlier group`, `mesh {m} is in group {g}, of {n}`, `mask threshold {t} is not between 0 and 1`, `frame lists group {g}, of {n}`, `frame lists group {g} twice`, `group {g}'s meshes are not drawn together`.

- [ ] **Step 1: Write failing tests** `refuses_groups_out_of_order`, `refuses_thresholds_outside_0_to_1` (−0.1, 1.5, NaN refused; 0.0 and 1.0 accepted), `refuses_frames_with_unknown_or_repeated_groups`, `refuses_group_members_drawn_apart` (meshes 0,1 in group 0, mesh 2 outside; order [0,2,1] refused, [0,1,2] and [2,0,1] accepted; nested: group 1 inside group 0, its mesh between group 0's meshes accepted), each asserting the exact message.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer mesh::` — FAIL.
- [ ] **Step 3: Implement** the checks; call `invalid_frame_groups` beside the existing per-mesh frame checks.
- [ ] **Step 4: Run** the same — PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): validate mesh groups and mask thresholds`.

### Task 3: Shared blend functions

**Files:**
- Create: `crates/gpu-renderer/src/blend.wgsl` (moved from `layer.wgsl`: `screen`, `hard_light`, `color_dodge`, `color_burn`, `soft_light`, `lum`, `min_channel`, `max_channel`, `sat`, `clip_color`, `set_lum`, `set_sat`, `saturate3`, `blend`)
- Modify: `crates/gpu-renderer/src/layer.wgsl` (functions removed), `crates/gpu-renderer/src/renderer.rs:320` (`concat!(include_str!("blend.wgsl"), include_str!("layer.wgsl"))`, as `quantize.rs` does)
- Modify: `crates/gpu-renderer/src/mesh.rs` (`concat!(include_str!("blend.wgsl"), include_str!("mesh.wgsl"))`)

**Interfaces:**
- Produces (WGSL): `fn blend(mode: u32, backdrop: vec3<f32>, source: vec3<f32>) -> vec3<f32>` with indices 0–16 as `layer::blend_mode_index` today, plus `17` addGlow `source + backdrop` (unclamped), `18` linearBurn `max(source + backdrop - 1, 0)`, `19` linearLight `clamp(backdrop + 2*source - 1, 0, 1)`.
- Produces (Rust, `mesh.rs`): `fn color_blend_index(blend: MeshColorBlend) -> u32` (Normal 0 … Luminosity 16 in `blend_mode_index`'s order, AddGlow 17, LinearBurn 18, LinearLight 19); `fn alpha_blend_index(blend: MeshAlphaBlend) -> u32` (Over 0, Atop 1, Out 2, Conjoint 3, Disjoint 4).

- [ ] **Step 1:** Move the functions; add 17–19.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer` — every existing layer blend test passes unchanged (they pin the layer path).
- [ ] **Step 3: Commit** `refactor(gpu-renderer): share blend functions between layers and meshes`.

### Task 4: Clear texture edges and mask thresholds

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs` (`MeshUniform`, mask pass, texture loading reads `MeshTexture.source`), `crates/gpu-renderer/src/mesh.wgsl` (`fs_main`, `fs_mask`)
- Test: `crates/gpu-renderer/src/tests/plugin.rs`

**Interfaces:**
- `MeshUniform.opacity_mask` → `[opacity, mask_mode, outside_clear (0/1), 0]`.
- Mask threshold: the mask pass binds, per mask set, a 16-byte uniform (`threshold`, or −1 for coverage) at a new bind group 3 of the mask pipelines; mask sets are keyed by `(meshes, threshold bits)`.

Clear edges, in `fs_main` and `fs_mask` when the mesh's texture is `Clear` (no padding, no extra texels):

```wgsl
// Distance inside the [0, 1] square in texels of the sampled level, per
// axis: exact clamp-to-border bilinear at full size (the edge texel's
// weight is 0.5 + d), a fade over one level texel when minified.
let size = vec2<f32>(textureDimensions(mesh_texture));
let footprint = max(fwidth(uv * size), vec2<f32>(1.0));
let inside = min(uv, 1.0 - uv) * size / footprint;
let edge = clamp(0.5 + inside, vec2<f32>(0.0), vec2<f32>(1.0));
color *= edge.x * edge.y;
```

(`fwidth` before any non-uniform branch, as `layer.wgsl` takes derivatives first.)

Threshold in `fs_mask`: `alpha = select(alpha, f32(alpha > threshold), threshold >= 0.0)`.

- [ ] **Step 1: Write failing tests:** `clear_textures_are_transparent_past_their_edges` — a 4x4 opaque white texture, `Clear`, on a quad whose UVs run −0.5…1.5 over a 64x64 canvas: pixel (2, 32) and (61, 32) are `[0,0,0,0]`, (32, 32) is opaque white, and with `Edge` (2, 32) is opaque white; `clear_textures_fade_when_minified` — the same texture on an 8x8-pixel quad with UVs −0.5…1.5 reaches 0 alpha at least one pixel outside the UV square; `hard_masks_clip_at_their_threshold` — a masking texture whose alpha is 100/255 on its left half and 200/255 on its right: threshold 0.5 → masked content shows only on the right at full opacity; no threshold → left at ≈39 %, right at ≈78 %; threshold 0.0 → both; threshold 1.0 → neither.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer plugin::` — FAIL.
- [ ] **Step 3: Implement**; remove Task 1's refusal of `Clear` textures.
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): clear texture edges and hard mask thresholds for meshes`.

### Task 5: Fixed-function equivalents

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs` (`Pipelines::draw` keyed by a `FixedBlend` enum)
- Test: `crates/gpu-renderer/src/tests/plugin.rs`

**Interfaces:**
- Produces: `enum FixedBlend { Normal, Additive, Multiplicative, ScreenOver, NormalAtop, Out, AddGlowOver }`, `fn fixed_blend(blend: MeshBlend) -> Option<FixedBlend>` (`Out` for any color with `MeshAlphaBlend::Out`; `None` for every other `Blend`). Blend states, premultiplied (color / alpha):
  - `ScreenOver`: `One, OneMinusSrc` / `One, OneMinusSrcAlpha`
  - `NormalAtop`: `DstAlpha, OneMinusSrcAlpha` / `Zero, One`
  - `Out`: `Zero, OneMinusSrcAlpha` / `Zero, OneMinusSrcAlpha`
  - `AddGlowOver`: `One, One` / `One, OneMinusSrcAlpha`

- [ ] **Step 1: Write failing tests** `screen_over_draws_in_fixed_function`, `atop_draws_only_over_what_is_below`, `out_erases_what_is_below`, `add_glow_adds_unclamped_then_composites` — on a 64x64 canvas, a backdrop quad of `[0.25, 0.5, 0.75]` at opacity 0.5 over the left half and nothing on the right, then a full-canvas quad of `[0.5, 0.5, 0.5]` at opacity 0.75 with the blend; assert left and right pixels within 2 of the formula values computed in the test from the spec's table (write a small Rust helper `fn formula(color, alpha, src: [f32;4], dst: [f32;4]) -> [f32;4]` in the test module using `celesta_composition::BlendMode::blend` for shared color blends).
- [ ] **Step 2: Run** — FAIL (Task 1 refuses these blends).
- [ ] **Step 3: Implement** the pipelines; refuse only blends `fixed_blend` returns `None` for (until Task 6).
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): draw blends with fixed-function equivalents in one pass`.

### Task 6: Backdrop-reading blends

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs` (draw loop split into passes; backdrop texture; formula pipelines), `crates/gpu-renderer/src/mesh.wgsl` (`fs_formula`)
- Test: `crates/gpu-renderer/src/tests/plugin.rs`

**Interfaces:**
- `MeshUniform` gains `blend: [f32; 4]` = `[color_blend_index, alpha_blend_index, 0, 0]`.
- The plugin canvas and a per-frame backdrop texture (same size, `Rgba8Unorm`, `TEXTURE_BINDING | COPY_DST`) gain `COPY_SRC`/`COPY_DST` as needed. Formula pipelines bind the backdrop at group 3 and write with blending off; one pipeline per cull mode.
- Produces: `fn texel_bounds(positions: &[[f32; 2]], canvas: [f32; 2], width: u32, height: u32) -> Option<(u32, u32, u32, u32)>` (x, y, w, h rounded out, clamped; `None` when empty), reused by Task 7.

Draw loop: walk `drawn`; consecutive meshes with `fixed_blend` `Some` share one render pass (load); a mesh with `None` ends the pass, `copy_texture_to_texture` of `texel_bounds` from the canvas to the backdrop, then draws in its own pass with the formula pipeline (scissor to the same bounds).

`fs_formula` (after computing the mesh's premultiplied `color` exactly as `fs_main` does, mask and clear edges included):

```wgsl
let dst = textureLoad(backdrop, pixel, 0);         // premultiplied
let a_s = color.a; let a_b = dst.a;
let cs = select(vec3(0.0), color.rgb / a_s, a_s > 0.0);
let cb = select(vec3(0.0), dst.rgb / a_b, a_b > 0.0);
let b = blend(color_mode, cb, cs);
switch alpha_mode {
  case 0u: { rgb = a_s*a_b*b + (1-a_b)*color.rgb + (1-a_s)*dst.rgb; a = a_s + a_b*(1-a_s); }  // over
  case 1u: { rgb = a_s*a_b*b + (1-a_s)*dst.rgb; a = a_b; }                                      // atop
  case 2u: { rgb = (1-a_s)*dst.rgb; a = a_b*(1-a_s); }                                          // out
  case 3u: { x = min(a_s,a_b); y = max(a_s-a_b,0); z = max(a_b-a_s,0); rgb = x*b + y*cs + z*cb; a = x+y+z; } // conjoint
  default: { x = max(a_s+a_b-1,0); y = min(a_s,1-a_b); z = min(a_b,1-a_s); rgb = x*b + y*cs + z*cb; a = x+y+z; } // disjoint
}
return saturate(vec4(rgb, a));
```

Fragments outside the mesh's triangles keep the canvas as it is (the pass loads the canvas; only covered pixels are written).

- [ ] **Step 1: Write failing tests:**
  - `color_blends_match_the_formulas` — for each of the 20 color blends with `over`, the Task 5 setup (translucent backdrop left, none right): pixels within 2 of `formula`;
  - `alpha_blends_match_the_table` — `conjoint` and `disjoint` with `multiply`, same setup;
  - `fixed_and_formula_paths_agree` — `screen`+`over` forced through the formula path (a test-only `MeshUniform` builder or a `cfg(test)` switch) equals the fixed path within 1 on every pixel;
  - `additive_glow_survives_an_over_mesh` — an `additive` red quad on the clear canvas (color without alpha), then an `overlay`+`over` quad whose texture is transparent on its left half: the left half keeps the red glow;
  - `backdrop_meshes_off_the_canvas_draw_nothing_and_do_not_fail` — a `screen` mesh positioned at x −200…−100 and another straddling the right edge render without error;
  - `normal_meshes_draw_as_before` — `Quads` (unchanged model) renders the same pixels as `draws_meshes_through_their_masks` asserts (keep that test; add a byte-for-byte comparison with a `MeshFrame` whose groups are empty and meshes' blends are `NORMAL`).
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement**; remove Task 1's refusal of non-fixed blends.
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer` — PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): mesh blends that read the backdrop`.

### Task 7: Offscreen groups

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs`, `crates/gpu-renderer/src/mesh.wgsl` (`fs_group`, `fs_group_formula`)
- Test: `crates/gpu-renderer/src/tests/plugin.rs`

**Interfaces:**
- Consumes: `group_chain` (Task 2), `fixed_blend` (Task 5), formula path and `texel_bounds` (Task 6).
- Group composite source: the group canvas read with `textureLoad` at the fragment's pixel over a full-canvas quad (scissored to the union of its members' `texel_bounds`), then multiply on premultiplied color, screen (`c + s·a − c·s`), × opacity, × mask coverage — the same order as `fs_main` — then the group's blend through the fixed or formula path. Group uniforms reuse `MeshUniform`'s layout in a second storage buffer.

Walk (`stack` = open groups, innermost last; canvas pool per frame, all `width`×`height`):

```text
for mesh in frame order:
    target = group_chain(mesh) reversed (outermost first)
    while stack is not a prefix of target: close(stack.pop())
    for g in target[stack.len()..]: open(g)          // clear canvas from the pool
    if every group in stack is visible with opacity > 0: draw mesh onto stack top's canvas (or the layer canvas)
close every group left
close(g): composite g's canvas onto its parent's (or the layer canvas), unless g is hidden or opacity 0; return the canvas to the pool
```

A group's state is the frame's `GroupState` for it, or `visible: true, opacity: 1, multiply: [1;3], screen: [0;3]`. Members of hidden groups still draw into masks (masks are built before the walk from every listed mesh, as today).

- [ ] **Step 1: Write failing tests:**
  - `group_opacity_applies_to_the_group_as_one` — two overlapping opaque quads (red, then green) in one group at opacity 0.5: the overlap is green at alpha 0.5 (`[0,128,0,128]` premultiplied), not a mix of red;
  - `nested_groups_composite_inside_out` — group 1 (multiplicative) inside group 0 (opacity 0.5): expected pixels from the formula;
  - `a_group_is_clipped_by_its_mask` — group mask on mesh 0 (the left half): group content shows only on the left;
  - `group_colors_tint_the_group` — group multiply `[1,0,0]`, screen `[0,0,1]` on a white member: `[255,0,255,255]`;
  - `a_hidden_group_draws_nothing_but_its_members_still_mask` — group hidden; a mesh outside it masked by a member still shows where the member is;
  - `a_group_blend_reads_the_canvas_below` — a group with `screen`+`over` over a translucent backdrop matches `formula`.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement**; remove Task 1's refusal of groups.
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer` — PASS; `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] **Step 5: Commit** `feat(gpu-renderer): offscreen mesh groups`.

### Task 8: The Inochi2D plugin on the new features

**Files:**
- Modify: `plugins/inochi2d/src/lib.rs`, `plugins/inochi2d/examples/check.rs`, `docs/handoff/2026-11-29-inochi2d-prototype.md`

**Interfaces:**
- Consumes: Task 1's types.
- `fn node_blend_modes(bytes: &[u8]) -> Result<HashMap<u32, String>, PluginError>` — reads the INP header (magic `TRNSRTS\0`, big-endian `u32` JSON length, JSON) and maps every node's `uuid` to its `blend_mode` string (default `"Normal"`).
- Node ids: `InoxNodeUuid` is `#[repr(transparent)]` over a `pub(crate) u32`; read it with `unsafe { std::mem::transmute::<InoxNodeUuid, u32>(id) }` in one helper `fn node_id(id: InoxNodeUuid) -> u32` with a `// SAFETY:` comment citing the attribute and the pinned revision.
- `fn mesh_blend(mode: &str) -> Option<MeshBlend>` per the spec's table (Normal → `NORMAL`; Multiply → `Multiplicative`; Screen, LinearDodge → `screen`; AddGlow → `addGlow`; ClipToLower → `{alpha: atop}`; SliceFromLower → `{alpha: out}`; Overlay, Darken, Lighten, ColorDodge, ColorBurn, HardLight, SoftLight, Difference, Exclusion → their color blends; anything else → `None`, drawn `NORMAL` with one warning per mode: `{n} part(s) blended with {mode} are drawn normally`).

Changes:
- Composites become `MeshGroup`s (blend from `node_blend_modes`, mask from the composite's `Masks` with its threshold); each Part drawn inside one gets `group`. The frame lists `GroupState`s from the composite's `Blending` (opacity, tint → multiply, screen tint → screen). Remove the composite flattening, its warning, the `lower` clip approximation, and the Multiply-composite inheritance.
- Textures: `outside: Clear`; remove `padded_textures` (keep `unpremultiply`, UV `v` flip).
- Masks: `threshold: Some(masks.threshold)` (also for composite children's masks taken from their own components).
- `check.rs` prints `groups: {n}` beside meshes and masked.

- [ ] **Step 1:** Unit tests in `lib.rs` `#[cfg(test)]`: `blend_modes_map_as_the_design_says` (each row of the table, and `"Subtract"` → `None`); `node_blend_modes_reads_the_json` (a hand-built INP byte string with two nodes, one with `"blend_mode": "Multiply"`, one without).
- [ ] **Step 2: Run** `cd plugins && cargo test -p celesta-plugin-inochi2d` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests — PASS; with `plugins/inochi2d/assets/Aka.inx` and `Midori.inx` present (git-ignored; skip if absent), `cargo run --release -p celesta-plugin-inochi2d --example check -- inochi2d/assets/Midori.inx` prints `groups: 3` and out-of-order frames equal in-order ones.
- [ ] **Step 5:** `node scripts/plugins/build.mts plugins/inochi2d`; export `plugins/inochi2d/demo.tsx` and the same composition with Midori (copy the demo to a scratch file pointing at `Midori.inx`) with `cargo run --release -p celesta-exporter -- --react … --frames 0,43 --plugin-dir plugins/dist`; check by eye: Midori's hair highlights are no longer white, her eyes' composites draw as one (MeshGroups are still not supported, so her eyes may still be wrong — record it), no edge smearing on Aka's ears and hair. Keep before/after PNGs for the PR (Aka and Midori are CC BY 4.0, seagetch; credit them).
- [ ] **Step 6:** Update the handoff note's "What the plugin works around" (rows that are now core features become "uses …"), "Not done", and "Checks".
- [ ] **Step 7: Commit** `feat(plugins): draw Inochi2D composites as mesh groups and blends as mesh blends`.

### Task 9: Docs

**Files:**
- Create: `docs/handoff/2026-11-29-plugin-mesh-blend-offscreen.md` (what landed, where, checks; points to the spec)
- Modify: `docs/handoff/2026-11-01-plugin-system.md` ("Meshes" and the protocol table: blends, groups, `outside`, `threshold`, frame `groups`; a pointer to the new note)
- Modify: `packages/website/content/en/docs/05-(more)/05-plugins.md` and `…/ja/…/05-plugins.md` (the program paragraph: "2D textured triangle meshes with their colors, masks, and blending" → name color and alpha blends, offscreen groups, clear texture edges, hard-edged masks)
- Modify: `skills/celesta/references/plugins.md` (the "A plugin's program answers each frame with either 2D meshes …" paragraph, same additions; the "cannot be drawn" row gains the new validation messages from Task 2)

- [ ] **Step 1:** Write the note and edits.
- [ ] **Step 2: Run** `pnpm --filter @celesta.studio/website test` — PASS.
- [ ] **Step 3: Commit** `docs: mesh blends, offscreen groups, clear edges, and mask thresholds`.

### Final check

- [ ] `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `git diff --check`
- [ ] In `plugins/`: `cargo build --workspace --all-targets`, `cargo test -p celesta-plugin-inochi2d`, `cargo clippy -p celesta-plugin-inochi2d --all-targets -- -D warnings`
- [ ] `pnpm --dir scripts/plugins test`, `pnpm --filter celesta-plugin-inochi2d-js test`
- [ ] The flag sample (`examples/plugins/flag`, a root workspace member using `MeshBlend::NORMAL`) is covered by `cargo test --workspace`
