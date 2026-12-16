# Shared `offsetPaint` for `@celesta.studio/shapes`

## Specification

`@celesta.studio/shapes` kept its own copy of `offsetPaint`, the helper that
moves a gradient's points by an offset, beside the one in
`packages/react/src/components.ts`. The two differed only in that the shapes
copy took and returned `undefined` (no paint). Behaviour stays as it was.

## Implementation

- `packages/react/src/components.ts` exports `offsetPaint` unchanged, and
  `@celesta.studio/react/internal` re-exports it.
- `packages/shapes/src/index.ts` imports it as `offsetPaintOf` and keeps a
  one-line `offsetPaint` that returns `undefined` for no paint and otherwise
  calls it, so `<Ellipse>` and the closed shapes pass `undefined` through as
  before. The React side's handling is not changed.
- `@celesta.studio/shapes` declares `@celesta.studio/react` as a
  `workspace:^` peer, and both are released at Celesta's version, so a shapes
  release requires the React release that has the export.

## Checks

- `mise exec -- pnpm run lint`
- `pnpm --filter @celesta.studio/react --filter @celesta.studio/shapes run test`
  (typecheck and vitest)
- `pnpm run test:runtime` after `codegen --locked` and `build:runtime`
- `pnpm run typecheck:examples`
