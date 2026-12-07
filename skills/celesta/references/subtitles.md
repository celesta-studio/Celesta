# Subtitle files and timed captions (SRT / WebVTT)

`parseSubtitles`, `formatSubtitles`, and `<Subtitles>` come from `@celesta.studio/react`; `<CaptionTrack>` comes from `@celesta.studio/components`.

## Contents

- [Parse SRT or WebVTT files](#parse-srt-or-webvtt-files)
- [Render captions with CaptionTrack](#render-captions-with-captiontrack)
- [Word-by-word karaoke highlights and paging](#word-by-word-karaoke-highlights-and-paging)
- [Custom caption rendering with Subtitles](#custom-caption-rendering-with-subtitles)
- [Export SRT/WebVTT sidecars and multi-language tracks](#export-srtwebvtt-sidecars-and-multi-language-tracks)
- [Format cues to SRT/WebVTT strings](#format-cues-to-srtwebvtt-strings)

## Parse SRT or WebVTT files

`.srt` and `.vtt` imports bundle as raw text and hot-reload on save:

```tsx
import { parseSubtitles } from '@celesta.studio/react';
import rawSrt from './captions.srt';

const cues = parseSubtitles(rawSrt, { fps: 30 });
// SubtitleCue[]: [{ id?: '1', from: 15, durationInFrames: 75, text: '…' }, …]
```

- Auto-detects WebVTT (`WEBVTT` header) vs SRT, or pass `format: 'srt' | 'vtt'`.
- Rounds timestamps to nearest frame at `fps` (minimum 1 frame), strips HTML/ASS/WebVTT tags (`<i>`, `{\an8}`, `<c>`, `<rt>` ruby text), and decodes HTML entities. Malformed timing blocks throw with line numbers.

## Render captions with CaptionTrack

Draws timed cues on a styled band inside `safeArea` and automatically registers them with `<Subtitles>` for `--subtitles` export (pass `subtitles={false}` on secondary tracks to avoid duplicate export cues):

```tsx
import { CaptionTrack } from '@celesta.studio/components';

<CaptionTrack
  cues={cues}
  safeArea="vertical-social"
  position="bottom"               // 'top' | 'middle' | 'bottom'
  align="center"                  // 'left' | 'center' | 'right'
  maxLines={2}
  fontSize={48}
  minFontSize={32}                // shrinks via useFitText; overflow="error" fails if still too long
  emphasisStyles={{ key: { color: '#ffd166', fontWeight: 700 } }}
/>
```

- Cues show on `[from, from + durationInFrames)` relative to the enclosing `<Sequence>`. Overlapping cues throw unless `overlap="latest"`.
- Wraps with `lineBreak: 'phrase'` by default. Back-to-back cues cut cleanly without fading out/in between them; isolated cues fade over `0.1 s` (`enter` / `exit` accept `<Motion>` specs or `null`).
- Custom band: pass `render={({ text, content, cue, frame, durationInFrames, style, metrics, maxWidth, box }) => …}`.

## Word-by-word karaoke highlights and paging

Pass `highlight` and/or `paging` on `<CaptionTrack>` for short-form active-word captions:

```tsx
<CaptionTrack
  cues={[{
    from: 0, durationInFrames: 90, text: 'Every frame is a function',
    words: [
      { text: 'Every', from: 0 }, { text: 'frame', from: 12 },
      { text: 'is', from: 30 }, { text: 'a', from: 38 }, { text: 'function', from: 44 },
    ],
  }]}
  wordUnit="phrase"               // 'word' (spaces) | 'phrase' (BudouX Japanese phrases)
  highlight={{ color: '#111111', background: '#ffd166', scale: 1.1, upcomingColor: '#ffffff99' }}
  paging={{ maxWords: 4, sentences: true, pause: 15 }}
/>
```

- Without explicit `cue.words`, cue frames distribute across words/phrases proportionally by grapheme count.
- Highlight bands use native per-glyph metrics (`inspect.mjs` requires `--native`). Weight cannot change per active word (would reflow lines).

## Custom caption rendering with Subtitles

When rendering cues manually without `<CaptionTrack>`, declare `<Subtitles cues={cues} lang?="…" />` (renders no visuals) alongside your `<Sequence>` loop so `--subtitles` exports still include them.

## Export SRT/WebVTT sidecars and multi-language tracks

`--subtitles <path>` (repeatable; MCP: `subtitles`) writes every active `<Subtitles>` cue, `<Dialogue>` line (excluding `held`), and JSON `dialogue` item:

```sh
# Alongside video:
Celesta-export --json --react film.tsx film.mp4 --subtitles film.srt --subtitles film.vtt

# Multiple languages (requires <Subtitles lang="ja"> / <Subtitles lang="en"> and quoted {lang}):
Celesta-export --json --react film.tsx film.mp4 --subtitles 'film.{lang}.vtt'

# Subtitle-only fast extraction (evaluates scene without GPU rendering or encoding):
Celesta-export --json --react film.tsx --subtitles 'film.{lang}.srt'
```

- In `<Composition lang="ja-JP">`, set explicit `lang="en"` on non-Japanese `<Subtitles>` tracks—omitted `lang` inherits from `<Composition>`, causing `mixed_subtitle_languages` if exported without `{lang}`.

## Format cues to SRT/WebVTT strings

`formatSubtitles(cues, { fps, format: 'srt' | 'vtt' })` serializes `SubtitleCue[]` directly in JS (sorted by `from`, millisecond precision, WebVTT escaping applied).
