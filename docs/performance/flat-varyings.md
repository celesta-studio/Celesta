# What a per-instance value costs a fragment on an Apple GPU

Decision: on Apple GPUs, `layer.wgsl`'s per-instance float values reach the
fragments through the default (perspective-correct) interpolation instead of
`@interpolate(flat)`. The overdraw scene renders about 10% faster and every
frame compared is byte-identical. Other GPUs keep `flat`.

This follows [`instances-overdraw.md`](instances-overdraw.md), which found
that a fragment pays for each `flat` value it reads and left the cause open.

## Method

Apple M4 MacBook Air (no fan), macOS 26.6.2, wgpu 30 on Metal, release
builds. Base is `ae6963e9` (a pipeline per kind of content). The scene is
[`instances-overdraw.tsx`](../../crates/react-bridge/examples/instances-overdraw.tsx):
99,000 opaque circles at 3840x2160, 60 frames (`--to 2`), about 96 billion
fragments. Times are the exporter's render seconds.

Shader variants were loaded into one binary at run time through a
throwaway environment override of `layer.wgsl`, so only the shader differs
between runs; variants that need another binding used a second binary.
Variants ran in alternating rounds with 10–12 s of rest before each run;
tables show the median of three rounds unless noted. Ranges were within
0.15 s of the median, except where given.

Pixels were compared on `celesta-bench run --frames 10 --dump` (14
workloads at 1920x1080) and on frames 0, 29 and 59 of the overdraw scene,
against the same dumps of the base.

## Two things the earlier floor hid

**A fragment shader whose alpha is the constant 1 is not overdrawn.** With
`return vec4(…, 1.0)` the scene takes 0.85 s whatever else the shader reads
(0.86 s with four flat `vec4`s). With an alpha that is 1 at run time but not
at compile time (`clamp(uv.x + 2.0, 0.0, 1.0)`) the same constant colour
takes 1.16 s and four flat `vec4`s take 4.98 s. The likely reason: the
blend folds away at compile time, the draw becomes opaque to the GPU, and
its hidden-surface removal shades only the top circle. That is a guess from
the timings; nothing reports it. The "constant colour, 0.86 s" floor and
the "reading an interpolated value is free" rows of the earlier note were
measured this way and are not the cost of shading every fragment. Every
variant below has a run-time alpha.

**Interpolated values are not free.** They cost about two thirds of a flat
one.

## Scaling

The fragment shader sums the values named and returns them as a colour.

| Fragment shader reads | Render | Over nothing |
| --- | ---: | ---: |
| Nothing per instance | 1.16 s | — |
| 1 flat `vec4<f32>` | 1.86 s | +0.70 |
| 2 flat `vec4`s | 2.91 s | +1.75 |
| 4 flat `vec4`s | 4.98 s | +3.82 |
| 7 flat `vec4`s | 8.07 s | +6.91 |
| 1 `linear` `vec4` | 1.56 s | +0.40 |
| 2 `linear` `vec4`s | 2.02 s | +0.86 |
| 4 `linear` `vec4`s | 3.34 s | +2.18 |
| 7 `linear` `vec4`s | 5.36 s | +4.20 |
| 4 perspective `vec4`s | 3.61 s | +2.45 |
| 7 perspective `vec4`s | 5.82 s | +4.66 |

By floats and by locations:

| Fragment shader reads | Render | Over nothing |
| --- | ---: | ---: |
| 1 float of one flat `vec4` | 1.27 s | +0.11 |
| 2 floats of one flat `vec4` | 1.42 s | +0.26 |
| 4 floats of one flat `vec4` | 1.86 s | +0.70 |
| 1 float from each of 4 flat `vec4`s | 1.88 s | +0.72 |
| 4 flat `f32`s at 4 locations | 1.84 s | +0.68 |
| 1 float from each of 7 flat `vec4`s | 2.66 s | +1.50 |
| 1 float from each of 4 `linear` `vec4`s | 1.59 s | +0.43 |
| 1 flat `vec4<u32>`, cast back to floats | 1.86 s | +0.70 |
| 1 flat `u32` | 1.25 s | +0.09 |
| 1 flat `vec4`, three more written by the vertex shader and not read | 1.86 s | +0.70 |
| 4 flat `vec4`s, three more written and not read | 4.97 s | +3.81 |
| 1 flat `vec4`, each component used three times | 1.95 s | +0.79 |
| 1 `vec4` from a storage buffer, indexed by a flat `u32` | 1.63 s | +0.47 |
| 4 `vec4`s from a storage buffer | 2.57 s | +1.41 |
| 7 `vec4`s from a storage buffer | 3.78 s | +2.62 |

