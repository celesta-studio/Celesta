# @celesta.studio/media-utils

Media metadata helpers (preloadMedia, mediaDurationInFrames) and audio spectrum analysis (loadAudioSpectrum, useAudioSpectrum) for Celesta compositions.

It is part of [Celesta](https://github.com/celesta-studio/Celesta). A composition does not install it: Celesta supplies `react` and every `@celesta.studio/*` package to the entries it previews and exports.
Install it, with `@types/react`, for the types and tests of code kept
outside Celesta, such as a plugin's module, at the version of the Celesta
you build for, such as Celesta 0.12 (pre-releases are under the `next` tag):

```sh
npm install --save-dev @celesta.studio/media-utils@~0.12.0 @types/react
```

See [the user guide](https://celesta.natsuneko.cat/en/docs/).
