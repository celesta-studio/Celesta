# Share full-screen render pipeline creation in gpu-renderer

`average.rs`, `effect.rs`, `mask.rs`, `quantize.rs` and `yuv.rs` each spelled
out the same render pipeline descriptor. They now call
`create_fullscreen_pipeline` (`pipeline.rs`) with what differs: label, layout,
shader, fragment entry point and color targets. The output does not change.

- The targets are a slice because the YUV chroma pass writes one or two.
- A target without a blend is `format.into()`: wgpu's
  `From<TextureFormat> for ColorTargetState` is `blend: None` and
  `ColorWrites::ALL`, as each file wrote out before.
- The average pass still passes its own additive blend.

Left as they are: `native_preview.rs` has the same descriptor but builds on
macOS only, and `shader.rs` names its vertex entry point `celesta_vertex`.

On lavapipe, with `CELESTA_REQUIRE_GPU=1`, a temporary hook in
`ReadbackLayout::unpad_into` hashed every frame plane the
`celesta-gpu-renderer` tests read back: 2,255 hashes from 389 tests, equal
before and after.
