# GPU textures stay cached up to a budget (2026-12-22)

`GpuRenderer::prepare_draws` dropped every cached texture the frame did not
use. A PSD character's mouth and blink states, the slides of a loop, and
blinking text were uploaded (and, but for text, mipmapped) again each time
they came back. The CPU caches behind them (`ImageSources`, `PsdSources`)
keep a byte budget instead, so only the GPU half was repeated. Neither the
code nor the history (`caed1680`, which added the cache) gives a reason for
the per-frame eviction.

## Specification

`crates/gpu-renderer/src/texture_cache.rs`:

- `TEXTURE_BUDGET`: 256 MiB and 1024 textures. Past either, the least
  recently used go first. The current frame's textures never go.
- It counts every cached texture, the current frame's included. The cache
  therefore holds the larger of the budget and what the frame needs, and a
  frame over the budget keeps nothing else, as before. Counting only the
  unused ones would add 256 MiB on top of the heaviest frame.
- `ONE_OFF_BUDGET`: at most 64 MiB and 256 of the textures no longer in use
  may be ones a single frame drew. Counters, typed text, and a scaling SVG
  bring a new texture every frame; they push out each other, not a mouth
  that comes back. A texture's second frame takes it out of this group.
- Bytes are read from the texture: its format's texel size over every mip
  level. A driver's alignment and padding are not known. The entry limit
  covers small textures, where they matter most.
- `evict` runs after the layer walk (before the frame's new text is
  uploaded, and also when the walk failed) and again after new text. Until
  it runs, a frame's new images are held on top of the budget, as they were
  on top of the last frame's textures.

All figures are provisional: nothing here has been run on a small GPU.

### Stale content

- Images: `drop_stale_revisions`. An upload for a new
  `DisplayImage::revision` drops the asset's textures of other revisions,
  except those the same frame drew (one id with two files).
- PSD: `PsdSources` still keys by asset id and does not look at the file
  again until its own budget makes it drop the document. Composites have no
  revision, so a texture remembers (weakly) the pixels it was made from. If
  it comes back after a frame without it and the composite is another one,
  it is uploaded again (`drop_recomposited`), as before this change.
- Fonts: a new `fonts_revision` still drops every text texture and layout.
- Render quality and size: the raster scale, pixel size, and text window are
  in the keys. The old ones are not drawn, and age out.
- Projects: the editor makes a new `GpuRenderer` for each document it opens.
- Plugin and `Space` layers, and video, do not use this cache.

### Text layouts

`text_sizes` is kept too: a text in a plane, or too large for one texture,
is measured on every frame that draws it, cached texture or not. An entry is
a few numbers and its key, so it has a count (`MAX_TEXT_SIZES`, 1024) and no
order: past it, all but the current frame's go.

### Memory

- An entry keeps its key, the `wgpu` handles, and a few numbers on the CPU.
  The weak reference does not keep the pixels.
- Each `GpuRenderer` has a cache of its own: the editor's preview has one,
  and so does each export or still job while it runs. A preview and one
  export can hold 512 MiB between them. `wgpu` does not report a GPU's
  memory, so the budget does not depend on it. For scale, one 3840x2160
  half-float canvas is 63 MiB.

## Measurements

Counts from a release build on lavapipe, `origin/main` (`20fb15a3`) against
this change, with temporary counters in `upload_texture`. A hash of every
frame's pixels was equal in all five. The one placeholder texture a renderer
starts with is left out.

| Scene | Uploads | Mip generations | MiB uploaded | Peak MiB cached |
| --- | --- | --- | --- | --- |
| `examples/feature-tour`, dialogue chapter (frames 840-1019), talking PSD | 375 → 317 | 27 → 7 | 71.9 → 20.3 | 3.4 → 20.2 |
| Eight 1920x1080 slides, 8 frames each, 3 loops | 24 → 8 | 24 → 8 | 253.1 → 84.4 | 10.5 → 84.4 |
| Two counters, typing, blinking and scaling text, 400 frames | 1263 → 858 | 0 → 0 | 69.1 → 37.9 | 0.9 → 16.8 |
| `examples/feature-tour`, type chapter (frames 600-719) | 193 → 187 | 0 → 0 | 5.3 → 5.3 | 1.1 → 5.3 |
| An SVG scaling 1x to 5x, 200 frames, nothing comes back | 200 → 200 | 0 → 0 | 706.1 → 706.1 | 8.5 → 71.9 |

No scene reached 256 MiB, so they do not argue for more. The slides need
84 MiB and a 1200x2400 portrait 15 MiB a state, so much less would drop
content like theirs. The last row is what the one-off limit costs at most:
64 MiB and the frame's own.

## Checks

`cargo test -p celesta-gpu-renderer --lib texture_cache` covers the uploads
of a talking PSD against a fresh renderer's pixels, blinking text, text on a
plane, mip bytes, the eviction order by bytes and by count, a frame over the
budget, one-off text beside a texture that comes back, a changed image and
PSD file, and the text layout bound.
