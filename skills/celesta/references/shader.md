# Custom WGSL filters (`@celesta.studio/shader`)

Write custom GPU fragment filters with `defineShader` when built-in layer props (`blur`, `shadow`, `glow`, `blendMode`, `pixelate`, `halftone`, `chromaticAberration`, `wave`, `noise`, `scanlines`, `zoomBlur`, `chromaKey`, color filters) are not enough, or combine custom and built-in filters in a custom execution order.

## Contents

- [Define and attach a shader](#define-and-attach-a-shader)
- [WGSL environment and EffectInput](#wgsl-environment-and-effectinput)
- [Parameters and padding](#parameters-and-padding)
- [Sampling past layer bounds](#sampling-past-layer-bounds)
- [Ordering built-in filters in the shader array](#ordering-built-in-filters-in-the-shader-array)
- [Errors and platform notes](#errors-and-platform-notes)

## Define and attach a shader

Call `defineShader` at module top level (never inside a component). `.wgsl` imports bundle as strings and hot-reload on save:

```tsx
import { Text, useCurrentFrame, useVideoConfig } from '@celesta.studio/react';
import { defineShader } from '@celesta.studio/shader';
import rippleWgsl from './ripple.wgsl';

const ripple = defineShader({
  name: 'ripple',
  wgsl: rippleWgsl,
  params: { time: 'f32', amplitude: { type: 'f32', default: 6 } },
  padding: 8,
});

function Title() {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  return <Text shader={ripple({ time: frame / fps })} fontSize={120} color="#ffffff">CELESTA</Text>;
}
```

- Pass a single shader or an array `shader={[ripple({ time }), vignette(0.5)]}` on any visual layer or `<Group>`.
- `shader` runs **before** layer `blur`, `shadow`, and `glow` props (to blur before a shader, put `blur` on an inner `<Group>` and `shader` on an outer `<Group>`).

## WGSL environment and EffectInput

Define `fn effect(input: EffectInput) -> vec4f` (helper functions, structs, and constants allowed):

```wgsl
fn effect(input: EffectInput) -> vec4f {
    let center = mix(celesta.content.xy, celesta.content.zw, vec2f(0.5));
    let offset = input.position - center;
    let dir = offset / max(length(offset), 1e-4);
    let wave = sin(length(offset) * 0.06 - params.time * 6.0) * params.amplitude;
    return source_at(input.position - dir * wave);
}
```

| Identifier | Meaning |
| --- | --- |
| `input.position` | Output pixel center in scene pixels (`(0.5, 0.5)` is top-left pixel). |
| `input.uv` | Normalized `(0..1, 0..1)` across `celesta.content` (extends outside `0..1` inside `padding`). |
| `celesta.scene_size` | `vec2f(width, height)` of the scene. |
| `celesta.content` | `vec4f(left, top, right, bottom)` of the layer's untransformed/transformed draw bounds in scene pixels. |
| `source_at(pos)` | Bilinear sample at scene `vec2f` (transparent outside drawn content). |
| `source_at_clamped(pos)` / `source_at_mirrored(pos)` | Clamps or mirror-folds `pos` to `celesta.content` edge pixel centers (prevents dark transparent borders on inward-pulling lens/ripple effects over full-bleed layers). |
| `source_load(pixel)` | Exact texel fetch at `vec2i` scene coordinates. |
| `premultiply(c)` / `unpremultiply(c)` | Straight ↔ premultiplied RGBA conversion. |
| `params.<key>` | Uniform parameters declared in `params`. |

- Colors read and returned are **premultiplied sRGB** `0..1`.
- Never declare `@group`/`@binding`, entry points (`@fragment`/`@compute`), `var<workgroup>`, or any identifier starting with `celesta` (case-insensitive).

## Parameters and padding

- **Up to 16 parameters:** `'f32'` (`number`), `'vec2'` / `'vec3'` / `'vec4'` (number tuples), `'color'` (`'#RRGGBB'` / `'#RRGGBBAA'`, passed to WGSL as **straight** RGBA `vec4f`—call `premultiply()` before compositing). Wrap in `{ type, default }` for optional parameters.
- **`padding` (`0`–`512` px):** Expands the output quad around `celesta.content` when displacing pixels outward (override per call via `ripple(params, { padding: 16 })`). Paddings across an array accumulate.

## Sampling past layer bounds

When warping a full-frame layer inward (lens distortion, refraction), use `source_at_mirrored(pos)` instead of `source_at(pos)` so edge pixels reflect instead of bleeding transparent black.

## Ordering built-in filters in the shader array

Import built-in filter constructors from `@celesta.studio/shader` to interleave them with custom WGSL:

- Color: `brightness(v)`, `contrast(v)`, `saturation(v)`, `hue(deg)`, `grayscale(v?)`, `invert(v?)`, `tint({ color, amount? })`, `vignette(v | { amount, radius?, softness? })`
- Stylize & key: `pixelate(px | { size })`, `halftone(px | { size, angle? })`, `chromaticAberration(px | { offset, angle? })`, `wave({ amplitude, wavelength, phase?, angle? })`, `noise(v | { amount, seed?, monochrome? })`, `scanlines(v | { amount, spacing?, thickness?, offset? })`, `zoomBlur(v | { amount, centerX?, centerY? })`, `chromaKey(hex | { color, tolerance?, softness?, spill? })`

## Errors and platform notes

- WGSL syntax/type errors fail the frame with exact `line:column` diagnostics (`invalid custom shader <name>: …`).
- Custom WGSL runs on native GPU preview and export (`@celesta.studio/web` supports only the built-in filter helpers, not custom WGSL).
