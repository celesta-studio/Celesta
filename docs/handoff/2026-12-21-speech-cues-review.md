# Speech cue review fixes

- Resolve fraction and fallback anchors from `SpeechTiming.durationInSeconds` when supplied, rounding only when converting the anchor to a frame. Without timing, use the planned voice frames.
- Allow an anchor at the rounded voice boundary when subtitle lead moves the page into the voice. Named cues keep their original frame; subtitle hold does not expand the range of allowed starts.
- Both regressions reproduce against the original implementation in `test/speech-cues.test.mts`. Run `pnpm --dir packages/character test` and `pnpm run lint` to check the fixes.
