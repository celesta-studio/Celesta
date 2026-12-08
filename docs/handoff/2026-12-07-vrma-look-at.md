# VRMA look-at playback

A VRMA clip can move the eyes without an explicit `<Vrm lookAt>` prop.
If the prop is set, it wins; if neither the prop nor the clip gives a
gaze, the eyes still look straight ahead. Seed-san's demo now plays the
gaze in the official `test.vrma` instead of overriding it with the camera.

The clip loader reads the rotation channel of
`VRMC_vrm_animation.lookAt.node` in the first glTF animation, using the
same validation, interpolation, and budgets as for bone rotations.
The gaze keys count toward clip duration, so they hold and loop with
the rest of the clip. Motion fades slerp the gaze quaternions, with
identity (straight ahead) where a clip has no gaze. The frame converts
the result from extrinsic ZXY to the plugin's yaw and pitch convention
and applies it through the avatar's existing bone or expression
look-at stage. Spring steps do not sample gaze.

## Validation

- The VRM Rust tests ran with `CELESTA_REQUIRE_GPU=1` and lavapipe
  through `scripts/plugins/run-cargo.mts plugins test -p celesta-plugin-vrm --locked`.
  The new synthetic cases check sampling, validation, hold/loop/fade,
  prop priority, no-gaze frames, and out-of-order frames.
  The optional `vrma_moves_seed_san` test also passed with the official
  Seed-san and `test.vrma` files; the other optional samples were not run.
- The VRM package build, all-targets Clippy, and workspace rustfmt check
  passed. After `pnpm run build:runtime`, the VRM Vitest suite passed
  all 20 tests.
- The before/after PNGs show frame 30 (1 s) of the same 960×540
  close-up of Seed-san with a generated gaze-only clip that turns from
  identity to +75° about Y. Both renders use the GPU renderer and VRM
  provider with lavapipe. Only the eye region differs.
