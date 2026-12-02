# Plugin meshes: blend modes, offscreen groups, clear borders — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Content plugins' 2D meshes gain color and alpha blends, nesting offscreen groups, textures sampled as clear outside [0, 1], and ordered mask/dodge sources with thresholds; the Inochi2D plugin uses them instead of its workarounds.

**Architecture:** `celesta-plugin` gains the types and their optional wire fields. `celesta-gpu-renderer`'s mesh drawing keeps batching fixed-function blends, copies the backdrop only before a mesh or group whose blend needs the formula, and draws groups through a stack of bounded canvases kept with the model. Blend formulas are shared with layers through a new `blend.wgsl`.

**Tech Stack:** Rust 2024, wgpu, WGSL, serde; Inox2D (git, pinned) in `plugins/inochi2d`.

**Spec:** `docs/superpowers/specs/2026-11-29-plugin-mesh-blend-offscreen-design.md`

## Global Constraints

- Protocol version stays `1`; every new wire field is optional and its absence is today's behavior. A plugin sending today's messages draws exactly as today.
- No format name (Inochi2D, Composite, ClipToLower, …) in `crates/`, the protocol, or core docs.
- Layers' `BlendMode` is unchanged; the three new color blends are meshes' only. `celesta-plugin` keeps depending on serde (and serde_json, thiserror, libc) only.
- The CPU reference renderer and `@celesta/web` keep refusing plugin content.
- Canvases stay `Rgba8Unorm`; blend formulas run in float in the shader.
- Not with wgpu `ClampToBorder` / `ADDRESS_MODE_CLAMP_TO_BORDER`; not with derivative-based edge fades.
- Validation failures are `GpuRenderError::InvalidPluginContent`, never panics; allocation failures are the layer's error.
- Groups nest at most 8 deep.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`; in `plugins/`, `cargo clippy -p celesta-plugin-inochi2d --all-targets -- -D warnings`.
- Rust tests stay in Rust; GPU tests return early when no adapter (`renderer(...)` gives `None`).
- Committed docs are public: name no private repository or its work.

## Review Focus

1. A plugin that lists mask-only meshes at the end of its frame (as `plugins/inochi2d` does) while they belong to a group → accepted, because contiguity applies to drawn meshes only (Task 2).
2. A mesh listed twice in a frame → refused (it was silently last-wins) (Task 2).
3. A backdrop-reading mesh or group partly or wholly off the canvas → the copy is clamped and column-aligned, or skipped, with no wgpu validation error (Task 6).
4. Color without alpha left by `additive`, under a formula-blended mesh → kept under its transparent texels, clamped under its covered ones; no NaN or values above 1 reach `B` (Task 6).
5. A model of only today's blends, no groups, `edge` textures, today's `meshes` masks → the same pixels as before this change (Task 6 regression test).

---

### Task 1: Types and wire format in `celesta-plugin`

**Files:**
- Modify: `crates/plugin/src/mesh.rs`, `crates/plugin/src/protocol.rs`, `crates/plugin/src/lib.rs`
- Modify (compile only): `crates/gpu-renderer/src/mesh.rs`, `crates/gpu-renderer/src/tests/plugin.rs`, `crates/plugin-host/src/host.rs`, `crates/exporter/tests/runtime/export.rs`, `examples/plugins/flag/src/lib.rs`, `plugins/inochi2d/src/lib.rs`
- Test: `crates/plugin/src/protocol.rs` (its `tests` module)

**Interfaces — Produces** (all `pub`, re-exported from `lib.rs`):
- `enum MeshColorBlend { Normal, Multiply, Screen, Overlay, Darken, Lighten, ColorDodge, ColorBurn, HardLight, SoftLight, Difference, Exclusion, Hue, Saturation, Color, Luminosity, Add, AddGlow, LinearBurn, LinearLight }` — serde camelCase, `Default = Normal`, `Copy, Eq, Hash`.
- `enum MeshAlphaBlend { Over, Atop, Out, Conjoint, Disjoint }` — camelCase, `Default = Over`, `Copy, Eq, Hash`.
- `enum MeshBlend { Blend { color: MeshColorBlend, alpha: MeshAlphaBlend }, Additive, Multiplicative }` with `pub const NORMAL: MeshBlend`, `Default = NORMAL`, `Copy, Eq, Hash`.
- `enum TextureOutside { Edge, Clear }` (camelCase, `Default = Edge`); `struct MeshTexture { pub source: TextureSource, pub outside: TextureOutside }`, `impl From<TextureSource> for MeshTexture` (outside `Edge`).
- `enum MaskMode { Mask, Dodge }` (camelCase, `Default = Mask`); `enum MaskTarget { Mesh(usize), Group(usize) }`; `struct MaskSource { pub target: MaskTarget, pub mode: MaskMode, pub threshold: Option<f32> }`; `struct MeshMask { pub sources: Vec<MaskSource>, pub inverted: bool }` (`PartialEq`, no longer `Eq`), `impl MeshMask { pub fn meshes(meshes: Vec<usize>, inverted: bool) -> Self }` (all masking, no threshold).
- `struct MeshGroup { pub parent: Option<usize>, pub blend: MeshBlend, pub mask: Option<MeshMask> }`.
- `MeshInfo` gains `pub group: Option<usize>`; `MeshModel { canvas, textures: Vec<MeshTexture>, meshes: Vec<MeshInfo>, groups: Vec<MeshGroup> }`.
- `struct GroupState { pub index: usize, pub visible: bool, pub opacity: f32, pub multiply: [f32; 3], pub screen: [f32; 3] }`; `MeshFrame { meshes, groups: Vec<GroupState> }`.
- `Default` for `MeshInfo`, `MeshModel`, `MeshFrame`, `MeshMask`, `MeshGroup`, `GroupState` (`GroupState::default()`: visible, opacity 1, multiply `[1;3]`, screen `[0;3]`; `MeshState` keeps no Default change).

**Wire** (`protocol.rs`), via `#[serde(untagged)]` helpers where a field has two forms:
- `MeshBlend`: `NORMAL` ↔ `"normal"`, `Additive` ↔ `"additive"`, `Multiplicative` ↔ `"multiplicative"`, any other `Blend` ↔ `{"color"?, "alpha"?}` (defaults omitted).
- `MeshMask`: decodes `{"meshes":[..],"inverted"?}` (→ masking sources) or `{"sources":[{"mesh"|"group", "mode"?, "threshold"?}],"inverted"?}`; encodes the `meshes` form when every source is a masking mesh without threshold, else `sources`. A source with both or neither of `mesh`/`group` fails to decode.
- Texture headers: `{ ...TextureHeader (flattened), "outside"? }` (omitted when `edge`).
- `MeshHeader.group`, `OpenedHeader.groups`, `FrameHeader.groups`: `#[serde(default, skip_serializing_if = …)]`.

