# VRM plugin: refuse degenerate data at load

Issue #678, from two review threads on #668. Both cases failed silently on
malformed files. Clip keys past a bound now refuse the file when it opens,
as #668 already does for quaternion keys whose length is not finite; a
spring centre whose scale is unsafe or whose rest inverse is unusable is
warned of and dropped.

## Specification

- **Spring centre fallback.** `Springs::read` drops the `center` of a spring
  that moves (at least one head–tail pair) if the product of the minimum
  absolute scale components of its centre and each ancestor is below
  `MIN_CENTER_SCALE` (1e-6), or if the centre's f32 rest world matrix has a
  zero or non-finite determinant or a non-finite inverse. Rotations preserve
  length, so the scale product lower-bounds the centre's smallest singular
  value across poses. This deliberately drops some centres that invert at
  rest: animated rotations can break the cancellation of nonuniform scales.
  It also catches zero scales even if the rounded f32 matrix appears to
  invert. This is a scale bound, not a check of f32 inversion in every pose.
  The warning names the spring and centre node, gives the reason, and says
  the spring swings in model space instead. UniVRM opens such a file, so
  Celesta warns instead of refusing the avatar. A one-joint spring never
  steps and its centre is not checked.
- **Clip keys past a bound.** `vrma::Reader::read` refuses a sampler whose
  key times, values, or `CUBICSPLINE` tangents have a magnitude past
  `MAX_KEY` (1e6): `animation {a} sampler {i} has a {path} past ±1e6, the
  most a clip's keys may be` (`{path} in-tangent` or `{path} out-tangent`
  for a `CUBICSPLINE` tangent; key times: `... has a key time past ±1e6
  seconds ...`). Within that bound neither `LINEAR` (`a + (b − a)·s`) nor
  the Hermite spline (tangents scaled by the key interval, at most 2e6, so
  terms of at most about 2e12) overflows `f32`. Key times are bounded too because the spline multiplies
  tangents by the interval. The bound also makes the old overflow case of
  `rotations` (finite components whose squared length overflows) refused
  earlier, by the bound.

## Implementation

- `plugins/vrm/src/springs.rs`: build the log-scale bounds in node pre-order
  once, on the first moving spring with a centre, and cache each centre's
  check. Warnings still name each spring and go in `Springs::notices`,
  which `model.rs` adds to the model's notices.
- `plugins/vrm/src/vrma.rs`: `MAX_KEY` and the two checks in `Reader::read`.
- `plugins/vrm/src/synthetic.rs`: `SyntheticVrma::tangents`, the in- and
  out-tangents repeated across `CUBICSPLINE` components (0 by default).
- `plugins/vrm/src/motion.rs`: `hips_past_f32_are_refused` now reaches the
  frame-time hips overflow through an avatar whose hips rest 3e32 m high,
  which scales a clip's 1e6 m of travel to 3e38 m, since a clip alone can no
  longer key 3e38.
- The English and Japanese `09-vrm.md` guides,
  `skills/celesta/references/vrm.md`, and
  `plugins/vrm/skills/celesta-vrm/SKILL.md` document the refusal and fallback.

## Checks

- `cargo test -p celesta-plugin-vrm` in `plugins/`: all pass, including
  `springs::tests::a_center_that_cannot_be_inverted_is_dropped` (a zero
  scale, a 1e-7 scale two levels up, flattened axes under rotations,
  and determinant overflow), `a_center_within_f32_is_kept` (a 1e12 scale
  and a rotated, anisotropically scaled centre),
  `nonuniform_scales_that_cancel_only_at_rest_do_not_keep_a_center`,
  `dropped_centers_warn_per_spring_with_shared_ancestry`,
  `a_center_of_a_spring_that_never_moves_is_not_read`,
  `model::tests::opening_a_model_warns_of_a_dropped_spring_center`,
  `vrma::tests::keys_past_the_bound_are_refused` (values, translations,
  rotations, key times, and both `CUBICSPLINE` tangents past ±1e6, both
  signs), and `keys_at_the_bound_sample_finite` (keys at ±1e6 seconds and
  values with 1e6 tangents sample finite hips, rotations, and weights).
- `cargo clippy -p celesta-plugin-vrm --all-targets`: no warnings.
