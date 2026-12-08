# VRM plugin precision (#697, output-changing part)

The tasks of #697 that change output bits, in one change so the frames
move once. The bit-identical tasks are in
`2026-12-07-vrm-cleanups.md`.

## What changed

- **`f32` keys interpolate without overflow.** `Key for f32` and a fade's
  expression blend use `vrma::lerp`. It is `a + (b − a) · s` as before
  while `b − a` is finite, and `a · (1 − s) + b · s` (as glam's `lerp`
  takes vectors) only where the difference overflows, as it does for
  `3e38 → −3e38`, which gave −∞ at the midpoint. The weighted sum
  everywhere rounded twice, and turned a weight of exactly 0.5 (0.6875 →
  0.265625 at 4/9, from 24 fps keys at frames 0 and 9 sampled at frame 4)
  into 0.50000006, which turns a binary expression on (Devin review on
  #981). So ordinary weights are bit-identical to before. This is on top
  of a load-time bound on clip keys (#678), not instead of it. Checked by
  `a_weight_halfway_between_keys_stays_half` (clip) and
  `a_fade_halfway_between_weights_stays_half` (fade).
- **A huge rest rotation is refused.** A node rotation whose squared
  length overflows `f32` (components past about 1.8e19) used to normalize
  to `(0, 0, 0, 0)`, drawing the node and its children as a point:
  `node {n}'s rotation is too large to make unit length`.
- **Unkeyed bones rest exactly.** `Retarget::apply` writes a bone's
  `rest_local` when the pose has no rotation for it, instead of
  `rest_local · (rest_world⁻¹ · 1 · rest_world)`, which rounds: a lone
  `hips.y` track no longer moves every humanoid bone by an ulp.
  `hips_world` and `apply` take the source hips rest as an `Option`
  (`None`: already in the avatar's space) in place of the exact float
  equality `source_hips_rest == self.hips_rest`.
- **Tracks through cursors.** `celesta_composition::KeyframeCursor`
  gains `KeyframeCursor::keyframes`, for a `KeyframeAnimation<f64>`
  without its `Animatable`. The tracks are read through
  `tracks::TrackCursors`: once per frame for the frame's pose, and once per
  request for its spring steps, whose times rise, so an axis's segment is
  found in constant time on average instead of a linear scan per step.
  Values are composition's `lerp`, whose `eased == 0` shortcut keeps a
  held key's value exactly, so a held `-0.0` now reads `-0.0`.
  `KEYFRAMES_PER_UNIT` goes from 8 to 1,024 to match.

## Measured

Release build, Apple Silicon laptop:

- The synthetic avatar with a 2-joint spring and a `head.yaw` track of
  18,000 keyframes (10 minutes at 30 fps), a cold `frame(599.0, …)`, best
  of 5: 0.141 s before, 0.014 s after (one keyframe: 0.013 s). The track
  cost about 3.6 µs a step before and about 55 ns after.
- Frames against `main`, from the bit-identity harness of
  `2026-12-07-vrm-cleanups.md`: the scene models, notices, and frames
  without motions or tracks are unchanged. Frames with motions or tracks
  differ by about 1e-6 in Seed-san's and the UV animation sample's
  numbers (3e-7 for the latter), and by up to 5e-4 where springs or
  constraints integrate those differences (Seed-san's hair, the twist
  sample's rolls).
- Drawn at 960×540 (Seed-san with `test.vrma` looped, a head sway, and
  `happy`), 128 of the full-body frame's pixels and 34 of the bust's
  differ, at edges, by at most 37 and 12 of 255.

## Checks

- `cargo test -p celesta-plugin-vrm --locked` with
  `CELESTA_REQUIRE_GPU=1` and `CELESTA_VRM_SAMPLES_DIR`, in `plugins/`;
  `cargo test -p celesta-composition`; fmt and clippy for both.
- New tests: `keys_of_opposite_signs_interpolate_without_overflow`,
  `fades_blend_expressions_without_overflow`,
  `a_rotation_too_large_to_normalize_is_refused`,
  `bones_no_track_turns_rest_exactly` (fails before: `LeftHand` at
  `w = 0.99999994`), and the cursor's `keyframes` constructor checked
  against `evaluate_f64` in `a_cursor_matches_evaluate_at_increasing_times`.
