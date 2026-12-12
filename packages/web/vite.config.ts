import { defineConfig } from 'vite';
import { fileURLToPath } from 'node:url';

const packages = fileURLToPath(new URL('..', import.meta.url));
// The packages that are no longer under packages/: first-party plugins under
// plugins/ and those on their way out under externals/.
const moved: Record<string, string> = {
  score: '../plugins/score/js',
  code: '../plugins/code/js',
  components: '../plugins/components/js',
  'aivis-speech': '../externals/aivis-speech/js',
  coeiroink: '../externals/coeiroink/js',
  lottie: '../externals/lottie/js',
  sharevox: '../externals/sharevox/js',
  voicevox: '../externals/voicevox/js',
};

export default defineConfig({
  base: './',
  define: { 'process.env.NODE_ENV': JSON.stringify('production') },
  // Every Celesta package from source, so the worker and the packages share
  // one copy of the core runtime and its contexts.
  resolve: { alias: [
    { find: /^\.\/entry-dir$/, replacement: `${packages}/react/src/entry-dir.browser.ts` },
    { find: /^@celesta\.studio\/react$/, replacement: `${packages}/react/src/browser.ts` },
    { find: /^@celesta\.studio\/react\/internal$/, replacement: `${packages}/react/src/internal.ts` },
    { find: /^@celesta\.studio\/react\/internal\/animated-number$/, replacement: `${packages}/react/src/animated-number.ts` },
    { find: /^@celesta\.studio\/media-utils\/duck$/, replacement: `${packages}/media-utils/src/duck.ts` },
    ...Object.entries(moved).map(([name, folder]) => ({
      find: new RegExp(`^@celesta(?:\\.studio|-plugin)\\/${name}$`),
      replacement: `${packages}/${folder}/src/index.ts`,
    })),
    { find: /^@celesta\.studio\/([a-z-]+)$/, replacement: `${packages}/$1/src/index.ts` },
  ] },
  build: {
    lib: { entry: 'src/index.ts', formats: ['es'], fileName: 'index' },
    emptyOutDir: true,
    assetsInlineLimit: 0,
    target: 'es2022',
  },
});