Call sites: `MeshBlend::Normal` → `MeshBlend::NORMAL`; `MeshMask { meshes, inverted }` → `MeshMask::meshes(meshes, inverted)`; texture lists `.into()`; new fields via `..Default::default()` or explicit. In `gpu-renderer`, until Tasks 4–7 land, a mesh whose blend is not `NORMAL`/`Additive`/`Multiplicative`, a model with groups, a `Clear` texture, or a mask with a dodge source, threshold, or group source is refused as `InvalidPluginContent` with `"… is not drawn yet"` (temporary; Tasks 4–7 remove each, except group sources, which stay refused as `masks by groups are not drawn yet`).

- [ ] **Step 1: Write failing tests** in `protocol.rs`'s tests:
  - `old_mesh_messages_decode_to_today` — a hand-written opened header with `"blend":"additive"`, `"mask":{"meshes":[0],"inverted":true}`, no `groups`/`group`/`outside`, and an 8-byte payload decodes to `Additive`, `MeshMask::meshes(vec![0], true)`, `group == None`, `groups.is_empty()`, `outside == Edge`; a frame header without `groups` decodes with `groups.is_empty()`.
  - `todays_forms_are_encoded_when_they_fit` — `NORMAL` encodes as `"normal"`; `Blend { Screen, Over }` as `{"color":"screen"}`; `Blend { Normal, Atop }` as `{"alpha":"atop"}`; `MeshMask::meshes(vec![1, 2], false)` as `{"meshes":[1,2]}` (no `inverted`, no `sources`).
  - `groups_and_sources_round_trip` — a model with two groups (`Multiplicative` with a mask `{ sources: [Mesh(0) mask 0.5, Mesh(1) dodge], inverted: true }`; `Some(0)` parent with `Blend { AddGlow, Disjoint }` and a `Group(0)` source), a mesh with `group: Some(1)` and a `Clear` texture, and a frame with `groups: [GroupState { index: 1, visible: false, opacity: 0.25, multiply: [1.0, 0.5, 0.0], screen: [0.0, 0.0, 1.0] }]` round-trips through `serve_on` (as the existing round-trip tests do) to equal values.
  - `a_mask_source_names_one_target` — `{"sources":[{"mesh":0,"group":0}]}` and `{"sources":[{}]}` fail to decode.
