import { Easings, Group, Rect, Text, interpolate } from '@celesta.studio/react';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { DURATION, FPS } from '../timeline';
import type { DemoProps } from './common';
import { mono, rise } from './common';

// EXPORT: the official presets as plugins/ffmpeg/plugin.json declares them
// (name, video and audio bitrate), the GIF encoder's component id beside a
// loop stepped at a GIF's rate, and a progress bar with the speed and the
// time left. The bar is drawn after the editor's and the exporter's; its
// numbers are this film's frame count at a round speed.
const PRESETS = [
  ['YouTube 1080p', '8 Mbps', '384 kbps'],
  ['YouTube Shorts', '8 Mbps', '384 kbps'],
  ['TikTok', '8 Mbps', '192 kbps'],
  ['Instagram Reels', '8 Mbps', '128 kbps'],
  ['niconico', '12 Mbps', '320 kbps'],
] as const;
const SPEED = 90;

export function ExportDemo({ frame }: DemoProps) {
  const P = useP();
  const picked = frame < 52 ? 0 : 1;
  const done = interpolate(frame, [14, 112], [0, 1], { easing: Easings.easeInOutCubic, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
  const at = Math.round(done * DURATION);
  const left = Math.ceil((DURATION - at) / SPEED);
  // The loop: a square stepping round a ring, twelve positions a turn.
  const tick = Math.floor(frame / 3);
  const angle = (tick % 12) / 12 * Math.PI * 2;
  return (
    <Group>
      <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />
      <Group x={36} y={34}>
        <Text style={mono(18, P.grey)}>Presets · Plugins</Text>
        {PRESETS.map(([name, video, audio], i) => (
          <Group key={name} y={38 + i * 58} opacity={rise(frame, 8 + i * 3, 6)}>
            <Rect width={600} height={48} fill={i === picked ? P.tint : P.ground} stroke={i === picked ? P.main : P.line} strokeWidth={i === picked ? 2 : 1} />
            <Text x={18} y={24} anchorY={0.5} style={mono(20, i === picked ? P.second : P.grey, 700)}>{name}</Text>
            <Text x={582} y={24} anchorX={1} anchorY={0.5} style={mono(17, i === picked ? P.second : P.dim)}>{`H.264 ${video} · AAC ${audio}`}</Text>
          </Group>
        ))}
      </Group>
      <Group x={676} y={34}>
        <Text style={mono(18, P.grey)}>loop.gif</Text>
        <Rect y={38} width={288} height={282} fill={P.ground} stroke={P.line} strokeWidth={1} />
        {Array.from({ length: 12 }, (_, i) => (
          <Rect key={i} x={144 + Math.cos(i / 12 * Math.PI * 2) * 86 - 5} y={179 + Math.sin(i / 12 * Math.PI * 2) * 86 - 5} width={10} height={10} fill={P.line} />
        ))}
        <Rect x={144 + Math.cos(angle) * 86 - 22} y={179 + Math.sin(angle) * 86 - 22} width={44} height={44} fill={P.main} />
        <Text x={144} y={179} anchorX={0.5} anchorY={0.5} style={mono(17, P.grey)}>builtin/gif</Text>
      </Group>
      <Group x={36} y={410}>
        <Text style={mono(18, P.grey)}>{`celesta export film.tsx film.mp4 --preset '${PRESETS[picked][0]}'`}</Text>
        <Rect y={44} width={928} height={30} fill={P.ground} stroke={P.line} strokeWidth={1} />
        <Rect y={44} width={928 * done} height={30} fill={P.main} />
        <Text y={98} style={mono(26, P.second, 700)}>{`frame ${String(at).padStart(4)}/${DURATION}`}</Text>
        <Text x={928} y={98} anchorX={1} style={mono(26, done >= 1 ? P.main : P.second, 700)}>
          {done >= 1 ? `done · ${DURATION / FPS} s of video` : `${SPEED}.0 fps · ${left} s left`}
        </Text>
      </Group>
    </Group>
  );
}