The same variants with a quarter of the fragments (the scene at 1920x1080)
and with a quarter of the primitives (24,750 circles of twice the
diameter, the same area):

| Fragment shader | 3840x2160 | 1920x1080 | A quarter of the circles |
| --- | ---: | ---: | ---: |
| Nothing per instance | 1.16 s | 0.40 s | 1.01 s |
| 4 flat `vec4`s | 4.98 s | 1.45 s | 4.57 s |
| 4 perspective `vec4`s | 3.61 s | 1.06 s | 3.31 s |
| The rect shader (base) | 4.95 s | 1.43 s | 4.56 s |
| The rect shader, perspective | 4.46 s | 1.27 s | 4.13 s |

What this establishes:

- The cost follows the **floats the fragment shader reads**: four floats
  cost the same from one `vec4`, from four `vec4`s, or from four scalar
  locations. Packing values into fewer locations gains nothing.
- A flat float costs 0.11–0.25 s over these 96 billion fragments (the
  first few less than the rest), an interpolated one about 0.15 s, and a
  float read from a storage buffer about 0.09 s plus about 0.1 s for the
  index.
- `u32` costs the same as `f32`.
- What the vertex shader writes and the fragment shader does not read
  costs nothing, so the size of the vertex output is not the cost.
- Using a value more than once costs little; reading it is the cost.
- The cost is per fragment, not per primitive or per tile: it falls with
  the fragment count and barely moves with the primitive count.
- The arithmetic of the rect shader is almost free. It reads 15 flat
  floats and 2 interpolated ones and takes 4.95 s; four flat `vec4`s
  summed take 4.98 s.

## Mechanism

Established:

- naga writes these as plain Metal stage-in members, one per WGSL
  location, flat ones marked `[[flat]]`, the others
  `[[center_perspective]]`:

  ```metal
  struct fs_plain_rectInput {
      metal::float2 uv_3 [[user(loc0), center_perspective]];
      metal::float4 size_opacity_kind [[user(loc1), flat]];
      metal::float4 rect [[user(loc2), flat]];
      metal::float4 fill [[user(loc3), flat]];
      …
      metal::float2 world_2 [[user(loc6), center_perspective]];
      …
      uint path_tile_1 [[user(loc9), flat]];
      metal::float4 inverse_4 [[user(loc10), flat]];
      metal::float4 inverse_translation_caps_1 [[user(loc11), flat]];
      metal::float4 projection [[user(loc12), flat]];
  };
  ```

  Nothing is packed, reordered or emulated, and `LayerInstance` reaches the
  vertex shader as ordinary per-instance vertex attributes.
- wgpu-hal 30 compiles with `MTLCompileOptions` defaults plus
  `preserveInvariance`. It exposes no setting for fast math or for the
  interpolation Metal uses.