- [ ] **Step 2: Run** `cargo test -p celesta-plugin` — expect compile errors / failures.
- [ ] **Step 3: Implement** the types and wire; fix every call site so `cargo build --workspace --all-targets` and `cargo build --workspace --all-targets` in `plugins/` succeed.
- [ ] **Step 4: Run** `cargo test -p celesta-plugin -p celesta-gpu-renderer -p celesta-plugin-host` — PASS; `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] **Step 5: Commit** `feat(plugin): mesh color and alpha blends, groups, clear textures, and mask sources on the wire`.

### Task 2: Model and frame validation

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs` (`invalid_model`; the per-frame checks in the meshes branch of `plugin_texture`)
- Test: `crates/gpu-renderer/src/mesh.rs` `#[cfg(test)]` (pure functions, no GPU)

**Interfaces — Produces:** `fn invalid_model(model: &MeshModel) -> Option<String>` (extended); `fn invalid_frame(model: &MeshModel, frame: &MeshFrame) -> Option<String>` (the new frame rules; today's per-mesh checks stay where they are); `fn group_chain(model: &MeshModel, mesh: usize) -> Vec<usize>` (the mesh's groups, innermost first); `fn is_drawn(info: &MeshInfo, state: &MeshState) -> bool` (`visible && opacity > 0.0 && !info.indices.is_empty()`), used by Tasks 6–7.

Model rules: each group's `parent` < its own index; nesting ≤ 8; each mesh's `group` < `groups.len()`; every mask (mesh's or group's) source's target in range; thresholds finite and in [0, 1]. Frame rules: each mesh index at most once; each `GroupState.index` < `groups.len()`, at most once, numbers finite; for each group, the positions of its drawn members (meshes `is_drawn` whose `group_chain` contains it) among the drawn meshes are contiguous.

Messages (exact): `group {g}'s parent {p} is not an earlier group`, `group {g} is nested more than 8 deep`, `mesh {m} is in group {g}, of {n}`, `a mask source names mesh {m}, of {n}` / `… group {g}, of {n}`, `mask threshold {t} is not between 0 and 1`, `frame lists mesh {m} twice`, `frame lists group {g}, of {n}`, `frame lists group {g} twice`, `group {g}'s drawn meshes are not drawn together`.

