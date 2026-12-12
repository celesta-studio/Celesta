# Lip sync and mora timing from VOICEVOX

These helpers live in the `voicevox` plugin, `@celesta-plugin/voicevox`
(`celesta plugin add voicevox`; the old `@celesta.studio/voicevox` import
still works and warns). The shared WAV lip sync (`loadLipSync`,
`useLipSync`, `lipSyncFromKeyframes`) and the dialogue components
(`<Dialogue>`, `<CharacterView>`) stay in `@celesta.studio/character`; see
Automatic lip sync in the `celesta` skill's dialogue reference.

When the voice comes from VOICEVOX Engine, build the track from the
`audio_query` JSON instead (engines that take the same query but choose their
own phoneme lengths are not timed exactly; for AivisSpeech, see the
`celesta-aivis-speech` skill):
`lipSyncFromVoicevox(query)` reads every consonant and vowel length, so the
mouth stays in step with the voice. It is synchronous; save the query next to
the WAV and import it or read it in `prepare()`.

```sh
# Save the query, then synthesize the WAV from that same query.
curl -s -X POST -G "http://127.0.0.1:50021/audio_query" --data-urlencode "speaker=3" \
  --data-urlencode "text=こんにちは、ずんだもんなのだ。" -o voices/hello.json
curl -s -X POST "http://127.0.0.1:50021/synthesis?speaker=3" \
  -H "Content-Type: application/json" -d @voices/hello.json -o voices/hello.wav
```

```tsx
import { lipSyncFromVoicevox } from '@celesta-plugin/voicevox';
import helloQuery from './voices/hello.json';

const hello = lipSyncFromVoicevox(helloQuery);
// …
<Sequence from={30} durationInFrames={Math.ceil(hello.durationInSeconds * 30)}>
  <Dialogue character={view} audio="./voices/hello.wav" lipSync={hello}>
    こんにちは、ずんだもんなのだ。
  </Dialogue>
</Sequence>
```

- **Use the query that produced the WAV.** If you edit `speedScale`,
  `pauseLength`, `pauseLengthScale` or phoneme lengths before `/synthesis`,
  pass the edited query; those edits are reflected in the track.
- Time 0 is the start of the WAV, including `prePhonemeLength`, and
  `durationInSeconds` is the WAV length. Like VOICEVOX, each phoneme is
  rounded to 1/93.75 s; for an engine that does not use that grid, pass
  `{ frameRate: null }` (or its own rate).
- Vowels `a i u e o` (and devoiced `A I U E O`) map to their shapes; `N` (ん),
  `cl` (っ), pauses and silence are `closed`. A consonant shows its mora's
  vowel, except `m`/`b`/`p`, which close the lips.
- If you synthesize with `enable_interrogative_upspeak=false`, pass
  `lipSyncFromVoicevox(query, { interrogativeUpspeak: false })`.
- Choosing between the two: use `lipSyncFromVoicevox` whenever you have the
  query; use `loadLipSync` (see the `celesta` skill) for recorded or third-party
  voices where only the WAV and its transcript exist.
- For other engines that report phoneme timing, build the track yourself
  with `lipSyncFromKeyframes([{ seconds, mouth }, ...], durationInSeconds)`;
  each keyframe holds until the next, and the mouth is `closed` before the
  first and after `durationInSeconds`.

## Mora and phoneme timing

`timingFromVoicevox(query, options?)` returns the timing the VOICEVOX lip-sync
track is built from: seconds from the start of the WAV (`start` / `end`, not
frames) for every phoneme, mora, pause, and accent phrase. Use it to light
moras as they are spoken, time an effect to a mora, or change a face at a
pause, and build the mouth from the same timing so they agree:

```ts
import { lipSyncFromVoicevox, timingFromVoicevox } from '@celesta-plugin/voicevox';

const timing = timingFromVoicevox(query);
const line = {
  id: 'voice-1', audio: './voices/voice-1.wav', text: 'じゃあ、わたしたちの声は？',
  lipSync: lipSyncFromVoicevox(timing),
};

// Per frame, inside the line: seconds since the voice started.
const seconds = (frame - planned.from) / fps;
const current = timing.moras.find((m) => m.start <= seconds && seconds < m.end);
const secondClause = timing.pauses[0]?.start ?? Infinity; // face change point, see expression cues
```

- `timing.moras` lists every mora in order; `timing.accentPhrases[i].moras[j]`
  is `query.accent_phrases[i].moras[j]` (read `pitch` and other fields there).
- `timing.pauses[k]` is the k-th pause (`、`); a clause boundary is its `start`.
- `timing.speech` spans the voice without `prePhonemeLength` /
  `postPhonemeLength`; `timing.durationInSeconds` is the WAV length.
- A question's upspeak mora (0.15 s, `upspeak: true`, `text` the vowel's
  kana) comes last in its phrase; skip it with `!m.upspeak` for display.
- Moras or phonemes rounded to zero frames have `start === end` and are never
  current.
- Options (`frameRate`, `interrogativeUpspeak`) go to `timingFromVoicevox`;
  `lipSyncFromVoicevox(timing, options)` throws.

`examples/shorts-explainer/voice.ts` in the Celesta repository uses this for its lit mora panel and its
in-line face changes (expression cues, "Changing the face within a line" in the `celesta` skill's dialogue reference).
