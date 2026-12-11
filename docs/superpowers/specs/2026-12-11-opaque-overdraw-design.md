# Skipping what opaque particles hide: design

Status: implemented on 2026-12-11, with the differences below. Measured in
[`opaque-occlusion.md`](../../performance/opaque-occlusion.md); recorded in
[the handoff note](../../handoff/2026-12-11-opaque-occlusion.md).

What was built differs from "Design" in these ways:

- **A pass of its own instead of pipeline variants.** A qualifying run is
  a `GpuDraw` with `occluded` set, and the canvas's pass is split around
  it: the run draws in a pass with the depth attachment (cleared to 0,
  colour loaded), everything else in passes without one. Only two
  pipelines are new (`PipelineKind::PlainRectCores` and
  `PlainRectOccluded`); no other pipeline has a depth variant, and a
  frame without a qualifying run is encoded as before.
- **The reverse order comes from the vertex shader.** The cores are one
  draw without a vertex buffer, 18 vertices per instance, that reads the
  instances from `instance_values` and counts down from the run's last.
- **A run need not be all opaque.** An instance that is not opaque, or is
  too small, gets a core without area and is blended in order where no
  later core covers it.
- **The inset is `footprint.x + footprint.y`**, taken from the box and
  from the corner radius: at least twice what coverage 1 needs, so no
  core fragment depends on how the scene position is interpolated.
- **Which runs**: at least 1,024 instances whose cores cover the canvas
  four times over, ending within the frame's first 2^22 instances and within the ones
  `instance_values` binds.
- **Off on Apple GPUs**, where it was not measured.

The open questions, answered:

- Scenes that never qualify are not slower (measured).
- Whether `Greater` rejects a quad's own core does not matter for the
  pixels: a fragment in its own core that passed would blend the same
  colour with alpha 1 again.
- A preview's fitted viewport needs nothing: coverage is evaluated at the
  fragment's scene position, and every point of a core has coverage 1
  whatever a target pixel's size (tested).

## Goal

99,000 opaque circles stretched over a 4K frame shade about 1.3 billion
pixels per frame, the frame about 155 times over
([instances-overdraw.md](../../performance/instances-overdraw.md)). Almost
all of them are hidden by a later circle. After the per-kind pipelines, a
frame still takes about 84 ms to render, and what is left is the cost of
shading every one of those pixels. Shading only the pixels that show would
take a frame close to the cost of filling it once (about 14 ms).

Non-goals: translucent particles, gradients, clipped or stroked rects,
images. They keep today's path.

Anti-goal: any change in the pixels. The GPU renderer must draw what it
draws today, and stay as close to the CPU renderer as it is.

## What the order means

Layers composite source-over in painter's order. For one pixel, write its
fragments in that order as `f0, f1, … fn`. A fragment whose alpha is
exactly 1 replaces everything under it:
`src·1 + dst·(1 − 1) = src`, exactly, on the float canvas. So the pixel's
final value is the last fragment with alpha 1, then every later fragment
blended over it in order. Fragments before it do not matter.

A rect's fragment has alpha 1 where all of these hold:

- the fill is a flat colour with alpha 255, and the layer's opacity is 1;
- it has no clip (the clip's coverage is exactly 1 otherwise only inside
  it);
- its coverage is exactly 1: `rect_distance` is at most −0.5 and the
  coverage cap is 1 (the rect is at least a pixel wide both ways).

Call the pixels of a rect where coverage is exactly 1 its core, and the
rest of its quad its edge.

## Approaches

1. **Depth-tested cores, then edges** (recommended). For a run of
   qualifying rects, draw every core first with depth writes, then every
   quad in painter's order with a depth test that rejects what a later
   core covers. Exact by the argument above; needs a depth attachment.
2. **CPU occlusion culling**: drop particles wholly covered by later
   cores before writing instances. Finding them needs a coverage
   structure over 99,000 ellipses every frame, on the CPU, and it only
   removes whole particles: a particle that shows one pixel is shaded in
   full. Rejected: more CPU work for a smaller saving.
3. **Reverse order with destination-alpha blending** (front to back,
   `dst + src·(1 − dst.a)`). No depth buffer, but every fragment is still
   shaded, the arithmetic differs from source-over in the last bits, and
   it cannot mix with layers below the run. Rejected: it breaks the
   anti-goal and saves nothing on a GPU without early rejection.
