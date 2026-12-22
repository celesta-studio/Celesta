# Typography, fonts, CJK line breaking, measuring, and fitting

`<Text>`, `<Span>`, `TextStyle`, `useTextMetrics`, `measureText`, and `textCaret` come from `@celesta.studio/react`; `TextReveal`, `useTypewriter`, `typewriterFrames`, `useCountUp`, `TextBox`, `fitText`, `useFitText`, `useTextMeasurer`, `phrases`, `phraseBoundaries`, emphasis helpers, and timed-range helpers come from `@celesta.studio/text`. (For `<Theme>` and `definePalettes`, see [react-core.md](react-core.md); for `<TitleCard>`, `<LowerThird>`, and `<TypewriterText>`, see [components.md](components.md).)

## Contents

- [Text layer, anchoring, and shorthands](#text-layer-anchoring-and-shorthands)
- [TextStyle and OpenType features](#textstyle-and-opentype-features)
- [Rich text with Span and emphasis ranges](#rich-text-with-span-and-emphasis-ranges)
- [Line breaking and Japanese phrases (BudouX)](#line-breaking-and-japanese-phrases-budoux)
- [Fonts, font stacks (和欧混植), lang, and emoji](#fonts-font-stacks-和欧混植-lang-and-emoji)
- [Text motion (TextReveal, useTypewriter, useCountUp)](#text-motion-textreveal-usetypewriter-usecountup)
- [Measuring text (useTextMetrics, measureText, useTextMeasurer)](#measuring-text-usetextmetrics-measuretext-usetextmeasurer)
- [Fitting text into a box (TextBox, useFitText, fitText)](#fitting-text-into-a-box-textbox-usefittext-fittext)
- [Timed ranges](#timed-ranges)

## Text layer, anchoring, and shorthands

```tsx
<Text x={960} y={540} anchorX={0.5} anchorY={0.5} maxWidth={1400}
  fontFamily={['Inter', 'Noto Sans JP']} fontSize={64} fontWeight={700} color="#F4F1EA"
  style={{ align: 'center', lineBreak: 'phrase' }}>
  Celesta <Span color="#FF4D1F">Typography</Span>
</Text>
```

- **Children:** Strings, numbers, `<Span>`, and arrays/fragments of those (`null`/`undefined`/booleans render nothing; `\n` forces a line break). Other JSX elements inside `<Text>` throw.
- **Shorthand props:** `fontFamily`, `fontSize`, `fontWeight`, and `color` (hex or `<Theme>` name) populate `style`; explicit fields inside `style` take precedence.
- **Vertical anchoring rules:**
  - **Single-line text:** `anchorY` pivots on tight visible glyph bounds (`anchorY={0.5}` visually centers glyphs); horizontal advance retains leading/trailing spaces.
  - **Multiline text** (`\n` or wrapped via `maxWidth`): `anchorY` pivots on full line boxes (`anchorY={0}` puts the first line box top at `y`, matching `useTextMetrics`).
  - **`anchorY="baseline"`**: Places the first line's typographic baseline at `y` (use `y={padding + metrics.ascent}` when aligning measured text with custom boxes).

## TextStyle and OpenType features

```ts
type TextStyle = {
  fontFamily?: string | readonly string[];          // family, <Theme> font key, or font stack
  fontSize?: number;                                // px (> 0)
  fontWeight?: number;                              // 100..900 (variable wght faces draw it clamped to the axis; static faces match nearest weight; never faux-bolds)
  fill?: Paint;                                     // { type: 'solid', color } or linear/radial gradient Paint
  stroke?: Stroke | readonly Stroke[];              // { paint: Paint, width: number } (list draws multi-outlines)
  align?: 'left' | 'center' | 'right';
  lineHeight?: number;                              // px (> 0); note: TextBox uses a unitless multiplier instead
  letterSpacing?: number | { em: number };          // px, or relative { em: -0.02 } that scales with TextBox
  fontFeatures?: Record<string, boolean | number>;  // 4-char OpenType tags, e.g. { liga: false, calt: false, tnum: true }
  lineBreak?: 'normal' | 'phrase';
  lang?: string;                                    // e.g. 'ja-JP', 'zh-Hans', 'zh-Hant', 'ko-KR'
  fontFallback?: 'system' | 'loaded';
  visibleCharacters?: number;                       // code-point prefix drawn while keeping full-string layout
};
```

- **Multi-outlines:** Pass an array to `stroke` (e.g. `[{ paint: outer, width: 14 }, { paint: inner, width: 7 }]`); widths measure outward from the glyph outline regardless of array order.
- **OpenType `fontFeatures`:** 4-ASCII-character tags (`liga`, `calt`, `tnum`, `zero`, `ss01`–`ss20`, etc.) with `boolean` or alternate index `number`. Malformed tags throw.

## Rich text with Span and emphasis ranges

- **`<Span fontFamily? fontWeight? color? style?>`**: Styles inline runs within a single shaped paragraph (preserving baseline, wrapping, and kerning across color changes). `fill` must be solid (no gradients); cannot mix `<Span color>` with raw `style.colorRuns`. Always set `lang` on CJK compositions using weight/family spans so adjacent runs share consistent CJK fallback fonts.
- **Data-driven emphasis (`@celesta.studio/text`):** Marks grapheme-cluster `[start, end)` ranges (`graphemes(text)` counts emoji ZWJ sequences and combining marks as single clusters):

  ```tsx
  import { emphasisContent, graphemes, resolveEmphasis, sliceEmphasis } from '@celesta.studio/text';

  <Text style={style}>
    {emphasisContent('HPが1です。', [{ start: 3, end: 4, style: 'danger' }], {
      styles: { danger: { color: '#ff6060', fontWeight: 700 } },
      theme: useTheme(),
    })}
  </Text>
  ```

## Line breaking and Japanese phrases (BudouX)

- `lineBreak: 'normal'` wraps at UAX #14 opportunities (spaces in Latin, most character boundaries with kinsoku rules in CJK).
- **`lineBreak: 'phrase'`** uses BudouX Japanese segmentation so phrases (文節) like `フレーム` or trailing `の。` stay intact across lines. Always enable `lineBreak: 'phrase'` on wrapped Japanese titles, captions, and character subtitles.
- `phrases(text)` and `phraseBoundaries(text)` (`@celesta.studio/text`) expose the same BudouX splits directly in JS.

## Fonts, font stacks (和欧混植), lang, and emoji

- **Font stacks:** Pass `fontFamily: ['Inter', 'Noto Sans JP']` so Latin glyphs shape with `Inter` and Japanese glyphs shape with `Noto Sans JP` while keeping uniform line spacing from the primary (first available) font. CSS generic families (`sans-serif`, `serif`, `monospace`, `cursive`, `fantasy`, any case) work alone, in stacks, and in `<Span>`: export draws each with an installed font (Helvetica/Arial/DejaVu Sans for `sans-serif`, and so on) and warns only when none is installed; `system-ui` is a family name. They still differ between computers, so load real font files with `<Font>` for final output ([media.md](media.md)).
- **`fontFallback="loaded"`:** By default, `<Font>` declarations are **not** automatic fallback candidates unless named in `fontFamily`. Set `fontFallback="loaded"` on `<Composition>` (or pass in `TextStyle`) so loaded `<Font>` faces are searched before OS fonts.
- **Weights:** Weights match within the family first. In the desktop app and exporter, a matched variable face draws the requested `fontWeight`, clamped to its `wght` axis range (other variable axes and `font-variation-settings` are not supported by the native renderer). Static fonts use the nearest face as CSS font matching does: a family loaded only in Bold draws `fontWeight` 400 in Bold. `<Span fontWeight>` follows the same matching. Bold is never synthesized.
- **`lang`:** Set `<Composition lang="ja-JP">` (or `zh-Hans`, `zh-Hant`, `ko-KR`) on any CJK video so Han characters choose the right regional glyphs when falling back. In `prepare()`, pass `lang` explicitly to `measureText()` / `fitText()`.
- **Emoji:** Color emoji sequences (`🎉`, `❤️`, ZWJ sequences, flags) automatically render with installed/loaded color emoji fonts (`U+FE0E` forces text presentation).

## Text motion (`TextReveal`, `useTypewriter`, `useCountUp`)

- **`<TextReveal unit? maxWidth? lineHeight? align? stagger? durationInFrames? easing? direction?>`**: Masked slide-up reveal per `'line'` (default), `'word'`, `'phrase'` (BudouX), or `'grapheme'` (lower `stagger` to `1`–`2` for `'grapheme'`). With `maxWidth` or sub-line `unit`, requires native shaping (`--native` in `inspect.mjs`).
- **`useTypewriter(text, { from?, framesPerChar?, pauses?, blinkFrames? })`**: Returns `{ text, length, done, caretVisible, frames }`. Pass `length` to `style.visibleCharacters` (or `<Code visibleCharacters>`) so layout never shifts mid-type. `typewriterFrames(text, opts)` computes per-character start frames outside hooks (e.g., to trigger `<ScoreAudio>` ticks).
- **`useCountUp(to, { from?, delay?, durationInFrames?, easing?, decimals? })`**: Returns the rounded number per frame (for formatted display cards, see `<Counter>` / `<StatCard>` in [components.md](components.md)).

## Measuring text (`useTextMetrics`, `measureText`, `useTextMeasurer`)

- **`useTextMetrics(text, style?, { maxWidth?, fonts?, theme? }?)`** (during render): Returns `{ width, height, ascent, descent, lineHeight, capHeight, xHeight, lines, glyphs: [{ text, x, width, line, inkAscent, inkDescent }] }`.
- **`useTextMeasurer()`** (during render): Returns `(content, style, maxWidth?) => TextMetrics` when measuring dynamic lists of candidates inside `useMemo`.
- **`await measureText(text, style, { maxWidth?, fonts?, theme? })`** (inside `prepare()`): Async equivalent; pass `<Font>` paths/URLs in `fonts` and theme maps in `theme`.
- **`textCaret(metrics, codePointOffset)`**: Returns `{ x, y, line }` for placing custom carets without monospace width assumptions.

## Fitting text into a box (`TextBox`, `useFitText`, `fitText`)

Selects the largest font size in `[minFontSize, maxFontSize]` (step `step`, default `1`) fitting `width × height` and `maxLines`:

```tsx
<TextBox x={448} y={880} width={1024} height={136}
  minFontSize={28} maxFontSize={64} maxLines={2} lineHeight={1.3}
  verticalAlign="middle" overflow="error"
  style={{ fontFamily: 'Noto Sans JP', align: 'center', lineBreak: 'phrase', fill: { type: 'solid', color: '#ffffff' } }}>
  {headline}
</TextBox>
```

- Note that `TextBox`'s `lineHeight` is a **unitless multiplier** (e.g. `1.3`), unlike `TextStyle.lineHeight` (px). `overflow`: `'clip'` (default), `'visible'`, or `'error'` (fails export instead of clipping).
- `useFitText(text, options)` (render) and `await fitText(text, options)` (`prepare()`) return `{ fontSize, style, metrics, fits }` for custom rendering.

## Timed ranges

`resolveTimedRanges(items, { end?, overlap?: 'latest', ordered?, what? })` validates half-open `[from, from + durationInFrames)` cues (filling omitted `durationInFrames` up to the next item's `from` or `end`), and `timedRangeAt(ranges, frame)` looks up the active item on `frame`.