- [ ] **Step 1: Write failing tests** `refuses_groups_out_of_order_or_too_deep` (9 nested groups refused, 8 accepted), `refuses_bad_mask_sources_and_thresholds` (−0.1, 1.5, NaN refused; 0.0 and 1.0 accepted; out-of-range mesh and group), `refuses_a_mesh_listed_twice`, `refuses_unknown_or_repeated_groups`, `group_members_must_be_drawn_together` (meshes 0,1 in group 0, mesh 2 outside: drawn order [0,2,1] refused, [0,1,2] and [2,0,1] accepted; [0,2,1] with mesh 1 hidden accepted — the mask-only case; nested group 1 inside group 0 with its mesh between group 0's meshes accepted), each asserting the exact message.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer mesh::` — FAIL.
- [ ] **Step 3: Implement**; call `invalid_frame` after today's per-mesh checks.
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): validate mesh groups, mask sources, and frame order`.

### Task 3: Shared blend functions

**Files:**
- Create: `crates/gpu-renderer/src/blend.wgsl` (moved from `layer.wgsl`: `screen`, `hard_light`, `color_dodge`, `color_burn`, `soft_light`, `lum`, `min_channel`, `max_channel`, `sat`, `clip_color`, `set_lum`, `set_sat`, `saturate3`, `blend`)
- Modify: `crates/gpu-renderer/src/layer.wgsl` (those functions removed), `crates/gpu-renderer/src/renderer.rs:320` (load `concat!(include_str!("blend.wgsl"), include_str!("layer.wgsl"))` with `create_shader_module`, as `quantize.rs` does instead of `include_wgsl!`), `crates/gpu-renderer/src/mesh.rs` (`concat!(include_str!("blend.wgsl"), include_str!("mesh.wgsl"))`)

**Interfaces — Produces:**
- WGSL `fn blend(mode: u32, backdrop: vec3<f32>, source: vec3<f32>) -> vec3<f32>`: indices 0–16 exactly as `layer::blend_mode_index` (0 Normal, 1 Multiply, 2 Screen, 3 Overlay, 4 Add, 5 Difference, 6 Darken, 7 Lighten, 8 ColorDodge, 9 ColorBurn, 10 HardLight, 11 SoftLight, 12 Exclusion, 13 Hue, 14 Saturation, 15 Color, 16 Luminosity), plus 17 addGlow `source + backdrop` (unclamped), 18 linearBurn `max(source + backdrop - 1, 0)`, 19 linearLight `clamp(backdrop + 2*source - 1, 0, 1)`.
- Rust (`mesh.rs`): `fn color_blend_index(blend: MeshColorBlend) -> u32` — an explicit `match` to those numbers (MeshColorBlend's declaration order differs: `Add` is 4, not last); `fn alpha_blend_index(blend: MeshAlphaBlend) -> u32` (Over 0, Atop 1, Out 2, Conjoint 3, Disjoint 4).

- [ ] **Step 1:** Move the functions; add 17–19; add a `#[cfg(test)]` test `color_blend_indices_match_layers` asserting each of the 17 shared variants maps to `layer::blend_mode_index` of the same-named `BlendMode`.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer` — every existing layer blend test passes unchanged; the new test passes.
- [ ] **Step 3: Commit** `refactor(gpu-renderer): share blend functions between layers and meshes`.

