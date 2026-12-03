import { Group, Rect, ScenePlaceholder, Text } from '@celesta.studio/react';
import { C, FONT, solid } from '../components/theme';
import type { Layout } from './layout';
import { SCENE_FIELDS, colorsOf } from './theme';
import { SCENE_COUNT, SCENE_LIST } from './timeline';

// The film's scene list as a board of cards: five across, three down. A
// rough card is the real <ScenePlaceholder> of that scene, at the board's
// scale; a final card is the scene's field, with its number and name. The
// open lands them and turns them over.

const COLS = 5;

export interface Board { k: number; card: { width: number; height: number }; gap: number; x: number; y: number }

/** The board for a canvas: the cards keep the canvas's own shape. */
export function boardFor(layout: Layout): Board {
  const k = layout.portrait ? 0.145 : 0.17;
  const gap = layout.portrait ? 16 : 24;
  const card = { width: layout.width * k, height: layout.height * k };
  const width = COLS * card.width + (COLS - 1) * gap;
  return { k, card, gap, x: layout.portrait ? layout.safe.left : (layout.width - width) / 2, y: layout.portrait ? 640 : 400 };
}

/** Card `i`'s top-left corner on the canvas. */
export function cardAt(board: Board, i: number) {
  return {
    x: board.x + (i % COLS) * (board.card.width + board.gap),
    y: board.y + Math.floor(i / COLS) * (board.card.height + board.gap),
  };
}

export interface CardState {
  /** 0 → 1 as the card lands. */
  shown: number;
  /** 0 → 1 as it turns from rough to final. */
  final: number;
  /** 1 → 0: faded back. */
  opacity?: number;
  /** Without its number and name: the field alone. */
  bare?: boolean;
}

function FinalFace({ board, index, bare }: { board: Board; index: number; bare: boolean }) {
  const { width, height } = board.card;
  const scene = SCENE_LIST.scenes[index];
  const size = Math.min(height * 0.3, width * 0.19);
  return (
    <Group>
      <Rect width={width} height={height} fill={colorsOf(SCENE_FIELDS[index]).main} />
      {bare ? null : (
        <>
          <Text x={12} y={10} style={{ fontFamily: FONT.mono, fontSize: 15, fontWeight: 700, fill: solid(C.ink) }}>
            {String(index + 1).padStart(2, '0')}
          </Text>
          <Text x={12} y={height - 14} anchorY={1} maxWidth={width - 20}
            style={{ fontFamily: FONT.display, fontSize: size, lineHeight: Math.round(size * 0.95), fill: solid(C.ink) }}>
            {scene.name}
          </Text>
        </>
      )}
    </Group>
  );
}

export function BoardCards({ board, layout, state }: { board: Board; layout: Layout; state: (index: number) => CardState }) {
  return (
    <Group>
      {Array.from({ length: SCENE_COUNT }, (_, i) => {
        const { shown, final, opacity = 1, bare = false } = state(i);
        if (shown <= 0 || opacity <= 0) return null;
        const at = cardAt(board, i);
        const scene = SCENE_LIST.scenes[i];
        const { width, height } = board.card;
        // Turned over about its vertical middle: the rough face closes, the final one opens.
        const face = final < 0.5 ? 1 - final * 2 : final * 2 - 1;
        const grow = 1 + 0.12 * (1 - shown);
        return (
          <Group key={scene.id} x={at.x + width / 2} y={at.y + height / 2} opacity={Math.min(1, shown * 1.5) * opacity} scale={grow}>
            <Group x={-width / 2 * face} y={-height / 2} scaleX={Math.max(0.001, face)}>
              {final < 0.5 ? (
                <Group scale={board.k} clip={{ width: layout.width, height: layout.height }}>
                  <ScenePlaceholder name={scene.name} desc={scene.desc} index={i} count={SCENE_COUNT} durationInFrames={scene.durationInFrames} />
                </Group>
              ) : <FinalFace board={board} index={i} bare={bare} />}
            </Group>
          </Group>
        );
      })}
    </Group>
  );
}
