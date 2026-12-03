import { Group, Rect, Text, useVideoConfig } from '@celesta.studio/react';
import { C } from '../../components/theme';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { chapterAt } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, mono, rise } from './common';

// LINT: the warnings `--check-quality` printed for a deliberately bad test
// composition (shortened; the codes and numbers are the exporter's own),
// and this frame's Math.random(): it is seeded by the frame's time, so the
// number is the same on every render of this frame.
const ISSUES = [
  { at: 12, code: 'short_scene', text: 'chapter "blank" lasts 0.67 s, under 1 s' },
  { at: 28, code: 'flashing', text: '7 flashes within one second, more than 3' },
  { at: 44, code: 'low_contrast_text', text: '2.08:1 against what is behind it, below 3:1' },
  { at: 60, code: 'blank_first_frame', text: 'frame 0 is one flat color (#000000)' },
] as const;

export function LintDemo({ frame }: DemoProps) {
  const P = useP();
  const { fps } = useVideoConfig();
  const absolute = chapterAt(8) + frame;
  // Real: drawn from the frame-seeded generator, new in 0.11.0.
  const random = Math.random();
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />
      <TitleBand title="celesta export film.tsx --check-quality" />
      <Group x={30} y={74}>
        {ISSUES.map((issue, i) => (
          <Group key={issue.code} y={i * 86} opacity={rise(frame, issue.at, 6)}>
            <Rect width={6} height={66} fill={P.accent} />
            <Text x={22} y={0} style={mono(22, P.accent, 700)}>{`warning: ${issue.code}`}</Text>
            <Text x={22} y={34} style={mono(20, P.second)}>{issue.text}</Text>
          </Group>
        ))}
        <Text y={4 * 86 + 4} opacity={rise(frame, 76, 6)} style={mono(20, P.grey)}>check complete: 5 issue(s) found</Text>
      </Group>
      <Rect y={480} width={STAGE.width} height={1} fill={P.line} />
      <Group x={30} y={506}>
        <Text style={mono(18, P.grey)}>{`Math.random() on frame ${absolute} (${(absolute / fps).toFixed(2)} s)`}</Text>
        <Text y={36} style={mono(54, P.second, 700)}>{random.toFixed(6)}</Text>
        <Text x={940} y={58} anchorX={1} style={mono(18, C.green, 700)}>the same on every render</Text>
      </Group>
    </Group>
  );
}