### Task 4: Clear texture edges and mask sources

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs` (texture loading, vertex UVs, mask pass), `crates/gpu-renderer/src/mesh.wgsl` (`fs_mask`)
- Test: `crates/gpu-renderer/src/tests/plugin.rs`

**Interfaces — Produces:** `fn clear_padded_mips(width: u32, height: u32, pixels: &[u8]) -> (Vec<(u32, u32, Vec<u8>)>, [f32; 4])` — for a `Clear` texture: pad the straight-alpha base with a one-texel transparent ring, run `premultiplied_mips` on it, set the outermost texel ring of every level ≥ 1 to transparent, and return the levels with the UV transform `[scale_u, scale_v, offset_u, offset_v]` (`scale = size / (size + 2)`, `offset = 1 / (size + 2)` per axis, applied in plugin `v` convention). `LoadedMeshes` keeps one UV transform per texture (identity for `Edge`), applied when building vertices.

Masks: `MASK_FORMAT` canvases now hold coverage. Per distinct mask (key: its sources' targets, modes, threshold bits, and `inverted`): clear to 0 if any source masks else 1; draw each source in order with a mask pipeline whose blend is `src·1 + dst·(1 − src)` (masking: `One, OneMinusSrc`) or `src·0 + dst·(1 − src)` (dodging: `Zero, OneMinusSrc`); `fs_mask` outputs the texture alpha, or `f32(alpha > threshold)` when the source has one (threshold from a 16-byte uniform, −1 for none, in a bind group of the mask pipelines' own layout). `fs_main` reads coverage `c` and multiplies by `c`, or `1 − c` when inverted. A mask with a `Group` source stays refused.

- [ ] **Step 1: Write failing tests:**
  - `clear_textures_are_transparent_past_their_edges` — a 4x4 opaque white texture, `Clear`, on a quad whose UVs run −0.5…1.5 over a 64x64 canvas: (2, 32) and (61, 32) are `[0,0,0,0]`, (32, 32) opaque white; with `Edge`, (2, 32) is opaque white.
  - `clear_edges_do_not_widen_when_rotated` — the same quad rotated 45° about the canvas center: no pixel farther than 1.5 px outside the rotated UV square has alpha > 2.
  - `clear_edges_fade_within_a_texel_when_minified` — a 64x64 opaque texture with UVs −0.5…1.5 on a 16x16-pixel quad (level 2): alpha is 0 two pixels outside the UV square.
  - `masks_and_dodges_apply_in_order` — sources: A masks the left half, B dodges the left quarter, C masks the right quarter: coverage 0 in the left quarter, 1 in the second quarter, 0 in the third, 1 in the fourth (content shows where coverage is 1).
  - `mask_thresholds_cut_hard` — a source whose alpha is 100/255 on its left half and 200/255 on its right: threshold 0.5 → content only on the right at full opacity; none → ≈39 % / ≈78 %; 0.0 → both; 1.0 → neither.
  - `todays_masks_draw_as_before` — `draws_meshes_through_their_masks` keeps passing unchanged.
- [ ] **Step 2: Run** `cargo test -p celesta-gpu-renderer plugin::` — FAIL.
- [ ] **Step 3: Implement**; remove Task 1's refusals of `Clear`, dodge sources, and thresholds.
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): clear texture edges and ordered mask and dodge sources`.

### Task 5: Fixed-function equivalents

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs` (`Pipelines::draw` keyed by `(FixedBlend, cull)`)
- Test: `crates/gpu-renderer/src/tests/plugin.rs`

**Interfaces — Produces:** `enum FixedBlend { NormalOver, ScreenOver, ExclusionOver, NormalAtop, ScreenAtop, Out, AddGlowOver, Additive, Multiplicative }`; `fn fixed_blend(blend: MeshBlend) -> Option<FixedBlend>` (`Out` for any color with `Out`; `Multiplicative` also for `Blend { Multiply, Atop }`; `None` otherwise). Blend states as the spec's table (color / alpha, premultiplied); `Additive` and `Multiplicative` as today.

Test helper (in the test module): `fn formula(color: MeshColorBlend, alpha: MeshAlphaBlend, src: [f32; 4], dst: [f32; 4]) -> [f32; 4]` on premultiplied inputs, implementing the spec's formula (straight colors clamped, `as = 0` keeps the backdrop), using `celesta_composition::BlendMode::blend` for the 17 shared color blends and the three new formulas inline.

- [ ] **Step 1: Write failing tests** `fixed_equivalents_match_the_formulas` — for each `FixedBlend` except `Additive`: a 64x64 canvas, a backdrop quad of `[0.25, 0.5, 0.75]` at opacity 0.5 over the left half and nothing on the right, then a full-canvas quad of `[0.5, 0.5, 0.5]` at opacity 0.75 with the blend; left and right pixels within 2 of `formula`.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement** the pipelines; refuse only blends `fixed_blend` returns `None` for (until Task 6).
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): draw blends with fixed-function equivalents in one pass`.

