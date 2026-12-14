# @celesta-plugin/score

Sound effects, drums, and simple music for Celesta compositions, written as
data and synthesized deterministically. `defineScore()` records them against
a composition's frames, seconds, and beats; `score.prepare()` renders them in
the entry's `prepare()` to a WAV file; `<ScoreAudio>` plays it. The file is
the same, byte for byte, on every run and every system.

It is part of [Celesta](https://github.com/celesta-studio/Celesta). A composition does not install it: Celesta resolves `@celesta-plugin/score` to the plugin `score` once the project adds it (`celesta plugin add score`).
Install it, with `@types/react`, for the types and tests of code kept
outside Celesta, such as a plugin's module, at the version of the Celesta
you build for, such as Celesta 0.12 (pre-releases are under the `next` tag):

```sh
npm install --save-dev @celesta-plugin/score@~0.12.0 @types/react
```

See [the user guide](https://celesta.natsuneko.cat/en/docs/score/).
