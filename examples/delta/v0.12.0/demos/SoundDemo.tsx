import { Group, Rect, Text } from '@celesta.studio/react';
import { STAGE } from '../layout';
import { score } from '../score';
import { useP } from '../theme';
import { BAR, BEAT, DURATION, FPS, chapterAt, frames } from '../timeline';
import type { DemoProps } from './common';
import { TitleBand, Typed, blink, mono, rise, typed } from './common';

// SOUND ONLY: the command that writes this film's mix alone, and the mix:
// a bar for every eighth note of the film, as tall as what the score plays
// there (score.events). The drums stop for this scene's first bar.

const COMMAND = 'celesta export --react ./film-0.12.0.tsx delta-0.12.0.m4a';
const SLOT = BEAT / 2;
const SLOTS = Math.ceil(DURATION / SLOT);
const LEVELS = (() => {
  const levels = Array.from({ length: SLOTS }, () => 0);
  for (const event of score.events) {
    const slot = Math.max(0, Math.min(SLOTS - 1, Math.floor(event.frame / SLOT)));
    levels[slot] += event.vel * (event.kind === 'drum' ? 1 : 0.7);
  }
  const peak = Math.max(...levels);
  return levels.map((level) => Math.sqrt(level / peak));
})();
const FORMATS: readonly (readonly [string, string])[] = [['.m4a', 'AAC'], ['.wav', 'PCM'], ['.mp3', 'LAME']];
/** The film's frame this scene starts on. */
const FROM = chapterAt(5);
const WAVE = { x: 28, y: 300, width: STAGE.width - 56, height: 150 };

export function SoundDemo({ frame }: DemoProps) {
  const P = useP();
  const chars = typed(frame, frames(6), 2.2);
  const done = chars >= COMMAND.length;
  const width = WAVE.width / SLOTS;
  return (
    <Group>
      <TitleBand title="zsh" right="no video track" />
      <Group x={28} y={74}>
        <Text style={mono(21, P.main, 700)}>$</Text>
        <Typed x={30} text={COMMAND} n={chars} style={mono(21, P.second)} caret={!done || blink(frame, 20, 10)} />
        <Text y={44} opacity={rise(frame, BAR - frames(4))} style={mono(18, P.grey)}>{`  mix   ${(DURATION / FPS).toFixed(1)} s · 48 kHz · stereo · AAC`}</Text>
        <Text y={74} opacity={rise(frame, BAR + frames(4))} style={mono(18, P.grey)}>  frames rendered   0</Text>
        <Text y={104} opacity={rise(frame, BAR + frames(12))} style={mono(18, P.main, 700)}>  wrote delta-0.12.0.m4a</Text>
      </Group>
      <Group x={STAGE.width - 28 - 3 * 128} y={196}>
        {FORMATS.map(([name, codec], i) => (
          <Group key={name} x={i * 128} opacity={rise(frame, frames(14 + i * 6))}>
            <Rect width={116} height={60} fill={i === 0 ? P.main : P.raised} />
            <Text x={58} y={20} anchorX={0.5} anchorY={0.5} style={mono(20, i === 0 ? P.ground : P.second, 700)}>{name}</Text>
            <Text x={58} y={44} anchorX={0.5} anchorY={0.5} style={mono(14, i === 0 ? P.ground : P.dim)}>{codec}</Text>
          </Group>
        ))}
      </Group>
      <FilmWave frame={frame} width={width} />
    </Group>
  );
}

/** The whole film's levels, played up to now. */
function FilmWave({ frame, width }: { frame: number; width: number }) {
  const P = useP();
  // This scene starts at the film's frame FROM; the slab's clock is the scene's.
  const film = FROM + frame;
  const played = film / SLOT;
  return (
    <Group x={WAVE.x} y={WAVE.y}>
      {LEVELS.map((level, i) => {
        const height = Math.max(3, level * WAVE.height * rise(frame, frames(i * 0.08), frames(10)));
        return <Rect key={i} x={i * width} y={WAVE.height / 2 - height / 2} width={Math.max(1, width - 1.5)} height={height} fill={i <= played ? P.main : P.line} />;
      })}
      <Rect x={played * width} y={-14} width={2} height={WAVE.height + 28} fill={P.second} />
      <Text y={WAVE.height + 26} style={mono(15, P.dim)}>0:00</Text>
      <Text x={WAVE.width} y={WAVE.height + 26} anchorX={1} style={mono(15, P.dim)}>1:00</Text>
      <Text x={WAVE.width / 2} y={WAVE.height + 26} anchorX={0.5} style={mono(15, P.grey)}>{`score.events · ${score.events.length} sounds`}</Text>
    </Group>
  );
}
