---
name: celesta-code
description: Draw syntax-highlighted source code in a Celesta video, such as code walkthroughs, typing animations, highlighted lines and carets. Use when a project imports `@celesta-plugin/code` (Code, codeThemes, useCodePoint, highlightCode, tokenizeCode) or shows code on screen.
---

# Syntax-highlighted code for Celesta (`@celesta-plugin/code`)

`@celesta-plugin/code` draws syntax-highlighted source code with Celesta's `Text`
and `Rect` layers: code walkthroughs, typing animations, highlighted lines,
and carets. It is a first-party plugin from Celesta's registry, not part of
`@celesta.studio/react`: **never `npm install` it**. Celesta includes a
copy, so a composition imports it without adding anything. Add it with
`celesta plugin add code` (`code@<Celesta version>` on a pre-release) only
when the user wants a pinned version: a declared plugin is used instead of
the included copy, and must be downloaded. The old `@celesta.studio/code`
import still works and warns with the new import.

```tsx
import { Code, codeThemes, useCodePoint, codeCharacterCount, tokenizeCode, highlightCode, codeLines } from '@celesta-plugin/code';
```

## Contents

- [Code](#code)
- [Typing animation](#typing-animation)
- [Themes](#themes)
- [Carets and annotations](#carets-and-annotations)
- [Draw it yourself](references/draw-it-yourself.md)
- [Limits](#limits)

## Code

```tsx
import { Assets, Composition, Font, Rect } from '@celesta.studio/react';
import { Code, codeThemes } from '@celesta-plugin/code';

const source = `const message: string = 'Hello, Celesta.';\nconsole.log(message);\n`;
const style = { fontFamily: 'JetBrains Mono', fontSize: 32, lineHeight: 48 };

export default function Root() {
  return <Composition width={1920} height={1080} fps={30} durationInFrames={150}>
    <Assets><Font src="./fonts/JetBrainsMono-Regular.ttf" /></Assets>
    <Rect width={1920} height={1080} fill="#18181b" />
    <Code x={160} y={200} language="ts" style={style} theme={codeThemes.dark}
      highlightLines={[2]} highlightWidth={1600}>
      {source}
    </Code>
  </Composition>;
}
```

| Prop | Notes |
| --- | --- |
| `children` | The source string, including indentation and trailing newlines. |
| `language` | `'tsx'`, `'ts'`, `'json'`, `'bash'`, or `'text'` (default, no highlighting). |
| `style` | A `TextStyle`. Defaults: `JetBrains Mono`, 24 px, `lineHeight` 1.5 × `fontSize` (px). In a font with coding ligatures, `fontFeatures: { liga: false, calt: false }` shows `===` and `->` as written (see OpenType features in the `celesta` skill's text reference). `align` must be `'left'` (or omitted); text never wraps. The theme supplies each run's fill color. |
| `theme` | `codeThemes.dark` (default), `codeThemes.light`, or your own (see [Themes](#themes)). |
| `visibleCharacters` | How much of the source to show, in Unicode code points of the **original** source (a tab costs 1, LF 1, CRLF 2). Fractions round down; negative shows nothing; default `Infinity`. |
| `highlightLines` | One-based line numbers to band. A band covers the whole line box and the full source width, even while only part of it is typed. |
| `highlightWidth` | Band width in px, e.g. to reach a surrounding panel's edge. Finite and ≥ 0. |
| `tabSize` | Tab stop width in code points. Default `2`. |
| common props | `x`/`y`, `scale`/`scaleX`/`scaleY`, `rotation`, `anchorX`/`anchorY`, `opacity`, `blendMode`, `blur`, `shadow`, `glow`. |

Use a monospaced font, load it with `<Font>` (or rely on it being
installed on every machine that renders), and draw any panel background
yourself with a `Rect` behind `Code`; themes do not draw one.

For Japanese comments and strings, which monospaced Latin fonts lack, give
a font stack (see Font stacks in the `celesta` skill's text reference) with the monospaced font first:
`style={{ fontFamily: ['JetBrains Mono', 'Noto Sans JP'] }}`, with both
loaded by `<Font>` and `lang="ja-JP"` on the composition. Without one, the
Japanese is drawn with a system font even when Noto Sans JP is loaded,
unless the composition (or an enclosing `<Group>`/`<Sequence>`) sets
`fontFallback="loaded"`, which tries loaded fonts first; see
Fonts, fallback, and emoji in the `celesta` skill's text reference. The line widths and the
highlight band follow the stack.

## Typing animation

`visibleCharacters` uses the same counting as `useTypewriter().length`:

```tsx
import { useTypewriter } from '@celesta.studio/text';

function Typing() {
  const { length } = useTypewriter(source, { from: 15, framesPerChar: 0.5 });
  return <Code x={64} y={64} language="ts" style={style} visibleCharacters={length}>{source}</Code>;
}
```

The full source is tokenized once, so colors reflect the finished code while
it is being typed, and layout does not shift as characters appear.

To reveal whole lines in steps, convert a position to a count with
`codeCharacterCount(source, { line, column })` (one-based; a plain function,
usable anywhere). Column 1 of line 4 reveals exactly the first three lines:

```tsx
<Code language="ts" visibleCharacters={codeCharacterCount(source, { line: 4, column: 1 })}>{source}</Code>
```

## Themes

`codeThemes.dark` and `codeThemes.light` are
`{ foreground, highlightLine, tokens: { [tokenName]: color } }`. Extend one:

```tsx
const theme = {
  ...codeThemes.dark,
  highlightLine: '#a68bbf30',
  tokens: { ...codeThemes.dark.tokens, keyword: '#e0b7ff' },
};
```

Token names come from the twinkleplop tokenizer: `keyword`, `builtin`,
`function`, `tag_name`, `type`, `namespace`, `string`, `template`, `regex`,
`number`, `constant`, `boolean`, `attr_name`, `property`, `parameter`,
`punctuation`, `operator`, `comment`, and more. JSON object keys are
`property`; string values stay `string`. In bash, a word that starts with a
letter, digit, or `_` is one `identifier` through its hyphens, dots, and
slashes (`Celesta-export`, `scripts/migrate-packages.mjs`), so `keyword` and
`builtin` only mark whole words (`export`, not the `export` in
`Celesta-export`). A flag such as `--bit-depth` is one `parameter`. A leading
`./` or `/` keeps `punctuation`/`operator` (`./test.sh` is `.`, `/`,
`test.sh`), and inside `$((…))` and `${…}`, `-` stays an `operator`. Names a theme does not list use
`foreground`. `tokenizeCode(source, language?)` returns the tokens (text,
type, UTF-16 `[start, end)` offsets) if you need to check names; to draw
code your own way, see [Draw it yourself](references/draw-it-yourself.md).

## Carets and annotations

`useCodePoint(source, { line, column }, style?, tabSize?)` measures a source
position with the same font and tab expansion as `Code` and returns
`{ x, y, baseline, lineHeight }` relative to Code's top-left (before group
transforms). `line` and `column` are one-based; columns count original code
points; `column` may be one past the line's last character for a caret at
line end. Invalid positions throw.

```tsx
const caret = useCodePoint(source, { line: 1, column: 7 }, style);
return <Group x={64} y={64}>
  <Code language="ts" style={style}>{source}</Code>
  <Rect x={caret.x} y={caret.y} width={2} height={caret.lineHeight} fill="#a68bbf" />
</Group>;
```

Pass the same `style` and `tabSize` you give `Code`.


## Limits

- `Code` measures text, so `scripts/inspect.mjs` checks an entry that uses
  it through the exporter (see Measured text in the `celesta` skill's verify reference);
  without one it reports those frames as `UNSUPPORTED inspection`. Check how it looks with
  a PNG frame export (see Look at real frames in the `celesta` skill's verify reference).
- Each non-empty line is one `Text` with `style.colorRuns`, so kerning,
  ligatures, and combining clusters are shaped across color boundaries. A
  shaped cluster takes its first code point's color and appears as a whole.
  Use a monospaced font and left-to-right code for conventional indentation.
- Typing re-rasterizes the line being typed on each new character (its
  shaping is cached). A line wider than the GPU texture limit is rasterized
  below 1x and can look softer. Show the part of a file that matters rather
  than hundreds of lines.
- The browser playground (`@celesta.studio/web`) does not support `@celesta-plugin/code`.
