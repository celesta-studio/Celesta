import { Easings, Group, Rect, Text, interpolate, keyframes, useCurrentFrame } from '@celesta.studio/react';
import { TextReveal } from '@celesta.studio/text';
import { Delta } from '../components/Delta';
import { FONT, solid } from '../components/theme';
import { BoardCards, boardFor, cardAt } from './board';
import { useLayout } from './layout';
import { useP } from './theme';
import { COMMITS, FPS, OPEN, OPEN_LENGTH, PULLS, SCENE_COUNT, step } from './timeline';

// Four bars, on ink. The film's own scene list lands as rough-cut cards,
// one a sixteenth; the title comes in over them; the cards turn final, one
// a sixteenth, each to its scene's color; and the camera goes into the
// first feature's card until its color is the frame.

const mono = (size: number, color: string, weight = 400) =>
  ({ fontFamily: FONT.mono, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;
const clamp = { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' } as const;

export function Open() {
  const frame = useCurrentFrame();
  const layout = useLayout();
  const P = useP();
  const board = boardFor(layout);
  const left = layout.portrait ? layout.safe.left : board.x;
  const top = layout.portrait ? layout.safe.top + 16 : 56;
  const right = layout.portrait ? layout.width - layout.safe.right : layout.width - board.x;
  const size = layout.portrait ? 190 : 250;
  const final = Array.from({ length: SCENE_COUNT }, (_, i) => frame >= OPEN.final + step(i)).filter(Boolean).length;

  // The push: from the whole board onto card 1 (the first feature), until it fills the frame.
  const target = cardAt(board, 1);
  const push = keyframes(frame, [
    { frame: OPEN.title, value: { p: 0, creep: 1 }, drift: { creep: { log: 0.012 } } },
    { frame: OPEN.push, value: { p: 0, creep: 1 } },
    { frame: OPEN_LENGTH - 2, value: { p: 1, creep: 1 }, easing: Easings.easeInOutCubic },
  ], { fps: FPS });
  const zoom = push.creep * Math.exp(Math.log(1 / board.k) * push.p);
  const focus = {
    x: layout.width / 2 + (target.x + board.card.width / 2 - layout.width / 2) * push.p,
    y: layout.height / 2 + (target.y + board.card.height / 2 - layout.height / 2) * push.p,
  };
  const head = interpolate(frame, [OPEN.push, OPEN.push + 10], [1, 0], clamp);
  // The other cards leave as the camera closes in, so they do not flash across the frame.
  const others = interpolate(frame, [OPEN.push + 4, OPEN.push + 20], [1, 0], clamp);

  return (
    <Group>
      <Rect width={layout.width} height={layout.height} fill={P.ground} />
      <Group x={layout.width / 2 - focus.x * zoom} y={layout.height / 2 - focus.y * zoom} scale={zoom}>
        <BoardCards board={board} layout={layout} state={(i) => ({
          shown: interpolate(frame, [OPEN.cards + step(i), OPEN.cards + step(i) + 8], [0, 1], { ...clamp, easing: Easings.easeOutCubic }),
          final: interpolate(frame, [OPEN.final + step(i), OPEN.final + step(i) + 8], [0, 1], clamp),
          opacity: i === 1 ? 1 : others,
          bare: i === 1 && frame >= OPEN.push + 10,
        })} />
        <Group opacity={head}>
          <Group x={left} y={top}>
            <Delta x={14} y={12} size={28} fill={P.main} />
            <Text x={44} y={0} style={mono(22, P.grey, 700)}>
              {frame < OPEN.final ? `rough cut · ${SCENE_COUNT} scenes · 60 s` : `${final} / ${SCENE_COUNT} final`}
            </Text>
          </Group>
          {frame >= OPEN.title ? (
            <>
              <TextReveal x={left} y={top + 30} unit="grapheme" from={OPEN.title} stagger={1} durationInFrames={14}
                style={{ fontFamily: FONT.display, fontSize: size, fill: solid(P.second) }}>DELTA 0.11.0</TextReveal>
              <TextReveal x={layout.portrait ? left : right} align={layout.portrait ? 0 : 1} y={top + 30 + (layout.portrait ? size * 0.86 : 0)}
                unit="grapheme" from={OPEN.title + 12} stagger={2} durationInFrames={14}
                style={{ fontFamily: FONT.display, fontSize: size, fill: solid(P.main) }}>FINAL</TextReveal>
              <Text x={left} y={board.y - 44} opacity={interpolate(frame, [OPEN.title + 20, OPEN.title + 32], [0, 1], clamp)} style={mono(layout.portrait ? 19 : 22, P.grey)}>
                {`v0.10.0 → v0.11.0 · ${PULLS} pull requests · ${COMMITS} commits`}
              </Text>
            </>
          ) : null}
        </Group>
      </Group>
    </Group>
  );
}
