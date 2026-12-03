import { Group, Text } from '@celesta.studio/react';
import { C } from '../../components/theme';
import { useP } from '../theme';
import { FRAMES_PER_CHAR, INIT_LINES } from '../typing';
import type { DemoProps } from './common';
import { TitleBand, Typed, mono } from './common';

// INIT: a terminal. The template list and the two lines after `init` are
// what `celesta templates` and `celesta init` print (0.11.0); the score
// ticks on every character typed here (typing.ts).
const PROMPT = '~/work %';
const SIZE = 23;
const INDENT = (PROMPT.length + 1) * 0.6 * SIZE;

export function InitDemo({ frame }: DemoProps) {
  const P = useP();
  const lines = INIT_LINES.filter((line) => frame >= line.at);
  const last = lines[lines.length - 1];
  return (
    <Group>
      <TitleBand title="zsh" right="celesta 0.11.0" />
      <Group x={30} y={78}>
        {lines.map((line, i) => (
          <Group key={i} y={i * 72}>
            {line.command ? (
              <>
                <Text style={mono(SIZE, P.dim)}>{PROMPT}</Text>
                <Typed x={INDENT} text={line.text} n={(frame - line.at) / FRAMES_PER_CHAR + 1}
                  style={mono(SIZE, P.second, 700)} caret={line === last} />
              </>
            ) : <Text style={mono(SIZE, line.tone === 'ok' ? C.green : P.grey)}>{line.text}</Text>}
          </Group>
        ))}
      </Group>
    </Group>
  );
}
