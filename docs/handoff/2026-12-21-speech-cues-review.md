# Speech cue review fixes

- Resolve fraction and fallback anchors from the audio duration measured by `planDialogue()`, rounding only when converting the anchor to a frame. Do not use the phoneme total: it can differ from the WAV, for example with VOICEVOX `frameRate: null`. For explicit `durationInFrames`, use that frame count without probing.
- Allow an anchor at the rounded voice boundary when subtitle lead moves the page into the voice. Named cues keep their original frame; subtitle hold does not expand the range of allowed starts.
- Both regressions reproduce against the original implementation in `test/speech-cues.test.mts`. Run `pnpm --dir packages/character test` and `pnpm run lint` to check the fixes.
