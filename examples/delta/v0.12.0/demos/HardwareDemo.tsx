import { Group, Rect, Text } from '@celesta.studio/react';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { BAR, frames } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, Typed, blink, mono, rise, typed } from './common';

// HARDWARE: the encoders by id, as --video-encoder takes them, and what
// each runs on. Left alone, Celesta picks: on Linux NVENC first, VA-API
// when neither NVENC nor the x264 plugin is there.

const ENCODERS = [
  { id: 'ffmpeg/h264_nvenc', os: 'Linux', on: 'NVIDIA GPU', note: 'new · picked first', fresh: true },
  { id: 'ffmpeg/h264_vaapi', os: 'Linux', on: 'Intel, AMD (VA-API)', note: 'new', fresh: true },
  { id: 'avfoundation/h264', os: 'macOS', on: 'media engine', note: 'hardware=true | false', fresh: false },
  { id: 'avfoundation/hevc', os: 'macOS', on: 'media engine', note: 'hardware=true | false', fresh: false },
] as const;
const COMMAND = 'celesta export --video-encoder ffmpeg/h264_nvenc film.tsx out.mp4';

export function HardwareDemo({ frame }: DemoProps) {
  const P = useP();
  // From the second bar the one Celesta picks by itself on Linux is lit.
  const picked = frame >= BAR ? 0 : -1;
  return (
    <Group>
      <TitleBand title="celesta export --describe" right="H.264 · HEVC" />
      <Group x={28} y={70}>
        <Text style={mono(15, P.dim)}>encoder</Text>
        <Text x={330} style={mono(15, P.dim)}>system</Text>
        <Text x={470} style={mono(15, P.dim)}>encodes on</Text>
        {ENCODERS.map((encoder, i) => {
          const p = rise(frame, frames(6 + i * 5), frames(10));
          const lit = i === picked;
          return (
            <Group key={encoder.id} y={32 + i * 78 + 20 * (1 - p)} opacity={p}>
              <Rect width={STAGE.width - 56} height={66} fill={lit ? P.main : P.raised} />
              <Rect width={6} height={66} fill={encoder.fresh ? P.main : P.line} />
              <Text x={22} y={33} anchorY={0.5} style={mono(21, lit ? P.ground : P.second, 700)}>{encoder.id}</Text>
              <Text x={330} y={33} anchorY={0.5} style={mono(18, lit ? P.ground : P.grey)}>{encoder.os}</Text>
              <Text x={470} y={33} anchorY={0.5} style={mono(18, lit ? P.ground : P.grey)}>{encoder.on}</Text>
              <Text x={STAGE.width - 56 - 20} y={33} anchorX={1} anchorY={0.5} style={mono(16, lit ? P.ground : encoder.fresh ? P.main : P.dim, 700)}>{encoder.note}</Text>
            </Group>
          );
        })}
      </Group>
      <Group x={28} y={434} opacity={rise(frame, BAR - frames(10))}>
        <Text style={mono(19, P.main, 700)}>$</Text>
        <Typed x={28} text={COMMAND} n={typed(frame, BAR - frames(8), 2.2)} style={mono(19, P.second)} caret={blink(frame)} />
        <Text y={40} opacity={rise(frame, BAR + frames(40))} style={mono(16, P.dim)}>hardware=false keeps the Mac's media engine out: --video-option hardware=false</Text>
      </Group>
    </Group>
  );
}
