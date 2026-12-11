# Opaque-core early rejection for GPU Instances

## Scope and implementation

This prototype branches from #1009 at `2ebd69e8` and implements its
[core/edge design](../superpowers/specs/2026-12-11-opaque-overdraw-design.md)
for dense, axis-aligned, opaque shape instances. The CPU renderer is unchanged.
Clipped or translucent shapes, images, composited frames and scaled targets
keep the ordinary drawing path.

Preparation marks qualifying runs and makes the instance buffer available to
the core vertex shader. The encoder creates a depth attachment only for an
eligible target. Run eligibility estimates the remaining core using the
shader's shared inset, based on the smaller axis scale, so non-uniform
scaling cannot qualify a run whose cores collapse. At each qualifying run's
place in painter order, it draws
conservatively inset cores front to back (highest instance index first),
followed by the usual quads in painter order. Only cores write
depth; the quads fail the strict depth comparison over their own cores or any
later core. Both use the existing plain-rect fragment shader. Ordinary draws
in that pass neither read nor write depth for ordering.

## Tesla T4 (Vulkan)

Five alternating runs, 60 frames per run, 3840×2160, 99,000 circles.
The GPU numbers are medians over frames after discarding the first five.
The wall time includes the React bridge, drawing, YUV conversion and readback,
but not video encoding. The timestamp harness is not part of the patch.

| Metric | #1009 (individual runs) | Prototype (individual runs) | Median before → after |
| --- | --- | --- | --- |
| GPU scene commands, ms/frame | 35.144, 35.471, 33.230, 34.184, 31.145 | 9.406, 7.606, 6.404, 7.469, 4.150 | 34.184 → 7.469 (−78%) |
| Render pipeline wall, s | 2.635, 2.607, 3.088, 2.852, 2.934 | 2.639, 2.568, 2.507, 2.308, 2.383 | 2.852 → 2.507 (−12%) |

Five ordinary benchmark runs per version, 120 frames at 1920×1080:
`shapes` went from 8.0284 to 7.9504 ms/frame and `rings` from 13.3907
to 12.2137 ms/frame (medians). Neither showed a regression in this sample.

Same-scene 4K captures: `~/.devin-files/instances-overdraw-before.png` and
`~/.devin-files/instances-overdraw-after.png`. They are byte-identical
(SHA-256 `0423aa823c9fb353a334ec3c0dacb347cac4cc8e8d0d31bbeafd4d0c3b7f7a2c`).

After rebasing, frame 0 of the same scene on the T4 is byte-identical
between the updated base (`d2c3018c`) and this branch:
`~/.devin-files/instances-overdraw-rebase-before.png` and
`~/.devin-files/instances-overdraw-rebase-after.png`
(SHA-256 `555a576f2e780d59eea6c8aa8072a66b2fe6f0453831ddd4f2faea490c47255e`).

## Validation limits

- Rebasing onto #1009 with #1011 keeps the Apple buffer-backed fragment
  lookup and its varying-based fallback. The reversed core pass forwards
  the same particle index it uses for vertex storage loads to the fragment
  shader. A test forces fragment-side buffer reads with flat varyings and
  compares the fragment and vertex fills for distinct particles, with
  and without core rejection. On the T4, the baseline painter path had
  zero mismatches; before the fix, the split path had 168. Affected
  fragments had the expected index but read zero for the indexed fill.
  The core vertex shader now uses the existing instance-values binding
  and the same pipeline layout as the edge and painter draws. The forced
  lookup test passes on the T4 and lavapipe. Parity on actual Apple Metal
  hardware is still unverified.

- The new exact GPU parity test exercises two qualifying runs, translucent
  draws between and above them, and the fallback path, including a dense
  non-uniformly scaled run whose cores would collapse.
  Removing the lower run or either translucent draw from the reference
  scene must change its pixels.
- Repeated device creation within one test process lost the Vulkan adapter on
  the T4, even with serial tests. Running each test in a fresh process, as
  nextest does in CI, gave 475 passed / 10 failed / 2 ignored before and
  476 passed / 10 failed / 2 ignored after, with the same ten failures and
  the new parity test passing. The baseline's
  `blurs_inside_a_plane_in_output_pixels` also independently fails on this
  adapter: actual `[254, 0, 0, 254]`, expected `[255, 0, 0, 255]`.
- The full GPU renderer suite on CI's Linux software Vulkan driver
  (lavapipe) reported 486 passed, 0 failed, 2 ignored after the change.
