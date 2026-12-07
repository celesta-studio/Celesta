# Seeded random, noise, and math helpers (`@celesta.studio/math`)

Pure, deterministic, React-free functions usable in components, `prepare()`, and module scope. Never use `Math.random()`; pass distinct number or string seeds per property (e.g. `` `star-${i}-x` ``).

## Contents

- [Seeded random](#seeded-random)
- [Value, Perlin, fractal, and looping noise](#value-perlin-fractal-and-looping-noise)
- [Interpolation, clamping, and waves](#interpolation-clamping-and-waves)
- [Angles, 2D vectors, and Bézier curves](#angles-2d-vectors-and-bézier-curves)
- [Hex color validation](#hex-color-validation)

## Seeded random

| Function | Returns |
| --- | --- |
| `random(seed)` | `[0, 1)` |
| `randomRange(seed, min, max)` | `[min, max)` |
| `randomInt(seed, min, max)` | Integer in `[min, max]` (inclusive) |
| `randomBool(seed, probability = 0.5)` | `boolean` |
| `randomSign(seed)` | `-1 \| 1` |
| `randomPick(seed, items)` | One element (throws if `items` is empty) |
| `shuffle(seed, items)` | Deterministically shuffled shallow copy |
| `randomGaussian(seed, mean = 0, stdDev = 1)` | Normal distribution sample |
| `randomInCircle(seed, radius = 1, center = { x: 0, y: 0 })` | Uniform `{ x, y }` inside disc |

## Value, Perlin, fractal, and looping noise

All return smooth values in `[-1, 1]`:

- **1D value noise:** `noise(seed, t)` (pass `frame / 20` for smooth drift).
- **2D / 3D Perlin gradient noise:** `noise2D(seed, x, y)`, `noise3D(seed, x, y, z)` (scale spatial coords down, e.g. `x / 200`).
- **Fractal Brownian motion:** `fbm(seed, t, opts?)`, `fbm2D(seed, x, y, opts?)`, `fbm3D(seed, x, y, z, opts?)` (`opts`: `{ octaves?: 4, lacunarity?: 2, gain?: 0.5 }`).
- **Periodic looping noise:** `loopNoise(seed, t, period)` and `loopFbm(seed, t, period, opts?)` repeat seamlessly every `period` (in the same units as `t`, e.g. `loopNoise('sway', frame / 20, LOOP / 20)`).

## Interpolation, clamping, and waves

- **Numbers:** `clamp(v, min, max)`, `clamp01(v)`, `lerp(a, b, t)`, `inverseLerp(a, b, v)`, `remap(v, inMin, inMax, outMin, outMax)`, `remapClamped(…)`, `step(edge, x)`, `smoothstep(e0, e1, x)`, `smootherstep(e0, e1, x)`, `fract(x)`, `mod(v, n)` (always non-negative for `n > 0`), `wrap(v, min, max)`, `pingPong(v, length)`, `snap(v, step)`, `roundTo(v, decimals)`, `approxEqual(a, b, eps = 1e-6)`.
- **Waves** (period `1`, range `[-1, 1]`): `sineWave(t)`, `triangleWave(t)`, `squareWave(t)`, `sawtoothWave(t)`.

## Angles, 2D vectors, and Bézier curves

- **Angles** (radians; convert layer `rotation` degrees with `degToRad` / `radToDeg`): `TAU` (`2 * Math.PI`), `normalizeAngle(a)` (`[-π, π)`), `angleDifference(from, to)`, `lerpAngle(a, b, t)` (shortest arc).
- **Points (`Vec2 = { x, y }`):** `distance(a, b)`, `angleBetween(from, to)`, `lerpPoint(a, b, t)`, `midpoint(a, b)`, `rotatePoint(p, angleRad, origin?)`, `polarToCartesian(angleRad, radius, center?)`, `cartesianToPolar(p, center?)`, `quadraticBezierPoint(p0, p1, p2, t)`, `cubicBezierPoint(p0, p1, p2, p3, t)`.

## Hex color validation

- `isHexColor(value)`: `true` iff `value` is `#RRGGBB` or `#RRGGBBAA`.
- `parseHexColor(color)`: returns `[r, g, b, a]` (`0`–`255`) or `undefined`.
