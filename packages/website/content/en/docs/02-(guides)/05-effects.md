Effects change how a layer or a group looks: blur, shadows and glow, color correction, stylize effects, chroma key, shaders of your own, and blend modes. To position and group layers, see [Shapes & layout](/en/docs/layout/).

## Blur, shadows, and glow

Visual layers and groups accept blur, shadow, and glow, which can change every frame. Blur radii (up to 64 pixels) and shadow offsets use output pixels. Group effects apply to the combined children.

```tsx title="A glowing title with a shadow"
<Group glow={{ color: "#FFCC6680", blur: 12 }}>
  <Text style={{ fontSize: 96 }}
    shadow={{ color: "#000000B0", blur: 6, offsetX: 4, offsetY: 6 }}>
    Celesta
  </Text>
</Group>
```

## Color correction

Visual layers and groups also take color filters, which can change every frame: `brightness`, `contrast`, and `saturation` (1 keeps the color), `hue` (degrees to rotate the hue), `grayscale` and `invert` (0 to 1), `tint` (a color laid over the pixels, `{ color, amount }`), and `vignette` (0 to 1, or `{ amount, radius, softness }`; it darkens toward the edges of the layer’s box). Each works on the straight sRGB color, keeps alpha, and clamps its result, as CSS `filter` functions do. They apply after `shader`, in the order listed here, and before blur, shadow, and glow; the stylize effects below go around them. They run in preview, export, and the browser editor.

```tsx title="An old photograph"
<Image src="street.jpg" grayscale={1} tint={{ color: "#704214", amount: 0.35 }}
  contrast={1.1} vignette={0.6} />
```

To apply them in another order, or between custom shaders, pass their functions from `@celesta.studio/shader` to `shader` as an array: `shader={[ripple({ time }), grayscale(), vignette(0.6)]}`.

## Stylize effects

Visual layers and groups also take built-in stylize effects, whose values can change every frame. Sizes and distances are output pixels, angles degrees, and grids and centres follow the layer’s box.

- `pixelate` averages square cells. A number is the cells’ size.
- `halftone` draws a dot of each cell’s color whose area follows the cell’s brightness, transparent between the dots. A number is the grid’s size; `{ size, angle }` turns the grid (45 by default).
- `chromaticAberration` moves red and blue apart. A number is the offset; `{ offset, angle }` gives its direction.
- `wave` sways the pixels along a sine: `{ amplitude, wavelength, phase, angle }`. Animate `phase` to make it travel.
- `noise` adds grain, 0 to 1, or `{ amount, seed, monochrome }`. Without a `seed` the grain changes every frame, following the layer’s `useCurrentFrame()`, yet a frame always renders the same; give a `seed` to hold it still.
- `scanlines` darkens horizontal bands, 0 to 1, or `{ amount, spacing, thickness, offset }`.
- `zoomBlur` blurs toward a centre as a fast zoom would, 0 to 1, or `{ amount, centerX, centerY }`.

The props apply in this order: `chromaKey`, `pixelate`, `wave`, `zoomBlur`, `chromaticAberration`, the color filters, `halftone`, `noise`, then `scanlines`; all after `shader` and before blur, shadow, and glow. `@celesta.studio/shader` exports functions of the same names for the `shader` array, for another order. They run in preview, export, and the browser editor.

```tsx title="A worn videotape"
<Group chromaticAberration={3} noise={0.12} scanlines={{ amount: 0.4, offset: frame / 4 }}>
  …
</Group>
```

## Chroma key

`chromaKey` makes the colors near a key color transparent, to composite green-screen footage from a `<Video>` or an `<Image>` (or any other layer). A string is the key color; `{ color, tolerance, softness, spill }` tunes it:

