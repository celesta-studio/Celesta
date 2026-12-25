# Upload unresized images without copying their pixels

On a texture cache miss, an `Image` layer (or image particle) whose decoded
pixels fit the texture limit cloned all of them into a `DecodedImage`, though
the upload and the mipmaps only read them. It now shares them. The output
does not change.

- `DecodedImage::pixels` is `Arc<dyn Deref<Target = [u8]> + Send + Sync>`
  (`SharedPixels`), so it holds the image cache's `Arc<RgbaImage>` as well as
  the `Arc<Vec<u8>>` of a video frame or a PSD.
- `sized_image` (`prepare.rs`) returns the shared pixels, or resized ones for
  an image over the limit. The `DecodedImage` is still dropped right after the
  upload, so no pixels live longer than before.
- A cached texture's weak reference to its pixels (`drop_recomposited`, see
  [`2026-12-22-gpu-texture-budget.md`](2026-12-22-gpu-texture-budget.md)) has
  the same type. It still compares allocations, and does not keep the pixels.
- Each such miss copies `width * height * 4` bytes less: 8,294,400 for
  1920x1080, 33,177,600 for 3840x2160. No time was measured.

PSDs already shared their pixels, and text and rasterized paths move theirs.
`texture_image` (`mesh.rs`) still clones a plugin's RGBA texture: it returns an
`RgbaImage`, so sharing there is a different change.

`uploads_an_unresized_image_from_its_decoded_pixels` checks that the image
uses the decoded pixels' allocation, and that it draws the same bytes.
