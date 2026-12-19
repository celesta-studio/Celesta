import { Group, Rect, Text } from '@celesta.studio/react';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { BAR, BEAT, frames } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, Typed, blink, mono, rise, typed } from './common';

// INSTALL: the two commands, typed, and the packages 0.12.0 publishes to
// npm (every workspace package that is not private), each at Celesta's
// version.

const BREW = 'brew install celesta-studio/tap/celesta-cli';
const NPM = 'npm install --save-dev @celesta.studio/plugin-kit@~0.12.0';
const PACKAGES = ['react', 'text', 'shapes', 'layout', 'transitions', 'shader', 'math', 'character', 'media-utils', 'debug', 'project', 'exporter', 'plugin-kit', 'plugin-build'] as const;

export function InstallDemo({ frame }: DemoProps) {
  const P = useP();
  const brew = typed(frame, frames(4), 2.4);
  const npm = typed(frame, BAR, 2.6);
  return (
    <Group>
      <TitleBand title="zsh" right="macOS · Linux" />
      <Group x={28} y={72}>
        <Text style={mono(20, P.main, 700)}>$</Text>
        <Typed x={28} text={BREW} n={brew} style={mono(20, P.second)} caret={frame < BAR - BEAT} />
        <Text y={36} opacity={rise(frame, frames(30))} style={mono(17, P.grey)}>  ==&gt; Pouring celesta-cli 0.12.0</Text>
        <Text y={64} opacity={rise(frame, frames(38))} style={mono(17, P.grey)}>  celesta --version  →  celesta 0.12.0</Text>
        <Text y={92} opacity={rise(frame, frames(46))} style={mono(17, P.dim)}>  beta channel: celesta-studio/tap/celesta-cli-beta</Text>
        <Group y={140} opacity={frame >= BAR - frames(4) ? 1 : 0}>
          <Text style={mono(20, P.main, 700)}>$</Text>
          <Typed x={28} text={NPM} n={npm} style={mono(20, P.second)} caret={blink(frame)} />
        </Group>
      </Group>
      <Rect x={28} y={262} width={STAGE.width - 56} height={1} fill={P.line} />
      <Text x={28} y={278} opacity={rise(frame, BAR + frames(10))} style={mono(15, P.dim)}>{`@celesta.studio/* on npm · ${PACKAGES.length} packages · 0.12.0`}</Text>
      <Group x={28} y={314}>
        {PACKAGES.map((name, i) => {
          const p = rise(frame, BAR + frames(12 + i * 2), frames(8));
          return (
            <Group key={name} x={(i % 5) * 212} y={Math.floor(i / 5) * 62 + 16 * (1 - p)} opacity={p}>
              <Rect width={200} height={48} fill={name.startsWith('plugin-') ? P.main : P.raised} />
              <Text x={100} y={24} anchorX={0.5} anchorY={0.5} style={mono(18, name.startsWith('plugin-') ? P.ground : P.second, 700)}>{name}</Text>
            </Group>
          );
        })}
      </Group>
    </Group>
  );
}