- `tolerance` (0.2 by default): how near a color’s chroma (its BT.709 CbCr) must be to the key’s to become transparent. Brightness does not count, so the screen’s shadows key with the rest of it.
- `softness` (0.1): how far beyond `tolerance` colors fade back in, which softens the edges.
- `spill` (0.5), 0 to 1: how much of the key’s color cast to take out of what remains, keeping its brightness.

Neutral colors lie as far from the key as the key’s own chroma: 0.36 for `#00b140`, 0.60 for `#00ff00`. Keep `tolerance + softness` below that, or grays turn translucent too. The values can change every frame. `examples/greenscreen` keys footage Celesta draws itself.

```tsx title="Key a green screen"
<Video src="presenter.mp4" chromaKey={{ color: "#00b140", spill: 0.8 }} />
```

## Custom shaders

`defineShader` from `@celesta.studio/shader` defines a filter in WGSL. Write `fn effect(input: EffectInput) -> vec4f`, which returns each output pixel as premultiplied RGBA. Read the layer with `source_at(position)` (scene pixels, interpolated) or `source_load(pixel)`; past the layer's box, `source_at` reads transparent, while `source_at_mirrored(position)` folds the read back in and `source_at_clamped(position)` holds it at the edge, which avoids dark seams when a full-frame distortion reads past the frame; `input.uv` is the pixel’s place in the layer’s box, from 0,0 to 1,1, and `celesta` holds the scene size and that box. Declare parameters with `params` and pass their values with every use; time is a parameter too, so a shader follows sequences and freeze frames. Pass the result to any layer’s `shader` prop. Pass an array, such as `shader={[ripple({ time }), rgbSplit({ amount: 6 })]}`, to apply several shaders in order, each filtering the result of the one before; every shader sees the same layer box, and their paddings add up. The shader runs before the color filter props, blur, shadow, and glow, and writes only the layer’s box plus its `padding`. Import a `.wgsl` file as the source to edit it with highlighting; saving it reloads the preview. The WGSL may not bind resources of its own or declare entry points, workgroup variables (`var<workgroup>`, which are for compute shaders), or names starting with `celesta` in any letter case (such as `Celesta_x`), aliases, overrides, and parameter names included. If the GPU's shader compiler refuses a shader that passed these checks, the frame fails with an error naming the shader instead of crashing, and Celesta does not try that shader again until its source changes. Shaders run in preview and export, not in the browser editor.

```tsx title="A rippling title"
import { defineShader } from '@celesta.studio/shader';

const ripple = defineShader({
  name: 'ripple',
  wgsl: `fn effect(input: EffectInput) -> vec4f {
    let center = mix(celesta.content.xy, celesta.content.zw, vec2f(0.5));
    let offset = input.position - center;
    let wave = sin(length(offset) * 0.06 - params.time * 6.0) * params.amplitude;
    let direction = offset / max(length(offset), 1e-4);
    return source_at(input.position - direction * wave);
  }`,
  params: { time: 'f32', amplitude: { type: 'f32', default: 6 } },
  padding: 8,
});

<Text style={{ fontSize: 120 }} shader={ripple({ time: frame / fps })}>
  Celesta
</Text>
```

## Blend modes

Set `blendMode` on any layer to change how it combines with what is beneath it, as CSS `mix-blend-mode` does: `normal` (the default), `multiply`, `screen`, `overlay`, `add`, `difference`, `darken`, `lighten`, `colorDodge`, `colorBurn`, `hardLight`, `softLight`, `exclusion`, `hue`, `saturation`, `color`, or `luminosity`. They follow the W3C Compositing and Blending formulas; two-word names are camelCase (`colorDodge`, not CSS's `color-dodge`). On a `Group`, any mode other than `normal` draws the children together first, then blends the result as one layer.

```tsx title="A HUD that stays readable on light and dark scenes"
<Group blendMode="difference" opacity={0.8}>
  <Text x={48} y={48} style={{ fill: { type: 'solid', color: '#ffffff' } }}>
    REC 00:00:12
  </Text>
</Group>
```
