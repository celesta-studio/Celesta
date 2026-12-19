# Oxlint: `eslint/no-unused-vars` as an error

## Specification

`eslint/no-unused-vars` was a warning in `.oxlintrc.json` (24 findings when
Oxlint came in, see `2026-12-14-oxlint.md`). The findings are fixed without
changing behavior and the rule is now `"error"`.

## Implementation

- Rule options: `ignoreRestSiblings: true`, `argsIgnorePattern: "^_"` and
  `varsIgnorePattern: "^_"`.
  - `ignoreRestSiblings` covers keys taken out of an object so that the rest
    leaves them out (`const { colorRuns, fill, ...layoutStyle } = style` in
    `packages/react/src/text-measure.ts` and `packages/text/src/text-motion.ts`).
    These names say what is left out; renaming them to `_colorRuns: _` would
    only add noise.
  - `argsIgnorePattern: "^_"` covers a component that takes props it does not
    read (`Footer(_: FooterProps)`, the v0.8.0 delta demos).
  - Giving options replaces Oxlint's defaults, so `varsIgnorePattern: "^_"`
    keeps `for (const _ of text)` in `plugins/code/js/src/index.ts` allowed.
- Removed: unused imports (`Insets`, `SECONDS_TIMESCALE`, `S`, `DAYS`, `FPS`,
  `H`), an unused `fontRuns` local in `packages/web/src/scene-canvas.ts` (its
  right-hand side had no side effect), an unused `useP()` result in the
  v0.11.0 `PaletteDemo` card (a plain context read), and a destructured `id`
  in a test callback (now an elision).
- No `oxlint-disable` comment was needed.

## Checks

- `pnpm run lint`: 0 errors, warnings from 48 to 24.
