# Oxlint: `no-new-array` as an error

## Specification

`unicorn/no-new-array` was a warning in `.oxlintrc.json` (see
`2026-12-14-oxlint.md`). Its eight findings are fixed without changing
behavior and the rule is now `"error"`.

## Implementation

- Seven findings were `new Array(n).fill(value)` with a primitive value. They
  are now `Array.from({ length: n }, () => value)`, which builds the same
  array, without holes.
- `examples/shorts-tips/plan.ts` had `new Array(lines.length)` without a
  `fill`. `Array.from({ length: lines.length })` holds `undefined` where the
  old array had holes, but the loop right after it assigns every index before
  anything reads the array.
- Every length is a non-negative integer. For a negative or fractional one,
  `new Array` throws and `Array.from` does not.

## Checks

- `pnpm run lint`: 0 errors, warnings from 20 to 12.
- `pnpm --dir packages/media-utils test`: 19 passed.
- `pnpm --dir packages/character test`: 123 passed.
- `pnpm run typecheck:examples`: passed. It covers `examples/delta` but not
  `examples/shorts-tips`, which has no `tsconfig.json`. A temporary one
  reported no errors in the two changed files there.
