# sharevox

The `sharevox` plugin: SHAREVOX lip sync, timing, and narration, imported as `@celesta-plugin/sharevox`. It is
component-only (no process) and is made from the workspace package
[`@celesta.studio/sharevox`](../../packages/sharevox/), whose `src/index.ts` is the
plugin's module. `scripts/plugins/build.mts` bundles that module into one
ES module, `react` and `@celesta.studio/*` left as imports the runtime
serves, except `@celesta.studio/voicevox`, which the module bundles: it is the
`voicevox` plugin, not part of the runtime. `plugin-release.yml` publishes it
to registry.celesta.studio as the target `any`, at Celesta's version.

Unlike the `voicevox` plugin, it was never a bundled package, so there is no
`@celesta.studio/sharevox` import for compositions. See
[`docs/handoff/2026-12-05-sharevox.md`](../../docs/handoff/2026-12-05-sharevox.md).
