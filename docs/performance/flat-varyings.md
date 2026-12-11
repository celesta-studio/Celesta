# What a per-instance value costs a fragment on an Apple GPU

Decision: on Apple GPUs, `layer.wgsl`'s per-instance float values reach the
fragments through the default (perspective-correct) interpolation instead of
`@interpolate(flat)`, and the rect shader reads the values the vertex
shader only passes on from the instance buffer. The overdraw scene renders
about 14% faster and every frame compared is byte-identical. Other GPUs
keep `flat` varyings.

This follows [`instances-overdraw.md`](instances-overdraw.md), which found
that a fragment pays for each `flat` value it reads and left the cause open.

## Method

Apple M4 MacBook Air (no fan), macOS 26.6.2, wgpu 30 on Metal, release
builds. Base is `ae6963e9` (a pipeline per kind of content; the checks were repeated on `2ebd69e8`). The scene is
[`instances-overdraw.tsx`](../../crates/react-bridge/examples/instances-overdraw.tsx):
99,000 opaque circles at 3840x2160, 60 frames (`--to 2`), about 77 billion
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
- A flat float costs 0.11–0.25 s over these 77 billion fragments (the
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

### The compiled code

The Metal toolchain's `applegpu-nt` translates a metallib and a pipeline
script (`.mtlp-json`: functions, attachment format, blend state) into the
GPU's own code for a named GPU; `applegpu_g16g` is the M4's. The toolchain
ships no disassembler for it (`metal-objdump` knows the `agx3` target but
has "no instruction printer"), so the code was compared as bytes, between
fragment functions that differ in one thing. Each returns
`fract(v.rgb * 0.01 + v.a)` of one `float4` with a run-time alpha, through
the layer pipeline's blend state:

| Fragment function | Code | Against the function that reads nothing |
| --- | ---: | --- |
| Constant colour, alpha the constant 1 | 138 bytes | no blend code at all |
| Constant colour, run-time alpha | 250 bytes | — |
| `v` `[[flat]]` | 344 bytes | four 6-byte instructions, one per component, placed before everything else |
| `v` `[[center_no_perspective]]` | 350 bytes | four more of the 10-byte instruction that already fetches `uv` |
| `v` `[[center_perspective]]` | 386 bytes | those four, one more for a shared term, and a 8-byte instruction per component after them |
| `v` from a buffer by a flat `uint` | 336 bytes | one 6-byte flat instruction and the load |

What this adds:

- A flat `float4` is fetched one component at a time, by an instruction of
  its own kind, not the one that interpolates. That is why the cost follows
  floats and not locations.
- Flat is the *shortest* code of the three and the slowest to run, so the
  cost is in what that instruction does, not in how many there are.
- Perspective interpolation is the screen-space instruction plus a
  per-component correction, and costs about the same to run as without it.
- With a constant alpha of 1 the blend is compiled away (138 bytes against
  250), which is what lets the GPU treat the draw as opaque.

Not established:

- What the flat instruction does that takes longer than interpolating:
  the code cannot be disassembled with Apple's tools and no document
  describes it. A guess: it reads the primitive's stored coefficients from
  memory per fragment, where interpolation runs in dedicated hardware.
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

The Metal toolchain (`xcodebuild -downloadComponent MetalToolchain`) is
what "The compiled code" above used:

```sh
xcrun metal -std=macos-metal2.4 -c t.metal -o t.air && xcrun metallib t.air -o t.metallib
xcrun applegpu-nt -arch applegpu_g16g -platform_version macos 26.0 26.0 \
  t.metallib -N t.mtlp-json -o t.gpu
```

`t.gpu` holds one Mach-O per shader, whose `__text` is the GPU code.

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
| `fill` and `rect` from the instance buffer, the rest on the default interpolation | 4.45 s | −13% | not compared |
| `fill` alone from the instance buffer, the rest on the default interpolation | 4.77 s | −6% | not compared |
| Everything from the instance buffer, nothing recomputed (timing only: the vertex-computed values replaced by stand-ins) | 3.9–4.0 s | about −22% | wrong picture |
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
  but the arithmetic comes back 77 billion times. Reading less from the
  buffer (`fill` alone, or without the opacity) is slower than reading all
  three, so the costs do not simply add. The stand-in row shows what is
  left if the vertex-computed values (the inverse matrix, its translation,
  the coverage cap) also came from the buffer: about 0.4 s more. They
  would have to be computed on the CPU to the same bits the vertex shader
  computes under Metal's fast math, which no test could keep true across
  OS releases, so that was not tried.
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
interpolation does not, for some primitives of the masks workload. Rive's
comment says the same of `[[center_no_perspective]]`. It cannot be avoided
short of rounding the values in the fragment shader, which is a different
shader. Which primitives of masks are affected was not narrowed down.

The check found no such fragment in SUPERNOVA, where the `linear` shader
flipped 346 pixels, so those are not explained by it: either the values
differ only under fragments the check cannot see (below), or the compiler
rounds the `linear` shader's arithmetic differently. Not established.

The compiled code fits this: `linear` is the bare interpolation
instruction, so whatever error the interpolation has reaches the shader,
while perspective applies a correction term computed by the same
interpolation, in which that error cancels. That it cancels to the last
bit is what the check shows, not something the arithmetic guarantees.

The switch covers every Apple GPU on Metal (any adapter whose name starts
with "Apple": M and A series, and the paravirtual device of a macOS VM),
which is wider than what was measured here, an M4. Beyond it: a reviewer's
Metal check on an M5 found perspective interpolation of constants exact
over about 3.3 billion fragments, with varying w and near-plane clipping,
and the GPU tests, which compare with the CPU renderer, pass on the
paravirtual device CI runs on. The shader truncates and compares some of
these values (`u32(input.rect.x)`, the clip and gradient indices, the kind),
so a GPU where one came back a last bit low would draw visibly wrong
layers, not pixels a code off; the GPU tests would fail there.

The check covers fragments that end up visible or are drawn with blending;
a red fragment under a later opaque one would be hidden.

## What was implemented

Both byte-identical alternatives, for Apple GPUs on Metal only
(`layer_shader_source` in `pipeline.rs`):

- **(d)** `layer.wgsl` is compiled without `@interpolate(flat)` on its
  float varyings. The integer ones stay flat, as WGSL requires.
- **(b)** the instance buffer is also bound as a storage buffer (binding 3
  of the clips' group), the vertex shader passes the instance index, and
  `fs_plain_rect` reads `rect`, `fill` and the opacity from the buffer.

Every other adapter compiles the file as written and reads the varyings:
that an interpolated constant comes back exact was only shown on Apple
GPUs, and flat is not known to be slow elsewhere. The binding and the
index are there on every adapter; only the shader's use of them differs.

A device binds less of a buffer as storage than the largest buffer it
creates (128 MiB against 256 MiB by default, 932,067 instances against
1,864,135), so `instance_values` binds the instances from the start of the
buffer that fit. A draw of plain rects that reaches past them (ten motion
blur samples of 100,000 particles do) runs `fs_plain_rect_varyings`, the
same shader reading varyings, which is (d) alone: a frame holds as many
instances as before, and such a draw is about 5% slower than one within
the binding.

Three binaries (base, (d) alone, (d) and (b)), five alternating rounds
with 30 s rests:

| Overdraw scene, 60 frames | Base | (d) | (d) and (b) |
| --- | ---: | ---: | ---: |
| Render, median (range) | 4.99 s (4.95–5.09) | 4.51 s (4.44–4.59) | 4.27 s (4.26–4.45) |
| Change | — | −10% | −14% |
| Wall, median | 5.34 s | 4.92 s | 4.62 s |

`celesta-bench run --frames 120 --size 1920x1080`, milliseconds per frame,
base against (d) and (b), five alternating rounds with 25 s rests, median:

| Workload | Base | Implemented | Change |
| --- | ---: | ---: | ---: |
| supernova | 23.51 | 22.99 | −2.2% |
| nebula | 4.118 | 3.706 | −10.0% |
| spectra | 2.825 | 2.700 | −4.4% |
| rings | 0.912 | 0.917 | +0.5% |
| blur | 4.332 | 4.246 | −2.0% |
| ribbons | 0.460 | 0.435 | −5.4% |
| text | 0.566 | 0.520 | −8.1% |
| shapes | 1.052 | 1.052 | 0.0% |
| masks | 0.905 | 0.880 | −2.8% |
| images | 0.625 | 0.550 | −12.0% |
| shaders | 1.113 | 1.060 | −4.8% |
| shader-chain | 1.327 | 1.259 | −5.1% |
| shader-nest | 1.687 | 1.453 | −13.9% |
| color-filters | 1.320 | 1.258 | −4.7% |

rings' ranges overlap (0.910–0.920 against 0.913–0.925 ms); nothing is
slower beyond that.

The built binary's dumps are byte-identical to the base's on all 14
workloads and the three overdraw stills, and `cargo test -p
celesta-gpu-renderer` passes (488 tests, with the GPU and CPU comparisons
running on the Apple path).

The larger gain is still not shading what opaque particles hide (the
constant-alpha observation above shows what the GPU does once it knows a
draw is opaque: 0.85 s); see
[the design](../superpowers/specs/2026-12-11-opaque-overdraw-design.md).
The instance buffer's storage binding added here is the one that design
asks for to read instances in reverse order.
