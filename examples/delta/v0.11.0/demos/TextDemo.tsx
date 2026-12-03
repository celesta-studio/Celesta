import { Group, Rect, Text, useTextMetrics } from '@celesta.studio/react';
import { TextReveal, useTypewriter } from '@celesta.studio/text';
import { FONT, solid } from '../../components/theme';
import { STAGE } from '../layout';
import { useP } from '../theme';
import type { DemoProps } from './common';
import { mono } from './common';

// TEXT REVEAL: three <TextReveal>s, by word, by Japanese phrase and by
// grapheme, and a typewriter that waits after a comma and a full stop.
export const TEXT_PHRASE = '文節ごとに、すべり込む。';
const ROWS = [
  { label: 'unit="word"', text: 'Every update is a diff.', unit: 'word', from: 12, stagger: 4 },
  { label: 'unit="phrase"', text: TEXT_PHRASE, unit: 'phrase', from: 30, stagger: 6 },
  { label: 'unit="grapheme"', text: 'CELESTA 0.11.0', unit: 'grapheme', from: 48, stagger: 2 },
] as const;
const TYPED = 'Wait, for it. Now.';
const ROW = 150;
// The mask is taller than the font size: a hidden unit waits one mask
// height below, and the tops of Japanese glyphs reach above a 58 px box.
const LINE = 84;
const LEAD = 14;

export function TextDemo({ frame }: DemoProps) {
  const P = useP();
  const typing = useTypewriter(TYPED, { from: 66, framesPerChar: 1.5, pauses: { ',': 9, '.': 12 } });
  const line = { fontFamily: FONT.sans, fontSize: 58, fontWeight: 700, fill: solid(P.second) } as const;
  const typed = { ...line, fontFamily: FONT.mono, fontSize: 50 } as const;
  // The caret covers a capital, baseline to cap height, and 5 px either way.
  const { ascent, capHeight } = useTextMetrics('M', typed);
  const cap = capHeight || 0.73 * typed.fontSize;
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />
      {ROWS.map((row, i) => (
        <Group key={row.label} x={44} y={30 + i * ROW}>
          <Text style={mono(18, frame >= row.from ? P.main : P.dim, 700)}>{row.label}</Text>
          <TextReveal y={34 - LEAD} lineHeight={LINE} baseline={(LEAD + 0.8 * line.fontSize) / LINE} style={line} unit={row.unit} from={row.from} stagger={row.stagger} durationInFrames={14}>{row.text}</TextReveal>
          <Rect y={ROW - 22} width={912} height={1} fill={P.line} />
        </Group>
      ))}
      <Group x={44} y={30 + 3 * ROW}>
        <Text style={mono(18, frame >= 66 ? P.main : P.dim, 700)}>{"pauses: { ',': 9, '.': 12 }"}</Text>
        {typing.text ? <Text y={34 + ascent} anchorY="baseline" style={typed}>{typing.text}</Text> : null}
        {frame >= 66 && typing.caretVisible ? <Rect x={typing.length * 30 + 4} y={34 + ascent - cap - 5} width={26} height={cap + 10} fill={P.main} /> : null}
      </Group>
    </Group>
  );
}
