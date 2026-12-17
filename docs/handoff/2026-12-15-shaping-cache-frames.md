# Shaping cache keeps the last frame's layouts (2026-12-15)

Part of #701 ("The shaping cache clears all 32 entries on the 33rd").

## Problem

`TextRasterizer::shaped_buffer` cleared all cached layouts when a 33rd
was inserted. A CPU-rendered frame with more than 32 distinct texts
cleared the cache partway through, so every frame reshaped every text.

## Change

- Each cached layout records the frame that last used it
  (`ShapedBuffer::last_used`), as `GpuRenderer` does with
  `texture_generation`.
- `CpuRenderer::render` calls `TextRasterizer::begin_frame` (crate-private).
- When the cache holds 32 layouts, an insert drops only the layouts that
  neither this frame nor the last one used. A frame's texts therefore stay
  cached however many there are, and the cache stays bounded by the texts
  of two frames.
- A rasterizer that never starts a frame (the React bridge's measurer, the
  GPU renderer's rasterizers, forks) clears at 32 as before.
- No new dependency (`lru` was not added; see #569).

## Checks

- `a_frame_with_more_than_32_texts_reuses_its_layouts_on_the_next_frame`
  renders a 40-text scene twice and checks that the second frame reuses
  all 40 layouts. It failed before the change (8 cached after a frame).
- `layouts_the_last_frame_did_not_use_are_evicted` pins the eviction policy.
- `oversized_text_does_not_evict_cached_layouts` still pins the bound
  without frames.
