# Shapes: `Segment` as a discriminated union (2026-12-13)

## Specification and implementation

`packages/shapes/src/path-geometry.ts` typed a segment as
`{ kind: 'line' | 'quad' | 'cubic'; points: Vec[] }`, so
`packages/shapes/src/path-morph.ts` cast a cubic's points with
`as unknown as Cubic` three times. This change touches types only; it does
not change behaviour.

- `Segment` is a union discriminated by `kind`, and `points` is a tuple of
  two, three or four points. `Segment` is internal; the package's public
  types do not change.
- `splitSegment` splits each kind with explicit de Casteljau steps instead of
  the length-agnostic loop. Each step is the same `a + (b - a) * t` in the
  same order, so it produces the same numbers. An overload returns the kind it
  was given, so a cubic splits into cubics.
- `MeasuredSegment` and `measureSegment` take the segment type as a
  parameter (default `Segment`), so `path-morph.ts` keeps the cubic type
  through measuring.
- `segmentPoint` takes any `{ points }`, as `segmentVelocity` evaluates its
  derivative hull through it.

## Checks

- `pnpm --dir packages/shapes run build` and `pnpm --dir packages/shapes test`
  (after `pnpm run build:runtime`): 69 tests pass.
- `pnpm run typecheck:examples` and `pnpm --dir templates typecheck` pass.
