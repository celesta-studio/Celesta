# Character dialogue, portraits, PSDs, blinking, and WAV lip sync

Core character and dialogue scene authoring with `@celesta.studio/character`. For speech-engine narration, phoneme/mora timing (`VOICEVOX`, `SHAREVOX`, `COEIROINK`, `AivisSpeech`), `importVoiceFolder`, and `matchVoiceLevels` / `duckingVolume`, see [speech-plugins.md](speech-plugins.md).

## Contents

- [Two-speaker setup: Character, CharacterView, and Dialogue](#two-speaker-setup-character-characterview-and-dialogue)
- [Voice-timed scripts: planDialogue and DialogueSeries](#voice-timed-scripts-plandialogue-and-dialogueseries)
- [Spoken text vs display text and WAV lip sync](#spoken-text-vs-display-text-and-wav-lip-sync)
- [Mid-line expression cues](#mid-line-expression-cues)
- [Custom subtitle bands (subtitle.render and holdSubtitle)](#custom-subtitle-bands-subtitlerender-and-holdsubtitle)
- [Subtitle pagination and emphasis](#subtitle-pagination-and-emphasis)
- [PSD portraits and PSDTool presets](#psd-portraits-and-psdtool-presets)
- [Automatic blinking](#automatic-blinking)
- [JSON project dialogue](#json-project-dialogue)
- [Troubleshooting](#troubleshooting)

## Two-speaker setup: Character, CharacterView, and Dialogue

Declare `<Character>` inside `<Assets>`, place portraits with `<CharacterView>`, and drive lines with `<Dialogue character={viewRef}>` (note: `character` on `<Dialogue>` takes the **view ref**, not the character ref):

```tsx
import * as React from 'react';
import { Assets, Composition, Rect, Sequence } from '@celesta.studio/react';
import { Character, CharacterView, Dialogue } from '@celesta.studio/character';
import type { AssetReference } from '@celesta.studio/react';
import type { CharacterViewReference } from '@celesta.studio/character';

const mira = React.createRef<AssetReference>();
const miraView = React.createRef<CharacterViewReference>();

export default function Root() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={180} lang="ja-JP">
      <Rect width={1920} height={1080} fill="#20243a" />
      <Assets>
        <Character ref={mira} name="mira" displayName="Mira"
          portrait={{
            defaultExpression: 'calm',
            expressions: { calm: './mira/calm.png', smile: './mira/smile.png' },
            lipSync: { a: './mira/a.png', i: './mira/i.png', u: './mira/u.png', e: './mira/e.png', o: './mira/o.png', closed: './mira/closed.png' },
          }}
          subtitle={{
            x: 960, y: 940, anchorX: 0.5, anchorY: 0.5, maxWidth: 1600,
            style: { fontSize: 52, align: 'center', lineBreak: 'phrase', fill: { type: 'solid', color: '#ffffff' } },
          }} />
      </Assets>
      <CharacterView ref={miraView} character={mira} x={1400} y={180} scale={0.5} />
      <Sequence durationInFrames={90}>
        <Dialogue character={miraView} expression="smile" audio="./voices/01.wav">
          Welcome back!
        </Dialogue>
      </Sequence>
    </Composition>
  );
}
```

- `<Dialogue>` children accept strings, numbers, and `<Span>` (unless `subtitlePages` or `emphasis` is set, which require a plain string).
- Every `<Dialogue audio>` belongs to duck group `"voice"` by default, so `<Audio src="./bgm.wav" duck={{ under: 'voice' }} />` dips automatically under speech.

## Voice-timed scripts: planDialogue and DialogueSeries

`planDialogue(lines, { fps, gap?, sceneLeadIn? })` probes every line's audio in `prepare()` and lays them out sequentially (`gap` default `0.25` s, `sceneLeadIn` default `0` s before each new `scene` after the first):

```tsx
let plan: DialoguePlan;
export async function prepare() {
  plan = await planDialogue([
    { id: 'l1', scene: 'intro', speaker: 'zunda', audio: './voices/01.wav', text: 'ずんだもんなのだ。' },
    { id: 'l2', scene: 'body',  speaker: 'metan', audio: './voices/02.wav', text: '解説を始めるわよ。', expression: 'smile', gap: 0.5 },
  ], { fps: 30, sceneLeadIn: 0.8 });
}

// Inside <Composition durationInFrames={plan.durationInFrames} chapters={plan.scenes}>:
<Sequence {...plan.scene('intro')}><IntroBg /></Sequence>
<Sequence {...plan.scene('body')}><BodyBg /></Sequence>
<DialogueSeries plan={plan} views={{ zunda: zundaView, metan: metanView }} holdSubtitle />
```

- Plan lookups: `plan.durationInFrames`, `plan.lines`, `plan.startOf(id)`, `plan.range(firstId, lastId?)`, `plan.scenes`, `plan.scene(id)`. Lines without `audio` require an explicit `durationInFrames`.
- `<DialogueSeries>` options: `views` (`{ [speaker]: viewRef }`), `holdThroughGap` (holds text + expression across post-line gap), `holdSubtitle` (calls `subtitle.render` with `held: true` across gaps within a scene), `dialogueProps={(planned) => …}`.

## Spoken text vs display text and WAV lip sync

- Set `spokenText` (hiragana/katakana or romaji) when pronunciation differs from display `text` (e.g. `text: 'HPが1です。'`, `spokenText: 'えいちぴーがいちです。'`) or when `text` contains `<Span>`. `spokenTextOf(line)` returns `spokenText ?? text`.
- **WAV lip sync (without engine query JSON):** Call `await loadDialogueLipSync(lines, { hopHz?, onWarning? })` in `prepare()` before `planDialogue()`, or `await loadLipSync({ src, text, hopHz? })` for a single uncompressed PCM/float WAV. Requires kana/romaji vowels (kanji alone cannot yield vowels and falls back to open/close amplitude).
- Manual/custom tracks: `lipSyncFromKeyframes([{ seconds, mouth }, …], durationInSeconds)`, `useLipSync(track)`, or static `mouth="a" | "i" | "u" | "e" | "o" | "closed"`.
- Image mouth overlays (`portrait.lipSync`) must have the exact same pixel dimensions as the base portrait image.

## Mid-line expression cues

Pass `{ at, expression }[]` (`at` in seconds from the line's start, ascending) to change faces mid-sentence without splitting the audio clip:

```ts
expression: [{ at: 0, expression: 'calm' }, { at: 1.25, expression: 'surprised' }]
```

Use `expressionAt(expression, seconds)` to query the active expression name from other components, and `timing.pauses[0].start` from [speech-plugins.md](speech-plugins.md) to align cues to clause pauses automatically.

## Custom subtitle bands (`subtitle.render` and `holdSubtitle`)

Provide `subtitle.render` on `<Character>` to draw custom backing bands and speaker nameplates around `(0, 0)` (positioned at `subtitle.x`, `subtitle.y`):

```tsx
const subtitle: CharacterSubtitle = {
  x: 960, y: 960, maxWidth: 1200,
  style: { fontSize: 44, align: 'center', lineBreak: 'phrase', fill: { type: 'solid', color: '#ffffff' } },
  render: ({ content, character, metrics, style, maxWidth, held }) => (
    <Group>
      <Rect anchorX={0.5} anchorY={0.5} width={Math.max(1100, metrics.width + 80)} height={metrics.height + 48}
        cornerRadius={24} fill="#0B0F0CC8" />
      <Text x={-510} y={-(metrics.height + 48) / 2} anchorY={0.5} fontSize={24} fontWeight={800} color="#7CC242">
        {character.displayName}
      </Text>
      {held ? null : <Text anchorX={0.5} anchorY={0.5} maxWidth={maxWidth} style={style}>{content}</Text>}
    </Group>
  ),
};
```

Note: Reading `metrics` triggers native text shaping (`inspect.mjs` needs `--native`).

## Subtitle pagination and emphasis

- **`subtitlePages` & `emphasis` on `DialogueLine` / `<Dialogue>`:** Split long lines across `[from, from + durationInFrames)` pages while keeping one continuous audio & lip-sync track; `emphasis` applies grapheme-cluster `[start, end)` styles defined inline or in `subtitle.emphasisStyles`.
- **Automatic pagination in `prepare()`:**

  ```tsx
  const paged = await paginateSubtitles(lines, {
    fps: 30, style: SUBTITLE.style, maxWidth: 1200, maxLines: 2,
    // Optional exact mora alignment with speechTiming + line.subtitleSegments:
    speechTiming: (line) => line.timing,
  });
  ```

## Speech cues for captions, camera, and effects

After `planDialogue()`, use `resolveSpeechCues(plan, [{ lineId, timing, pages, cues }], options)` for authored pages and independently named events. `timing` is engine-neutral `SpeechTiming`; for VOICEVOX, pass the line's `narration?.timing`.

```tsx
const at = { accentPhrase: 1, fallbackFraction: 0.5 };
const speech = resolveSpeechCues(plan, [{
  lineId: 'reply',
  timing: plan.line('reply').line.narration?.timing,
  pages: [{ text: 'Listen.', at: { frame: 0 } }, { text: 'There it is.', at }],
  cues: { reveal: at },
}], { subtitleLeadInFrames: 2, subtitleHoldInFrames: 3 });
// <CaptionTrack cues={speech.pages} />
const cameraFrame = speech.cue('reveal').frame;
```

Pages must reproduce the line text in order. Indices for `accentPhrase`, `mora` and `pause` start at zero; `edge` defaults to `'start'`. Omit `fallbackFraction` to reject a missing speech anchor. A manual frame is marked `manual`; exact speech timing is `aligned`; a fraction or estimated anchor is `approximate`. Lead and hold only affect the returned caption track, not audio or cue frames. Lead is capped at the line start and hold at the end of its gap. A page anchored at the voice's end must start before that end after lead is applied. Fractions and fallbacks use the measured audio length before rounding, or the explicit `durationInFrames` if supplied.

## PSD portraits and PSDTool presets

Inspect all layer paths in a `.psd` first:

```sh
node <skill>/scripts/inspect.mjs --psd-layers ./hana/hana.psd
```

```tsx
let smilePreset: string[] = [];
export async function prepare() {
  smilePreset = await loadPsdPreset({ src: './hana/hana.pfv', favorite: 'smile' });
}

<Character ref={hana} name="hana" portrait={{
  type: 'psd',
  src: './hana/hana.psd',
  layers: ['body', 'hair'],     // omit to inherit PSD's saved visibility; use `hide` to mask saved folders
  defaultExpression: 'calm',
  expressions: {
    calm: ['face/calm'],
    smile: smilePreset,
    angry: { layers: ['face/angry'], hide: ['face/brows'], lipSync: { a: 'face/angry/m/a', /* … */ closed: 'face/angry/m/c' } },
  },
  lipSync: { a: 'mouth/a', i: 'mouth/i', u: 'mouth/u', e: 'mouth/e', o: 'mouth/o', closed: 'mouth/closed' },
  blink: { open: 'eyes/open', closed: 'eyes/closed', half: 'eyes/half' },
}} />
```

- Layer paths use `/` and preserve PSDTool `*` / `!` prefixes verbatim. Scale full-body PSDs down on `<CharacterView scale={0.35}>`.

## Automatic blinking

Configure `blink` on `portrait` (PSD: `{ open, closed, half? }` layer paths; PNG: `{ closed: { [expr]: path }, half?, overlay? }`), with optional timing `{ interval?: 4, duration?: 0.1, seed?: string }`. Blinks are deterministic functions of composition frame + `seed` (`blinkPhase(frame, fps, opts)`). Pass `<CharacterView blink={false}>` or expression `blink: false` (e.g. `^^` happy eyes) to hold eyes open.

## JSON project dialogue

In `.celesta.json`, `characters` only support image asset IDs (no PSDs or automatic blinking), portraits draw **only while a `dialogue` item is active**, and `transform.position` places portrait/subtitle **centers**.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `<Dialogue> requires a declared character` | Pass the `<CharacterView>` ref (`miraView`), not the `<Character>` ref (`mira`). |
| PSD shows blank or mouth only | Tachie PSDs often save all folders hidden—pass explicit `layers` or `loadPsdPreset()`. |
| Overlapping PSD brows/eyes on expression change | Add the saved face folder to the expression's `hide` array, and list all open eye layers in `blink.open`. |
| Mouth never moves | Ensure WAV is uncompressed PCM/float, `spokenText` has kana/romaji vowels, `loadLipSync`/`loadDialogueLipSync` ran in `prepare()`, and PSD mouth paths match `--psd-layers`. |