4. **Leave it to the tiler.** Apple's GPUs remove hidden opaque fragments
   on their own, but only for draws without blending, and a rect's edge
   needs blending. This is approach 1 with the hardware doing the depth
   test, and it still needs the cores drawn as their own opaque geometry.

## Design (approach 1)

### Which draws

A `GpuDraw` of `DrawContent::PlainRect` whose instances are all opaque
(above) and that is worth it: at least a few thousand instances, and the
sum of their cores' areas at least a few times the canvas's area. Both are
known while `write_instances` runs. Everything else draws as today.

### Geometry

The core is drawn as a polygon inscribed in the pixels of exact coverage,
pulled in by one more pixel so rasterization at its border cannot land on
an edge pixel:

- a rect without rounding: its own box, inset by 1.5 pixels of its
  footprint;
- a rounded rect or circle: an octagon inscribed in the rounded outline
  inset the same way (about 90% of a circle's area; a square would be
  64%).

The vertex shader builds it from the same instance and the vertex index,
as it builds the quad today, so no second instance buffer is needed: the
core draw uses 18 vertices per instance (six triangles) instead of 6.

### Passes

Depth is the instance's index in the frame's instance buffer, which
already grows in painter's order: `depth = (index + 1) / 2^24`, exact in a
32-bit float depth buffer up to 16.7 million instances (more falls back to
today's path). The canvas pass gets a depth attachment cleared to 0.

At the run's place in painter's order:

1. **Cores**, in reverse instance order, depth test `Greater`, depth
   write on, with the same fragment entry point as today
   (`fs_plain_rect`) and the same blend state. Inside a core it returns
   alpha 1, so blending writes the fill exactly as today. Using the same
   entry point matters: another shader that writes "the same" colour can
   round it differently
   ([instances-overdraw.md](../../performance/instances-overdraw.md)).
2. **Quads**, in painter's order, depth test `Greater`, depth write off.
   A fragment under a later core fails the test. A fragment inside its
   own core fails too (equal depth), so only edges are shaded.

Reverse order in step 1 lets a GPU that shades immediately reject hidden
core fragments early; a tiler does not need it. wgpu draws instances in
buffer order, so the reverse order comes from the vertex shader reading
instance `first + count − 1 − i` through a storage binding of the instance
buffer, or from a second, reversed copy of the run's instances. The second
is simpler and costs 144 bytes per instance.

Every other draw in a pass with a depth attachment uses depth test
`Always` and no write, with its own depth so later runs still order
against it correctly: a later run's fragments always have a greater index
than an earlier run's cores, so they pass; an earlier layer is already on
the canvas when the run starts. A later layer drawn over the run is not
tested against it.

### Pipelines

A pipeline's depth state must match its pass, so every layer pipeline
gets a second variant for passes with a depth attachment
(`PipelineKind` × `{no depth, depth}`), created on first use like today's.
Only a canvas whose steps hold a qualifying run gets the attachment; a 4K
`Depth32Float` texture is 33 MB.

### Why the pixels do not change

- Step 1 writes, for each pixel, the topmost core's fragment: the same
  entry point, the same instance values, and alpha exactly 1, so the
  blend writes the fill's colour as source-over does today.
- Step 2 blends, in order, exactly the fragments that come after that
  core in painter's order.
- The scene position a fragment computes from is interpolated over a
  different triangle in step 1 than today. It only feeds the coverage,
  which is 1 across the inset core either way, and a flat fill does not
  read it.
- The CPU renderer is unchanged, and
  `crates/gpu-renderer/src/tests/instances.rs` keeps comparing against
  the same `Rect` layers, which take the same path once the run
  qualifies. A new test compares a qualifying run against the same run
  with the feature off, byte for byte.

## Expected gain

The overdraw scene shades about one frame of cores plus the edges that
show, instead of 155 frames. A constant-colour shader over the same
geometry renders 60 frames in 0.86 s against 5.06 s, which bounds what is
left once hidden fragments are gone; the estimate is 1 to 1.5 s.

## Open questions

- Whether the depth attachment and the second pipeline variants slow
  scenes that never qualify. They should not exist for those frames at
  all; measure the generic workloads.
- Whether `Greater` with equal depths rejects a quad's own core on every
  backend exactly as assumed (depth values are computed in the vertex
  shader from the same integer in both steps).
- The thresholds for "worth it".
- Preview (`RenderQuality::Draft`) draws through a fitted viewport: the
  inset must be in target pixels there.
