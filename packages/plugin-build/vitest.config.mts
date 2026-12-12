import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    // `pnpm test` type-checks the tests and the sources first (test/tsconfig.json).
    include: ['test/**/*.test.ts'],
    environment: 'node',
    // The build tests run tsc and esbuild.
    testTimeout: 60_000,
  },
});
