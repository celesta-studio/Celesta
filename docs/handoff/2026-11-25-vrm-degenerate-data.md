# VRM plugin: refuse degenerate data at load

Issue #678, from two review threads on #668. Both cases failed silently on
malformed files. Clip keys past a bound now refuse the file when it opens,
as #668 already does for quaternion keys whose length is not finite; a
spring centre without an inverse is warned of and dropped.

## Specification

- **Spring centre without an inverse.** `Springs::read` drops the `center`
  of a spring that moves (at least one head–tail pair) when, at rest, the
  centre's linear part, composed in f64 from its and its ancestors' rest
  rotations and scales, has a smallest singular value (the square root of
  the least eigenvalue of `MᵀM`, in closed form) below `MIN_CENTER_SCALE`
  (1e-6), or the
  centre's f32 world matrix
  has a zero or non-finite determinant or a non-finite inverse. The spring
  then swings in model space, and loading warns: `VRMC_springBone spring
  {s} center, node {n}, cannot be inverted at rest (it and its ancestors
  scale an axis below 1e-6): the spring swings in model space instead` (or
  `(its world matrix cannot be inverted in f32)`). Composing in f64 means
  a rotated parent flattening an axis under a rotated child is caught even
  when f32 rounding leaves the world matrix a non-zero determinant and a
  finite inverse, while parent and child scales that cancel out (1e-7 under
  1e7) keep the centre. Inverting the f64 matrix is not enough: a matrix
  flattened on two axes rounds to an inverse that is finite and small. A scale short of 0
  (1e-10) is caught too: its inverse is finite but rounds the tails so far
  that the joints swing on their own. Dropping the centre was chosen over
  refusing the avatar: UniVRM opens such a file, the plugin refuses only
  what UniVRM's importer throws on, and a node scaled to 0 (a hidden
  accessory) is tolerated elsewhere (`look_at.rs`, `constraints.rs`). Node
  scales are not animated, so the rest decides whether the centre's axes
  collapse. A spring of one joint is never stepped, so its centre is not
  checked.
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

- `plugins/vrm/src/springs.rs`: `MIN_CENTER_SCALE` and the check after a
  spring's joints are built (skipped when it has none); the warnings go in
  `Springs::notices`, which `model.rs` adds to the model's notices.
- `plugins/vrm/src/vrma.rs`: `MAX_KEY` and the two checks in `Reader::read`.
- `plugins/vrm/src/synthetic.rs`: `SyntheticVrma::tangent`, every
  `CUBICSPLINE` tangent component (0 in the reference clip).
- `plugins/vrm/src/motion.rs`: `hips_past_f32_are_refused` now reaches the
  frame-time hips overflow through an avatar whose hips rest 3e32 m high,
  which scales a clip's 1e6 m of travel to 3e38 m, since a clip alone can no
  longer key 3e38.
- User guide (en and ja) and `skills/celesta/references/plugins.md` list
  the new refusals and the dropped centre.

## Checks

- `cargo test -p celesta-plugin-vrm` in `plugins/`: all pass, including
  `springs::tests::a_center_that_cannot_be_inverted_is_dropped` (a zero
  scale, a 1e-7 scale two levels up, an axis flattened under rotations
  whose composed matrix still inverts, a determinant rounding to 0, one
  overflowing; each warned with the exact message, the centre dropped, the
  tails finite, and a still spring holding its rest for a step),
  `a_center_within_f32_is_kept` (a 1e12 scale, and scales that cancel),
  `a_center_of_a_spring_that_never_moves_is_not_read`,
  `vrma::tests::keys_past_the_bound_are_refused` (values, translations,
  rotations, key times, and `CUBICSPLINE` in-tangents just past ±1e6, both
  signs), and `keys_at_the_bound_sample_finite` (keys at ±1e6 seconds and
  values with 1e6 tangents sample finite hips, rotations, and weights).
- `cargo clippy -p celesta-plugin-vrm --all-targets`: no warnings.