- On Apple's GPU, per the Asahi Linux reverse engineering
  ([Mesa's Asahi driver notes](https://docs.mesa3d.org/drivers/asahi.html)),
  a fragment shader gets a varying from a coefficient register: an
  interpolated one through the `iter` instruction, a flat one by loading
  the coefficients with `ldcf`. Both are per-fragment instructions, which
  agrees with a cost per fragment and per value read.
- Others have seen flat cost more than interpolated in native Metal: Rive's
  Metal shaders leave values that could be flat on the default
  interpolation with the comment that it "is also faster than flat on M1"
  ([`metal.glsl`](https://skia.googlesource.com/external/github.com/rive-app/rive-cpp/+/4dca26e43bfa2f062e0bd793bc4940fd45dc910f/renderer/shaders/metal.glsl)).
  The slow flat varyings reported against WebGL on Metal
  ([WebKit 246335](https://bugs.webkit.org/show_bug.cgi?id=246335), ANGLE
  8566) are a different thing: ANGLE rewriting index buffers to emulate
  OpenGL's last-vertex provoking convention. wgpu and Metal both take the
  first vertex, so none of that happens here.

Not established:

- Why `ldcf` (or whatever Apple's compiler emits for `[[flat]]`) is slower
  per float than `iter`. No Apple document describes it, and the compiled
  GPU code was not inspected.
- Whether other Apple GPU generations behave like the M4.

### Xcode's tools

`xcrun xctrace record --template 'Metal System Trace' --launch -- …` does
record the exporter from the command line, and `xctrace export` reads the
trace. The trace holds GPU intervals and one GPU counter ("RT Unit
Active"). The counter sets that would show where a fragment's time goes
and the shader profiler's per-line timeline are recording options of the
Instruments window; `xctrace --show-recording-options` lists none for
them, and their tables were empty. So the cause was not confirmed with
Apple's profiler. A template saved from Instruments with the "Performance
Limiters" counter set and the shader timeline turned on could be passed to
`xctrace --template` to go further.

The Metal compiler toolchain is not installed on this machine, so the AIR
for the MSL above was not inspected either.

## Alternatives

The rect shader of the overdraw scene (`fs_plain_rect`) under each
alternative, and its pixels against the base. "Identical" is byte-identical
on all 14 bench workloads and the three overdraw stills.

| Variant | Render | Change | Pixels against base |
| --- | ---: | ---: | --- |
| Base: per-instance values `flat` | 5.09 s | — | — |
| Same shader, body rewritten with locals (control) | 5.10 s | 0% | identical |
| **Per-instance floats on the default interpolation** | **4.58 s** | **−10%** | **identical** |
| Per-instance floats `linear` | 4.04 s | −21% | masks 30, supernova 346 pixels, one code |
| Pass-through values from the instance buffer, vertex-computed ones flat | 4.53 s | −11% | identical |
| The same, vertex-computed ones on the default interpolation | 4.39 s | −14% | identical |
| Everything from the instance buffer, recomputed per fragment | 4.75 s | −7% | nebula 61, ribbons 479, spectra 59, supernova 239; overdraw about 5,100 a frame; up to two codes |
| Rect-local position interpolated from the vertices | 4.51 s | −11% | masks 16, nebula 224, ribbons 793, spectra 93, supernova 384; overdraw about 13,000 a frame; up to two codes |
| The same, the rest on the default interpolation | 4.18 s | −18% | the same pixels |
| The same, the rest `linear` | 3.67 s | −28% | the same, masks 46, supernova 729 |

- **(a) Packing** into fewer locations: no gain, since the cost is per
  float (see Scaling). The rect shader already reads only the floats it
  uses.
- **(b) The instance buffer as a storage buffer**, read in the fragment
  shader by a flat instance index. Reading only the values the vertex
  shader passes through (`rect`, `fill`, opacity) is identical and gains
  as much as (d); with (d) on top, 14%. Reading everything and redoing the
  vertex shader's work (the inverse matrix, the coverage cap) per fragment
  changes pixels and is slower: a storage read is cheaper than a flat one,
  but the arithmetic comes back 96 billion times.
- **(c) More in the vertex shader**: interpolating the rect-local position
  saves the two flat floats of the inverse translation, and changes
  thousands of pixels because the position is no longer computed from the
  scene position. The distance still needs the inverse matrix, so little
  else can move.
- **(d) Interpolated instead of flat.** The default interpolation is
  identical; `linear` is faster and is not.
- **(e)** Metal has no other qualifier for a per-primitive value, and
  wgpu-hal exposes neither fast math nor invariance beyond
  `preserveInvariance`, which is already on.

### Why `linear` changes pixels and the default does not

A shader that draws a pixel red wherever an interpolated copy of a
per-instance value differs from the flat value, run over every entry point
and every workload (counts of red pixels beyond the 3,360 red pixels
SUPERNOVA has of its own):

| Copy interpolated as | Values checked | Red pixels |
| --- | --- | --- |
| default (perspective) | every per-instance float | 0 in every workload and overdraw still |
| `linear` | `fill`, the inverse matrix, its translation and caps | masks 345,473 |
| `linear` | `rect`, size and opacity, `stroke` | masks 242,742 |
| `linear` | projection, blend, clip, sampling | 0 |

So on this GPU, perspective-correct interpolation of a value that is equal
at all three vertices returns it bit for bit, and screen-space `linear`
interpolation does not, for some primitives of the masks workload. That is
why `linear` flipped pixels in SUPERNOVA: its values arrive a last bit
off. Rive's comment says the same of `[[center_no_perspective]]`. It
cannot be avoided short of rounding the values in the fragment shader,
which is a different shader. Which primitives of masks are affected was
not narrowed down.

The check covers fragments that end up visible or are drawn with blending;
a red fragment under a later opaque one would be hidden.

## What was implemented

(d) with the default interpolation: `layer_shader_source` in `pipeline.rs`
compiles `layer.wgsl` without `@interpolate(flat)` on its float varyings
when the adapter is an Apple GPU on Metal. The integer `path_tile` stays
flat, as WGSL requires. Every other adapter compiles the file as written:
that an interpolated constant comes back exact was only shown here, and
flat is not known to be slow elsewhere.

The built binary against the base binary, five alternating rounds with
30 s rests:

| Overdraw scene, 60 frames | Base | Implemented | Change |
| --- | ---: | ---: | ---: |
| Render, median (range) | 5.00 s (4.93–5.09) | 4.45 s (4.43–4.93) | −11% |
| Wall, median | 5.34 s | 4.77 s | −11% |

The 4.93 s is the last run of the sitting; the other four were 4.43–4.47 s.

`celesta-bench run --frames 120 --size 1920x1080`, milliseconds per frame,
the same two shaders in one binary, five alternating rounds with 25 s
rests, median:

| Workload | Base | Implemented | Change |
| --- | ---: | ---: | ---: |
| supernova | 23.72 | 23.11 | −2.6% |
| nebula | 4.136 | 3.757 | −9.2% |
| spectra | 2.813 | 2.652 | −5.7% |
| rings | 0.911 | 0.916 | +0.5% |
| blur | 4.379 | 4.289 | −2.1% |
| ribbons | 0.457 | 0.446 | −2.4% |
| text | 0.549 | 0.529 | −3.6% |
| shapes | 1.058 | 1.056 | −0.2% |
| masks | 0.906 | 0.889 | −1.9% |
| images | 0.622 | 0.566 | −9.0% |
| shaders | 1.114 | 1.069 | −4.0% |
| shader-chain | 1.324 | 1.277 | −3.5% |
| shader-nest | 1.689 | 1.496 | −11.4% |
| color-filters | 1.312 | 1.276 | −2.7% |

rings' ranges overlap (0.908–0.912 against 0.913–0.920 ms); nothing is
slower beyond that.

The built binary's dumps are byte-identical to the base's on all 14
workloads and the three overdraw stills, and `cargo test -p
celesta-gpu-renderer` passes (485 tests, with the GPU and CPU comparisons
running on the interpolated shader).

Not implemented: (b)'s pass-through read from the instance buffer. It is
byte-identical too and would take the overdraw scene from −10% to about
−14%, for a fourth storage binding, a `STORAGE` instance buffer whose bind
group is rebuilt when the buffer grows, and a second way for `fs_plain_rect`
to get its values. Worth it only if this scene matters more than that.

The larger gain is still not shading what opaque particles hide (the
constant-alpha observation above shows what the GPU does once it knows a
draw is opaque: 0.85 s); see
[the design](../superpowers/specs/2026-12-11-opaque-overdraw-design.md).
