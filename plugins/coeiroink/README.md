# coeiroink

The `coeiroink` plugin: COEIROINK v2 timing, lip sync, and narration, imported as `@celesta-plugin/coeiroink`. It is
component-only (no process) and is made from the workspace package
[`@celesta.studio/coeiroink`](../../packages/coeiroink/), whose `src/index.ts` is the
plugin's module. `scripts/plugins/build.mts` bundles that module into one
ES module, `react` and `@celesta.studio/*` left as imports the runtime
serves. `plugin-release.yml` publishes it to registry.celesta.studio as the
target `any`, at Celesta's version.

COEIROINK v2 does not serve VOICEVOX's API, so this plugin does not build on
`voicevox`. Like `sharevox`, it was never a bundled package, so there is no
`@celesta.studio/coeiroink` import for compositions. See
[`docs/handoff/2026-12-05-coeiroink.md`](../../docs/handoff/2026-12-05-coeiroink.md).
