import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    // Tests are TypeScript; `pnpm test` type-checks them first (test/tsconfig.json).
    include: ['test/**/*.test.ts'],
    environment: 'node',
    server: {
      deps: {
        // dist/ is CommonJS; let Node load it so index.js and the modules the
        // tests import directly share one instance.
        external: [/\/dist\//],
      },
    },
  },
});