### Task 6: Formula blends with backdrop copies

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs` (draw loop in passes; kept canvases; formula pipelines), `crates/gpu-renderer/src/mesh.wgsl` (`fs_formula`), `crates/gpu-renderer/src/compositor.rs` (`aligned_copy_columns` made `pub(crate)`)
- Test: `crates/gpu-renderer/src/tests/plugin.rs`

**Interfaces:**
- Consumes: `fixed_blend` (Task 5), `color_blend_index`/`alpha_blend_index` (Task 3), `is_drawn` (Task 2), `aligned_copy_columns`.
- `MeshUniform` gains `blend: [f32; 4]` = `[color index, alpha index, 0, 0]`.
- Produces: `fn texel_bounds(positions: &[[f32; 2]], canvas: [f32; 2], width: u32, height: u32) -> Option<(u32, u32, u32, u32)>` (x, y, w, h rounded out and clamped; `None` when empty); `struct MeshCanvases` kept on the loaded model (plugin canvas, backdrop, mask canvases, group canvas pool), each grown when a frame needs a larger size and reused otherwise; `fn ensure_texture(...) -> Result<&wgpu::Texture, GpuRenderError>` that reports allocation failure the way scene frames do (`ran_out_of_memory` in `scene.rs`).

Draw loop: walk the drawn meshes; consecutive meshes with `fixed_blend` `Some` share one render pass (load); a mesh with `None`: end the pass; if `texel_bounds` is `None` skip it; else widen its columns with `aligned_copy_columns`, `copy_texture_to_texture` that region from the canvas to the backdrop, then draw the mesh in its own pass with the formula pipeline (separate pipeline layout: texture, mask, uniforms, backdrop), scissored to the bounds.

`fs_formula` (after the mesh's premultiplied `color` exactly as `fs_main`, mask included):

```wgsl
let dst = textureLoad(backdrop, pixel, 0);                 // premultiplied
let a_s = color.a; let a_b = dst.a;
if a_s <= 0.0 { return dst; }                              // keep the backdrop
let cs = clamp(color.rgb / a_s, vec3(0.0), vec3(1.0));
let cb = select(vec3(0.0), clamp(dst.rgb / a_b, vec3(0.0), vec3(1.0)), a_b > 0.0);
let b = blend(color_mode, cb, cs);
var w: vec3<f32>;                                          // X, Y, Z
switch alpha_mode {
  case 0u: { w = vec3(a_s*a_b, a_s*(1-a_b), a_b*(1-a_s)); }
  case 1u: { w = vec3(a_s*a_b, 0.0, a_b*(1-a_s)); }
  case 2u: { w = vec3(0.0, 0.0, a_b*(1-a_s)); }
  case 3u: { w = vec3(min(a_s,a_b), max(a_s-a_b,0.0), max(a_b-a_s,0.0)); }
  default: { w = vec3(max(a_s+a_b-1.0,0.0), min(a_s,1.0-a_b), min(a_b,1.0-a_s)); }
}
return saturate(vec4(w.x*b + w.y*cs + w.z*cb, w.x + w.y + w.z));
```

- [ ] **Step 1: Write failing tests:**
  - `color_blends_match_the_formulas` — each of the 20 color blends with `over`, the Task 5 setup: within 2 of `formula`;
  - `alpha_blends_match_the_table` — `conjoint` and `disjoint` with `multiply`, and `overlay` with `atop`, same setup;
  - `color_without_alpha_is_clamped_under_a_formula_mesh` — an `additive` red quad on the clear canvas, then an `overlay`+`over` quad whose texture is transparent on its left half and alpha 0.5 on its right: the left keeps the red color byte-for-byte, the right equals `formula` with the clamped backdrop;
  - `formula_meshes_off_the_canvas_draw_nothing` — a `softLight` mesh at x −200…−100 and another straddling the right edge render without error, the second matching `formula` where it is on the canvas;
  - `todays_models_draw_the_same_pixels` — render `Quads` before (golden bytes captured in the test from a model built with today's fields only) and compare byte for byte after the loop rewrite;
  - `canvases_are_reused_across_frames` — two renders of the same model at the same size allocate the formula backdrop once (count through a `#[cfg(test)]` counter on `MeshCanvases`).
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement**; remove Task 1's refusal of non-fixed blends.
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer` — PASS.
- [ ] **Step 5: Commit** `feat(gpu-renderer): mesh blends that read the backdrop`.

### Task 7: Offscreen groups

**Files:**
- Modify: `crates/gpu-renderer/src/mesh.rs`, `crates/gpu-renderer/src/mesh.wgsl` (`fs_group`, `fs_group_formula`)
- Test: `crates/gpu-renderer/src/tests/plugin.rs`

**Interfaces — Consumes:** `group_chain`, `is_drawn` (Task 2); `fixed_blend` (Task 5); `texel_bounds`, `MeshCanvases`, the formula path (Task 6).

Group bounds: the union of `texel_bounds` of its drawn members (recursively), column-aligned like copies. A group canvas covers those bounds only; meshes drawn into it are offset by the bounds' origin (a per-pass viewport/offset uniform). Compositing reads the group canvas with `textureLoad`, applies multiply (on premultiplied color), screen (`c + s·a − c·s`), opacity, and mask coverage (in that order, as `fs_main`), then the group's blend through the fixed or formula path, over a quad of its bounds. A group's state is the frame's `GroupState`, or `GroupState::default()`.

Walk over the drawn meshes (`stack` = open groups, innermost last):

```text
for mesh in drawn meshes, in frame order:
    target = group_chain(mesh) reversed (outermost first)
    while stack is not a prefix of target: close(stack.pop())
    for g in target[stack.len()..]: open(g)        // a pooled canvas of g's bounds, cleared
    if every group in stack is visible with opacity > 0: draw mesh onto stack top (or the layer canvas)
