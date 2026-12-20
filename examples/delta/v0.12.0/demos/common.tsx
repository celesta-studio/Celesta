import { Easings, Group, Rect, Text, interpolate, useTextMetrics } from '@celesta.studio/react';
import { FONT, solid } from '../../components/theme';
import { STAGE } from '../layout';
import { useP } from '../theme';
import { frames } from '../timeline';

// What the demos share: text styles, an eased rise, typed text, a title band.

export interface DemoProps {
  /** Chapter frame: 0 on the scene's downbeat. */
  frame: number;
}

export const mono = (size: number, color: string, weight = 400) =>
  ({ fontFamily: FONT.mono, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;
export const sans = (size: number, color: string, weight = 500) =>
  ({ fontFamily: FONT.sans, fontSize: size, fontWeight: weight, fill: solid(color) }) as const;
export const display = (size: number, color: string) =>
  ({ fontFamily: FONT.display, fontSize: size, fill: solid(color) }) as const;

export const clamp = { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' } as const;

/** 0 → 1 over `duration` frames from `start`, eased out. */
export const rise = (f: number, start: number, duration = frames(8)) =>
  interpolate(f, [start, start + duration], [0, 1], { easing: Easings.easeOutCubic, ...clamp });

/** How many characters are typed by `frame`, from `start` at `rate` characters a frame of the series' 30 fps. */
export const typed = (frame: number, start: number, rate: number) => (frame - start) * rate / frames(1);

/** A caret blinking on a cycle of `period` frames of the series' 30 fps, on for the first `on`. */
export const blink = (frame: number, period = 20, on = 12) => frame % frames(period) < frames(on);

/** Typed text: the first `n` characters, with a block caret while `caret`. */
export function Typed({ x = 0, y = 0, text, n, style, caret = true }: {
  x?: number; y?: number; text: string; n: number; style: ReturnType<typeof mono>; caret?: boolean;
}) {
  const P = useP();
  const shown = text.slice(0, Math.max(0, Math.min(text.length, Math.floor(n))));
  const advance = 0.6 * style.fontSize;
  // The caret covers a capital, baseline to cap height, and a tenth of an em either way.
  const { ascent, capHeight } = useTextMetrics('M', style);
  const cap = capHeight || 0.73 * style.fontSize;
  const pad = 0.1 * style.fontSize;
  return (
    <Group x={x} y={y}>
      {shown ? <Text y={ascent} anchorY="baseline" style={style}>{shown}</Text> : null}
      {caret ? <Rect x={shown.length * advance + 2} y={ascent - cap - pad} width={advance * 0.9} height={cap + 2 * pad} fill={P.main} /> : null}
    </Group>
  );
}

/** A window's title band across the top of the stage. */
export function TitleBand({ title, right, width = STAGE.width }: { title: string; right?: string; width?: number }) {
  const P = useP();
  return (
    <Group>
      <Rect width={width} height={44} fill={P.raised} />
      <Rect y={44} width={width} height={1} fill={P.line} />
      <Text x={22} y={22} anchorY={0.5} style={mono(17, P.grey)}>{title}</Text>
      {right ? <Text x={width - 22} y={22} anchorX={1} anchorY={0.5} style={mono(17, P.dim)}>{right}</Text> : null}
    </Group>
  );
}

/** The stage's ground. */
export function Ground() {
  const P = useP();
  return <Rect width={STAGE.width} height={STAGE.height} fill={P.panel} />;
}
