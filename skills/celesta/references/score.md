# Procedural sound effects and music as data (`@celesta-plugin/score`)

Synthesizes deterministic UI ticks, pops, whooshes, drums, and melodic beds directly from composition data into a 48 kHz 16-bit stereo WAV during `prepare()`. Declare in a project with `celesta plugin add score` (never `npm install` it). Use `<Audio src>` for recorded speech, Foley, and full music tracks.

## Contents

- [Author and play a score](#author-and-play-a-score)
- [Timing units and builder methods](#timing-units-and-builder-methods)
- [Patches, drums, and effect names](#patches-drums-and-effect-names)
- [Determinism, caching, and validation](#determinism-caching-and-validation)

## Author and play a score

Derive event times directly from your visual timing constants (`SCENES`, `typewriterFrames()`, `useBeat` grids) so picture and sound never drift apart:

```tsx
import { Composition, Scenes, defineScenes } from '@celesta.studio/react';
import { typewriterFrames } from '@celesta.studio/text';
import { ScoreAudio, defineScore } from '@celesta-plugin/score';

const SCENES = defineScenes([/* … */]);
const GRID = { bpm: 120 };
const TYPING = { from: 12, framesPerChar: 2 };

export const score = defineScore({ fps: 30, durationInFrames: SCENES.durationInFrames }, (s) => {
  s.tempo(GRID);
  s.master({ gain: 0.8, fadeOut: 1.2 });
  s.ticks(typewriterFrames('pnpm run build', TYPING), { vel: 0.55, vary: 0.6 });
  for (const sc of SCENES.scenes.slice(1)) s.fx('whoosh', { frame: sc.from, reverse: true });
  s.program('lead', 'marimba', { bright: 0.7 });
  s.pattern('lead', 'x.x.x.xX', { beat: 8, repeat: 4, pitch: ['D5', 'F5', 'A5', 'C6'] });
  s.drums({ kick: 'x...x...', hat: '.x.x.x.X' }, { beat: 8, repeat: 4 });
});

export async function prepare() {
  await score.prepare(); // writes .celesta/score/<sha256>.wav
}

export default function Film() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={SCENES.durationInFrames}>
      <Scenes scenes={SCENES} />
      <ScoreAudio score={score} /> {/* place at root level so frame 0 aligns */}
    </Composition>
  );
}
```

## Timing units and builder methods

- **Start time** (pass exactly one): plain number or `{ frame }` (composition frames, fractional allowed), `{ t }` (seconds), or `{ beat }` (beats from `s.tempo({ bpm, beatsPerBar?, offset? })`; `s.beatFrame(n)` converts beats to frames).
- **Duration** (at most one): `frames`, `dur` (seconds), or `beats`.

| Method | Description |
| --- | --- |
| `s.master({ gain?, fadeIn?, fadeOut?, reverb? })` | Master output (`gain` default `0.8`, fades in seconds). |
| `s.program(track, patch, { gain?, pan?, reverb?, bright? })` | Assigns a patch before scheduling notes on `track`. |
| `s.note(track, pitch, opts)` / `s.chord(track, pitches, opts)` | `pitch`: `'C4'`, `'F#3'`, `'Bb2'`, or MIDI number (`parsePitch('C4') === 60`). |
| `s.run(track, pitches, { …time, step, cresc?, vel? })` | Arpeggio/scale run (`step` matches start unit). |
| `s.pattern(track, 'x.X.o.xx', { …time, step?, repeat?, pitch, beats?, vel? })` | Step sequencer (`x` normal, `X` accent, `o` ghost, `.`/`-` rest; `step` in beats, default `0.5`). |
| `s.drums({ kick: 'x...', hat: '.x' }, { …time, step?, repeat?, vel? })` | Multi-lane drum pattern. |
| `s.drum(name, timeOrOpts)` | Single drum hit (`vel`, `pitch` semitones, `pan` `-1`..`1`, `gain`, `reverb`). |
| `s.fx(name, timeOrOpts)` | Sound effect (`dur` supported on `sparkle`, `whoosh`, `revswell`, `roll`; `reverse: true` on `whoosh` and `revswell` **ends** on the target cue time). |
| `s.ticks(times, { sound?, vary?, vel?, pitch?, pan?, gain?, reverb? })` | Fires an effect at each timestamp with seeded pitch variation `vary`. |

## Patches, drums, and effect names

Exported as `PATCH_NAMES`, `DRUM_NAMES`, and `EFFECT_NAMES`:

- **Patches:** `marimba`, `vibes`, `glock`, `ep`, `keys`, `pluck`, `bass`, `pad`
- **Drums:** `kick`, `snare`, `clap`, `sidestick`, `hat`, `openhat`, `shaker`, `tamb`, `woodblock`, `cowbell`, `tom`, `crash`, `ride`
- **Effects:** `tick`, `click`, `doubleclick`, `pop`, `ding`, `chime`, `sparkle`, `whoosh`, `revswell`, `roll`, `boing`, `thud`

## Determinism, caching, and validation

- Output WAV bytes are bit-identical across OSes (`defineScore(…, { seed?, strict? })`). Cached in `.celesta/score/` (keep `.celesta/` gitignored).
- Events starting at or past `durationInFrames` emit `score.warnings` and are dropped (or throw when `strict: true`). Inspect resolved timings via `score.events`. Not supported in `@celesta.studio/web` (requires Node filesystem in `prepare()`).