close every group left
close(g): unless g is hidden or opacity 0, composite g's canvas onto its parent (or the layer canvas); return the canvas to the pool
```

- [ ] **Step 1: Write failing tests:**
  - `group_opacity_applies_to_the_group_as_one` — two overlapping opaque quads (red, then green) in one group at opacity 0.5: the overlap is `[0,128,0,128]` (premultiplied), not a mix with red;
  - `nested_groups_composite_inside_out` — group 1 (`multiplicative`) inside group 0 (opacity 0.5): pixels from `formula` applied twice;
  - `a_group_is_clipped_by_its_mask` — group mask on mesh 0 (left half): group content only on the left;
  - `group_colors_tint_the_group` — multiply `[1,0,0]`, screen `[0,0,1]` on a white member: `[255,0,255,255]`;
  - `a_hidden_group_draws_nothing_but_its_members_still_mask` — group hidden; a mesh outside it masked by a member shows where the member is;
  - `a_group_blend_reads_the_canvas_below` — a group with `overlay`+`over` over a translucent backdrop matches `formula`;
  - `group_canvases_are_bounded_to_their_members` — a group whose members cover a 16x16 corner of a 64x64 canvas uses a canvas no larger than 64x16 (aligned columns) — through the `#[cfg(test)]` counter.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement**; remove Task 1's refusal of groups.
