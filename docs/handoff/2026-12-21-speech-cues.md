# Speech cues for dialogue, captions, and effects

The bug-etymology and ping explainers independently converted speech timing
into subtitle pages and reused subtitle starts for visual and audio effects.
Effects should instead use the recording's clock, without caption lead or hold.

- `packages/character`: `resolveSpeechCues()` takes a `DialoguePlan` and authored
  line specs. A speech timestamp is rounded to the composition frame grid, then
  placed at the line's start. Result windows can go to `CaptionTrack`; named
  cues use the same line clock without caption lead/hold. Fractions use only
  the voice, missing anchors require explicit fallback, and the final caption
  may extend only into its own line's gap. Existing `DialogueSeries` and
  `paginateSubtitles()` behavior is unchanged.
- `externals/voicevox`: synthesized lines expose `narration.timing`. Cache hits
  rebuild timing from the saved query, resolved upspeak flag and caller's
  engine frame rate; the default lip sync uses that same timing. The cache
  format and host are unchanged. SHAREVOX and other engines are unchanged.
- `examples/zunda`: prefer prepared timing for the mora display, with a
  fallback for the published plugin version the example still locks.

Checks: package tests for character and VOICEVOX, the SHAREVOX consumer suite,
lint, and the zunda example type check.
