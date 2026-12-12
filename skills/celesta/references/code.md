# Syntax-highlighted code (`@celesta-plugin/code`)

Draws syntax-highlighted code walkthroughs, typing reveals, line highlights, and carets using Celesta's `Text` and `Rect` layers. Celesta includes it, so import it without adding anything (never `npm install` it); `celesta plugin add code` only pins a version, and a declared plugin is used instead of the included copy.

## Contents

- [Code component](#code-component)
- [Typing reveals and line steps](#typing-reveals-and-line-steps)
- [Themes and tokens](#themes-and-tokens)
- [Carets and custom line rendering](#carets-and-custom-line-rendering)
- [Limits](#limits)

## Code component

```tsx
import { Assets, Composition, Font, Rect } from '@celesta.studio/react';
import { Code, codeThemes } from '@celesta-plugin/code';

const source = `const message: string = 'Hello, Celesta.';\nconsole.log(message);\n`;
const style = { fontFamily: ['JetBrains Mono', 'Noto Sans JP'], fontSize: 32, lineHeight: 48 };

export default function Root() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={150} lang="ja-JP">
      <Assets>
        <Font src="./fonts/JetBrainsMono-Regular.ttf" />
        <Font google="Noto Sans JP" weights={[400]} />
      </Assets>
      <Rect width={1920} height={1080} fill="#18181b" />
      <Code x={160} y={200} language="ts" style={style} theme={codeThemes.dark}
        highlightLines={[2]} highlightWidth={1600}>
        {source}
      </Code>
    </Composition>
  );
}
```

| Prop | Notes |
| --- | --- |
| `children` | Source string (preserving indentation and newlines). |
| `language` | `'tsx' \| 'ts' \| 'json' \| 'bash' \| 'text'` (`'text'` default). |
| `style` | `TextStyle` (`align` must be `'left'` or omitted; pass `fontFeatures: { liga: false, calt: false }` to disable coding ligatures). Draw panel backgrounds separately with `<Panel>` or `<Rect>`. |
| `theme` | `codeThemes.dark` (default), `codeThemes.light`, or `{ foreground, highlightLine, tokens }`. |
| `visibleCharacters` | Prefix length in **original** Unicode code points (tabs = 1, LF = 1, CRLF = 2; default `Infinity`). Full source is tokenized upfront so colors and layout never jump during typing. |
| `highlightLines`, `highlightWidth` | 1-based line numbers to highlight across full width (or `highlightWidth` px). |
| `tabSize` | Tab stop width in code points (default `2`). |

## Typing reveals and line steps

- **Character-by-character:** Pass `useTypewriter(source, { from: 15, framesPerChar: 0.5 }).length` to `visibleCharacters`.
- **Line-by-line steps:** `codeCharacterCount(source, { line, column })` (1-based) converts a `(line, column)` position to a `visibleCharacters` count (`{ line: 4, column: 1 }` reveals lines 1–3).

## Themes and tokens

Extend `codeThemes.dark` or `codeThemes.light` (`{ ...codeThemes.dark, tokens: { ...codeThemes.dark.tokens, keyword: '#e0b7ff' } }`). Token keys include `keyword`, `builtin`, `function`, `tag_name`, `type`, `namespace`, `string`, `template`, `regex`, `number`, `constant`, `boolean`, `attr_name`, `property`, `parameter`, `identifier`, `punctuation`, `operator`, `comment`. Inspect raw tokens with `tokenizeCode(source, language?)` or uncolored expanded lines with `codeLines(tokens, tabSize?)`.

## Carets and custom line rendering

- **`useCodePoint(source, { line, column }, style?, tabSize?)`**: Returns `{ x, y, baseline, lineHeight }` (1-based original code-point coordinates; `column` may be `lineLength + 1` for end-of-line) using native shaping.
- **`highlightCode(source, { language?, theme?, tabSize? })`**: Returns `{ text, start, columns, runs }[]` so you can render custom per-line animations with `<Text y={i * lineHeight + ascent} anchorY="baseline" style={{ ...style, fill: { type: 'solid', color: theme.foreground }, colorRuns: line.runs, visibleCharacters: line.columns[shown] }}>{line.text}</Text>`.

## Limits

- `<Code>` and `useCodePoint` shape text natively, so `inspect.mjs` requires `--native` (otherwise exits 2 with `UNSUPPORTED inspection`).
- The browser playground (`@celesta.studio/web`) supports `<Code>` and `highlightCode`, except `useCodePoint()` (which requires native glyph metrics).
