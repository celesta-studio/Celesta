import { Easings, Group, Rect, Text, interpolate, keyframes } from '@celesta.studio/react';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { BAR, BEAT, CHAPTER_LENGTH, frames } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, clamp, mono, rise } from './common';

// KEYFRAMES: the inspector's keyframe list. Two keys at first; on the
// second bar a third is added at the playhead, and the TSX gains its line.
// The square is moved by keyframes() from the very keys listed.

interface Key { frame: number; value: number; easing: string }
const BEFORE: readonly Key[] = [{ frame: 0, value: 0, easing: 'linear' }, { frame: 90, value: 560, easing: 'easeInOutCubic' }];
const ADDED: Key = { frame: 60, value: 130, easing: 'easeOutBack' };
const AFTER: readonly Key[] = [BEFORE[0], ADDED, BEFORE[1]];
const EASINGS = { linear: Easings.linear, easeInOutCubic: Easings.easeInOutCubic, easeOutBack: Easings.back().easeOut } as const;
const SPAN = 100;
const TRACK = { x: 28, y: 112, width: 600 };

export function KeyframesDemo({ frame }: DemoProps) {
  const P = useP();
  const added = frame >= BAR;
  const keys = added ? AFTER : BEFORE;
  // The playhead runs the span once a bar; it stops on frame 60 while the key is added.
  const playhead = frame >= BAR - BEAT && frame < BAR + BEAT ? ADDED.frame
    : interpolate(frame % BAR, [0, BAR - 1], [0, SPAN], clamp);
  const x = keyframes(playhead, keys.map((key) => ({ frame: key.frame, value: key.value, easing: EASINGS[key.easing as keyof typeof EASINGS] })));
  const at = (f: number) => TRACK.x + (f / SPAN) * TRACK.width;
  const flash = added ? 1 - rise(frame, BAR, frames(14)) : 0;
  return (
    <Group>
      <TitleBand title="Inspector · Rect · x" right={`${keys.length} keys`} />
      <Group y={70}>
        <Rect x={TRACK.x} y={TRACK.y - 70} width={TRACK.width} height={140} fill={P.ground} />
        <Rect x={TRACK.x + 12 + (x / 560) * (TRACK.width - 76)} y={TRACK.y - 26} width={52} height={52} fill={P.main} />
        <Rect x={TRACK.x} y={TRACK.y + 92} width={TRACK.width} height={2} fill={P.line} />
        {keys.map((key) => (
          <Rect key={key.frame} x={at(key.frame)} y={TRACK.y + 93} anchorX={0.5} anchorY={0.5} rotation={45}
            width={key === ADDED ? 18 + 14 * flash : 18} height={key === ADDED ? 18 + 14 * flash : 18} fill={key === ADDED ? P.main : P.second} />
        ))}
        <Rect x={at(playhead) - 1} y={TRACK.y - 78} width={2} height={196} fill={P.accent} />
        <Text x={at(playhead) + 8} y={TRACK.y - 76} style={mono(15, P.accent)}>{`f ${Math.round(playhead)}`}</Text>
      </Group>
      <Group x={TRACK.x} y={318}>
        <Text style={mono(15, P.dim)}>frame</Text>
        <Text x={110} style={mono(15, P.dim)}>value</Text>
        <Text x={220} style={mono(15, P.dim)}>easing</Text>
        {keys.map((key, i) => (
          <Group key={key.frame} y={30 + i * 44}>
            <Rect width={TRACK.width} height={38} fill={key === ADDED ? P.tint : P.raised} />
            <Text x={12} y={19} anchorY={0.5} style={mono(18, P.second)}>{String(key.frame)}</Text>
            <Text x={110} y={19} anchorY={0.5} style={mono(18, P.second)}>{String(key.value)}</Text>
            <Text x={220} y={19} anchorY={0.5} style={mono(18, key === ADDED ? P.main : P.grey)}>{key.easing}</Text>
          </Group>
        ))}
        <Group y={30 + 3 * 44} opacity={added ? 0.6 : 1}>
          <Rect width={196} height={38} stroke={P.main} strokeWidth={2} fill={frame >= BAR - frames(6) && !added ? P.tint : undefined} />
          <Text x={98} y={19} anchorX={0.5} anchorY={0.5} style={mono(17, P.main, 700)}>+ key at playhead</Text>
        </Group>
      </Group>
      <Rect x={660} y={45} width={1} height={STAGE.height - 45} fill={P.line} />
      <Group x={684} y={78}>
        <Text style={mono(15, P.dim)}>scene.tsx, rewritten</Text>
        <Text y={40} style={mono(17, P.second)}>{'x={keyframes(frame, ['}</Text>
        {AFTER.map((key, i) => {
          const isNew = key === ADDED;
          if (isNew && !added) return null;
          const row = added ? i : Math.min(i, 1);
          return (
            <Group key={key.frame} y={76 + row * 62} opacity={isNew ? rise(frame, BAR, frames(8)) : 1}>
              {isNew ? <Rect x={-10} y={-6} width={410} height={58} fill={P.tint} /> : null}
              <Text style={mono(17, isNew ? P.main : P.grey)}>{`  { frame: ${key.frame}, value: ${key.value},`}</Text>
              <Text y={24} style={mono(17, isNew ? P.main : P.grey)}>{`    easing: ${key.easing === 'easeOutBack' ? 'Easings.back().easeOut' : `Easings.${key.easing}`} },`}</Text>
            </Group>
          );
        })}
        <Text y={76 + (added ? 3 : 2) * 62} style={mono(17, P.second)}>{'])}'}</Text>
        <Text y={360} opacity={rise(frame, CHAPTER_LENGTH - frames(50))} style={mono(15, P.dim)}>Keys passed through props are editable too.</Text>
      </Group>
    </Group>
  );
}
