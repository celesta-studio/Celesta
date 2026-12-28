# Oxlint: `no-useless-spread` and `require-to-throw-message` as errors

## Specification

`unicorn/no-useless-spread` and `vitest/require-to-throw-message` were
warnings in `.oxlintrc.json` (see `2026-12-14-oxlint.md`). Their findings are
fixed without changing behavior and both rules are now `"error"`.

## Implementation

- `vitest/require-to-throw-message` had no findings left, so only its
  severity changes.
- `unicorn/no-useless-spread` had four:
  - `examples/plugins/beep-voice/js/index.ts`: `new Set('…')` takes the
    string itself. A string iterates by code point either way, so the sets
    hold the same characters.
  - `packages/web/test/blend-modes.test.mts`: `Array.from(source.slice(…))`
    replaces the spread. The rule calls the spread redundant because `slice`
    returns a new array, but here it turns a `Uint8ClampedArray` into a plain
    array, which `assert.deepEqual` needs to compare it with an array
    literal. Do not drop the conversion.

## Checks

- `pnpm run lint`: 0 errors, warnings from 20 to 16.
- `pnpm --dir packages/web test`: 158 passed.
- `pnpm --dir packages/cli exec vitest run test/plugins.test.mts`, which runs
  beep-voice: 16 passed.