- [ ] **Step 4: Run** `cargo test -p celesta-gpu-renderer` — PASS; `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] **Step 5: Commit** `feat(gpu-renderer): offscreen mesh groups`.

### Task 8: The Inochi2D plugin on the new features

**Files:**
- Modify: `plugins/inochi2d/src/lib.rs`, `plugins/inochi2d/examples/check.rs`, `docs/handoff/2026-11-29-inochi2d-prototype.md`

**Interfaces:**
- `struct NodeProps { blend_mode: String, mask_threshold: f32 }`; `fn node_props(bytes: &[u8]) -> Result<HashMap<u32, NodeProps>, PluginError>` — the INP header (magic `TRNSRTS\0`, big-endian `u32` JSON length, JSON), every node's `uuid` → its `blend_mode` (default `"Normal"`) and `mask_threshold` (default 0.5).
- `fn node_id(id: InoxNodeUuid) -> u32` — feeds `id` to a `Hasher` that records the single `write_u32` it receives (`InoxNodeUuid` derives `Hash` over its one `u32`); no `unsafe`.
- `fn part_blend(mode: &str) -> Option<MeshBlend>` and `fn composite_blend(mode: &str) -> (MeshBlend, bool /* warn */)` per the spec's two tables; `None`/`warn` produce one warning per mode: `{n} part(s) blended with {mode} are drawn normally` (parts) or `{n} composite(s) blended with {mode} are drawn as {blend}` (composites).

Changes:
- Composites become `MeshGroup`s (blend from `composite_blend`, mask from its sources); Parts drawn inside one get `group`. Frames list `GroupState`s from the composite's `Blending` (opacity, tint → multiply, screen tint → screen). Remove the flattening, its warning, the `lower` clip approximation, and the Multiply-composite inheritance.
- Masks: `MeshMask { sources, inverted: false }`, a source per Inox2D mask in order, `mode` from `MaskMode::Dodge`, `threshold: Some(node_props[source].mask_threshold)`; remove the mixed-mask warning.
- Textures `outside: Clear`; remove `padded_textures` (keep `unpremultiply` and the `v` flip).
- `check.rs` prints `groups: {n}` beside meshes and masked.

- [ ] **Step 1:** Unit tests in `lib.rs` `#[cfg(test)]`: `part_blends_follow_the_extension_path` and `composite_blends_follow_the_legacy_path` (each row of the spec's tables); `node_props_reads_the_json` (a hand-built INP byte string with two nodes, one with `"blend_mode": "Multiply", "mask_threshold": 0.25`, one with neither → defaults); `node_id_reads_the_uuid` (with Aka present, every Part id the collector sees is the `uuid` of a Part in the puppet's JSON; skipped without it).
- [ ] **Step 2: Run** `cd plugins && cargo test -p celesta-plugin-inochi2d` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests — PASS; with `plugins/inochi2d/assets/Aka.inx` and `Midori.inx` present (git-ignored; skip if absent), `cargo run --release -p celesta-plugin-inochi2d --example check -- inochi2d/assets/Midori.inx` prints `groups: 3`, and out-of-order frames equal in-order ones for both puppets.
- [ ] **Step 5:** `node scripts/plugins/build.mts plugins/inochi2d`; export `plugins/inochi2d/demo.tsx` and a scratch copy pointing at `Midori.inx` with `cargo run --release -p celesta-exporter -- --react … --frames 0,43 --plugin-dir plugins/dist`, before (the commit before Task 1) and after; check by eye: Midori's hair highlights are not white, her composites draw as one, no edge smearing on Aka's ears and hair. Record what MeshGroups still break (Midori's eyes). Keep the PNGs for the PR (Aka and Midori: seagetch, CC BY 4.0, credited).
- [ ] **Step 6:** Update the handoff note's "What the plugin works around" (now-core rows become "uses …"), "Not done" (MeshGroups, group mask sources, animated thresholds), and "Checks".
- [ ] **Step 7: Commit** `feat(plugins): draw Inochi2D composites as mesh groups and blends as mesh blends`.

### Task 9: Docs

**Files:**
- Create: `docs/handoff/2026-11-29-plugin-mesh-blend-offscreen.md` (what landed, where, checks; points to the spec)
- Modify: `docs/handoff/2026-11-01-plugin-system.md` ("Meshes" and the protocol table: blends, masks' sources, groups, `outside`, frame `groups`; the compatibility table; a pointer to the new note)
- Modify: `packages/website/content/en/docs/05-(more)/05-plugins.md` and `packages/website/content/ja/docs/05-(more)/05-plugins.md` (the program paragraph: "2D textured triangle meshes with their colors, masks, and blending" → color and alpha blends, offscreen groups, clear texture edges, ordered mask and dodge sources with thresholds; a plugin using them needs a Celesta range starting at this release)
- Modify: `skills/celesta/references/plugins.md` (the "A plugin's program answers each frame with either 2D meshes …" paragraph, same additions; the "cannot be drawn" row gains Task 2's messages and `masks by groups are not drawn yet`)

- [ ] **Step 1:** Write the note and edits.
- [ ] **Step 2: Run** `pnpm --filter @celesta.studio/website test` — PASS.
- [ ] **Step 3: Commit** `docs: mesh blends, offscreen groups, clear edges, and mask sources`.

### Final check

- [ ] `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `git diff --check`
- [ ] In `plugins/`: `cargo build --workspace --all-targets`, `cargo test -p celesta-plugin-inochi2d`, `cargo clippy -p celesta-plugin-inochi2d --all-targets -- -D warnings`
- [ ] `pnpm --dir scripts/plugins test`, `pnpm --filter celesta-plugin-inochi2d-js test`
- [ ] The flag sample (`examples/plugins/flag`, a root workspace member) is covered by `cargo test --workspace`
