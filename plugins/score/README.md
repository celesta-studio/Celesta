# score

The `score` plugin: sound effects, drums, and simple music written as data
and synthesized deterministically, imported as `@celesta-plugin/score`. It is
component-only (no process) and is made from the workspace package
[`@celesta-plugin/score`](./js/), whose `src/index.ts` is the
plugin's module. `scripts/plugins/build.mts` bundles that module into one
ES module, `react` and `@celesta.studio/*` left as imports the runtime
serves, and `plugin-release.yml` publishes it to registry.celesta.studio as
the target `any`, at Celesta's version.

Unlike `code`, `lottie`, `voicevox`, and `aivis-speech`, it was never a
bundled `@celesta.studio/*` package, so there is no old import to keep. See
[`docs/handoff/2026-11-22-score-synth.md`](../../docs/handoff/2026-11-22-score-synth.md).

The package is also published to npm with each release, for the types and
tests of code kept outside Celesta; [`js/README.md`](./js/README.md) is its
npm page.

## The synthesizer

`defineScore()` records sound effects, drums, and notes against a
composition's frames, seconds, and beats; `score.prepare()` renders them in
the entry's `prepare()` to a 48 kHz, 16-bit stereo WAV named by its
content's hash; `<ScoreAudio>` plays it through `<Audio>`.

The synthesizer (`js/src/dmath.ts`, `js/src/dsp.ts`, `js/src/voices.ts`,
`js/src/render.ts`) uses only arithmetic IEEE 754 rounds exactly, never
`Math.sin`, `Math.exp`, `Math.pow`, or `**`, so the bytes are the same on
every engine and system. `js/test/score.test.ts` pins them by SHA-256: a
change to any voice, the mixer, or the file must bump `SYNTH_VERSION` in
`js/src/score.ts`, which renames every cached file.
