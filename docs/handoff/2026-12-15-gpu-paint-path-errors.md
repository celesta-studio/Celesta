# GPU paint and path error variants (2026-12-15)

Part of #701 ("Error variants for paint and path failures").

## Specification

`GpuRenderError::Text` ("could not rasterize GPU text") also wrapped failures
that have nothing to do with text, so a bad colour in a `<Rect>` gradient stop
read as a text failure. Two variants now carry them:

- `Paint` ("invalid GPU paint: ..."): a rect's fill or stroke
  (`resolve_rect_paint`) and an `Instances` layer's colour (`parse_color`).
- `Path` ("could not draw GPU path: ..."): path flattening (`outline_paths`)
  and CPU path rasterization (`place_paths`).

`Text` stays for font loading (`prepare_draws`) and text rasterization
(`text.rs`). Both new variants are scene errors in `is_scene_error`, as `Text`
was, so callers that tell scene errors from GPU failures behave as before.
The wrapped `RenderError` and its message are unchanged.

## Checks

- `tests::reports_a_bad_shape_colour_as_a_paint_or_path_error` renders a rect
  and a path filled with `ink`. Before the change both returned `Text`.
- `error::tests::scene_errors_are_told_apart_from_gpu_failures` covers the
  new variants.
