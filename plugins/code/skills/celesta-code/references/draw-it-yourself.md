# Draw it yourself (`@celesta-plugin/code`)

When `Code`'s colors are right but its staging is not (typing one line per
beat, an accent beside a line, a band reaching the frame edge), take its lines
and draw them yourself. `highlightCode(source, { language?, theme?, tabSize? })`
returns the lines `Code` draws, with its rules and defaults (`'text'`,
`codeThemes.dark`, tab size 2): LF, CRLF, and CR end a line, tabs expand to tab
stops, and token types the theme does not list use `foreground`. It is a plain
function; call it once outside the component when the source is fixed.

Each line is `{ text, start, columns, runs }`:

| Field | Meaning |
| --- | --- |
| `text` | The line with tabs expanded, without its line break. Empty lines are `''`; keep them, they hold their row. |
| `start` | Original source code points before the line, counted like `visibleCharacters` (a tab 1, LF 1, CRLF 2). |
| `columns` | `columns[i]` is the expanded column after the line's first `i` original code points. `columns[0]` is 0; the last entry is `text`'s length in code points. Use it to turn a source count into `Text`'s `visibleCharacters`, which counts the expanded text. |
| `runs` | `{ start, end, color, type }` over expanded code-point columns, in order and covering all of `text`. Pass them as `style.colorRuns` as they are. Adjacent tokens of the same color share one run, which keeps the first token's `type`. |

One `Text` per line, with `Code`'s style and its placement (each baseline at
the ascent of `'M'` below the line's top, `anchorY="baseline"`), draws exactly
what `Code` draws. `visible` here is a whole number of original code points,
like `Code`'s `visibleCharacters`:

```tsx
import { Group, Text, useTextMetrics } from '@celesta.studio/react';
import { codeThemes, highlightCode } from '@celesta-plugin/code';

const style = { fontFamily: 'JetBrains Mono', fontSize: 32, lineHeight: 48 };
const theme = codeThemes.dark;
const lines = highlightCode(source, { language: 'ts', theme });

function OwnCode({ visible = Infinity }: { visible?: number }) {
  const { ascent } = useTextMetrics('M', style);
  return <Group x={160} y={200}>
    {lines.map((line, i) => {
      if (!line.text || visible <= line.start) return null;
      const shown = Math.min(visible - line.start, line.columns.length - 1);
      return <Text key={i} y={i * style.lineHeight + ascent} anchorY="baseline" style={{
        ...style, fill: { type: 'solid', color: theme.foreground },
        colorRuns: line.runs, visibleCharacters: line.columns[shown],
      }}>{line.text}</Text>;
    })}
  </Group>;
}
```

To color with `<Span>` instead, slice by code point (a `Text` takes
`colorRuns` or `<Span>` fills, not both):

```tsx
const characters = Array.from(line.text);
<Text style={style}>
  {line.runs.map((run, i) => (
    <Span key={i} style={{ fill: run.color }}>{characters.slice(run.start, run.end).join('')}</Span>
  ))}
</Text>
```

Type the lines one per beat, here 20 frames apart at two source code points
per frame (`plugins/code/js/examples/lines.tsx` is a complete version):

```tsx
function LineByLine() {
  const frame = useCurrentFrame();
  const { ascent } = useTextMetrics('M', style);
  return <Group x={160} y={200}>
    {lines.map((line, i) => {
      const typed = Math.max(0, Math.floor((frame - i * 20) * 2));
      if (!line.text || typed === 0) return null;
      return <Text key={i} y={i * style.lineHeight + ascent} anchorY="baseline" style={{
        ...style, fill: { type: 'solid', color: theme.foreground }, colorRuns: line.runs,
        visibleCharacters: line.columns[Math.min(typed, line.columns.length - 1)],
      }}>{line.text}</Text>;
    })}
  </Group>;
}
```

`highlightCode` does not know glyph widths. For x positions (a caret, the end
of a band at a line's text) measure: `useCodePoint()` for a source position,
or `useTextMetrics()` with `textCaret()` on a line (see the `celesta` skill's text reference).

For per-token work, `codeLines(tokenizeCode(source, language), tabSize?)`
returns the same lines uncolored, with one run for each stretch of adjacent
same-type tokens: `{ type, text, column }`, where `text` is tab-expanded and
`column` is the expanded start column.
