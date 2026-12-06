# Eased VRM motion fades (2026-12-06)

A motion's `fadeIn` can follow an easing curve:

```tsx
motions={[
  { src: './idle.vrma', loop: true },
  { src: './wave.vrma', from: 90, fadeIn: 12, fadeInEasing: 'ease-in-out' },
]}
```

`fadeInEasing` takes any keyframe `Easing` name. Without it the fade stays
linear and the output is unchanged.

## Implementation

- `<Vrm>` (`plugins/vrm/js/src/index.ts`) passes `fadeInEasing` through to
  `data.motions[i].fadeInEasing` when it is set, and throws when it is not
  a string (a function would otherwise vanish from the JSON and fade
  linearly).
- `MotionData` (`plugins/vrm/src/motion.rs`) reads it as
  `Option<celesta_composition::Easing>`, so an unknown name fails
  deserialization with the list of valid names, as keyframe easings do.
- The fade weight becomes `w = ease(τ / fadeIn)` through
  `celesta_composition::apply_easing`, now public, the same formulas
  keyframes use. The blend is unchanged (bones `slerp`, hips and
  expressions `lerp` by `w`), so the motion before fades out along
  `1 − w`. With no easing, `w = τ / fadeIn` exactly as before.
- Overshooting curves (`*-back`, `*-elastic`, `whip`) carry `w` outside
  0..1 for part of the fade; `slerp` and `lerp` extrapolate, so the pose
  briefly passes the new motion's. That matches what those easings do on
  keyframes.
- The weight depends only on `t`, so frames stay pure: spring stepping
  reads the eased pose at every step whatever order frames are asked in.

## Checks

- `cargo test` and `cargo clippy --all-targets -- -D warnings` in
  `plugins/vrm`: eased midpoint pose and expression weight, `linear` and no
  easing bit-identical, no change outside the fade, overshoot past the
  target, protocol parsing and rejection of unknown names, and eased fades
  identical scrubbed and played with springs.
- `cargo test -p celesta-composition`.
- `pnpm run build:runtime` and `pnpm --filter celesta-plugin-vrm-js test`.
- Rendered the synthetic avatar (lavapipe) fading from a held rest clip to
  a held clip with `happy` at 1, frames 15 to 27 at 30 fps with a
  12-frame fade, linear and `ease-in-out`.
