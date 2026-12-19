import { Group, Rect, Text } from '@celesta.studio/react';
import { Arrow } from '@celesta.studio/shapes';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { BAR, BEAT, frames } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, mono, rise } from './common';

// PLUGINS: three things a plugin can now say, a column each, a beat apart.
// The `jingle` plugin is an example made up for this scene; the keys, the
// hook and the folders are Celesta's.

const COLUMN = (STAGE.width - 56 - 2 * 20) / 3;

function Column({ index, frame, title, pull, lines, note }: {
  index: number; frame: number; title: string; pull: number; lines: readonly (readonly [string, boolean?])[]; note: string;
}) {
  const P = useP();
  const from = frames(4) + index * BEAT;
  const p = rise(frame, from, frames(10));
  return (
    <Group x={28 + index * (COLUMN + 20)} y={70 + 30 * (1 - p)} opacity={p}>
      <Rect width={COLUMN} height={STAGE.height - 96} fill={P.ground} />
      <Rect width={COLUMN} height={4} fill={P.main} />
      <Text x={18} y={22} style={mono(21, P.second, 700)}>{title}</Text>
      <Text x={COLUMN - 18} y={26} anchorX={1} style={mono(15, P.dim)}>{`#${pull}`}</Text>
      {lines.map(([line, lit], i) => (
        <Text key={i} x={18} y={72 + i * 28} opacity={rise(frame, from + frames(6 + i * 2))} style={mono(15, lit ? P.main : P.grey)}>{line}</Text>
      ))}
      <Text x={18} y={STAGE.height - 96 - 62} opacity={rise(frame, from + frames(24))} style={mono(14, P.dim)}>{note.split('\n')[0]}</Text>
      <Text x={18} y={STAGE.height - 96 - 40} opacity={rise(frame, from + frames(24))} style={mono(14, P.dim)}>{note.split('\n')[1] ?? ''}</Text>
    </Group>
  );
}

export function PluginsDemo({ frame }: DemoProps) {
  const P = useP();
  const arrow = rise(frame, BAR, frames(12));
  return (
    <Group>
      <TitleBand title="plugin.json" right="jingle 0.1.0 (an example)" />
      <Column index={0} frame={frame} title="dependencies" pull={963} note={'celesta plugin add jingle\ninstalls and locks score too.'}
        lines={[['{'], ['  "id": "jingle",'], ['  "dependencies": {', true], ['    "score": "^0.12.0"', true], ['  }', true], ['}'], [''], ['celesta.lock'], ['  jingle  0.1.0'], ['  score   0.12.0', true]]} />
      <Column index={1} frame={frame} title="hooks" pull={984} note={'The hook changes the esbuild\noptions an entry is bundled with.'}
        lines={[['"hooks": "js/hooks.ts"', true], [''], ['import { definePlugin }'], ["  from '@celesta.studio/"], ["        plugin-kit';"], [''], ['export default definePlugin({'], ['  bundler(options) {', true], ['    return options;', true], ['  },', true], ['});']]} />
      <Column index={2} frame={frame} title="skills" pull={970} note={'Copied into the project for\nagents; MCP read_docs serves them.'}
        lines={[['"skills": [', true], ['  "skills/celesta-jingle"', true], [']', true], [''], ['.claude/skills/'], ['  celesta-jingle/'], ['    SKILL.md', true], ['.agents/skills/'], ['  celesta-jingle/'], ['    SKILL.md', true]]} />
      <Arrow x1={28 + COLUMN - 96} y1={70 + 72 + 3 * 28 + 10} x2={28 + COLUMN - 96 + 60 * arrow} y2={70 + 72 + 3 * 28 + 10} stroke={P.accent} strokeWidth={4} opacity={arrow} />
    </Group>
  );
}
