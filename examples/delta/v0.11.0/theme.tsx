import { createContext, useContext } from 'react';
import type { ReactNode } from 'react';
import { Theme, alpha, definePalettes, mix } from '@celesta.studio/react';
import { C, FONT } from '../components/theme';

// 0.11.0's look: every scene is one flat field of color with ink type on
// it, and what the scene shows sits on an ink slab. The colors are role
// palettes (new in 0.11.0), one a hue: `ground` is the slab, `main` the
// field, `second` the type on the slab, and the rest are blends of them.
const HUES = {
  orange: '#FF5A1F',
  lime: '#C8F03C',
  blue: '#6C8CFF',
  yellow: '#FFD21F',
  pink: '#FF74B4',
  teal: '#2ED6B0',
} as const;
export type FieldName = keyof typeof HUES;

const DERIVED = {
  panel: mix('ground', 'second', 0.03),
  raised: mix('ground', 'second', 0.06),
  line: mix('ground', 'second', 0.13),
  dim: mix('ground', 'second', 0.58),
  grey: mix('ground', 'second', 0.7),
  tint: alpha('main', 0.16),
  /** The field, a step darker: the number that crosses with a cut. */
  shade: mix('main', 'ground', 0.24),
  /** Quieter type on the field. */
  soft: mix('main', 'ground', 0.78),
} as const;

export const FIELDS = definePalettes(
  Object.fromEntries(Object.entries(HUES).map(([name, hue]) => [name, { ground: C.ink, main: hue, second: C.paper, accent: C.amber }])),
  { derived: DERIVED },
);

/** What PALETTES recolors its card with: three palettes of the same roles. */
export const PALETTES = definePalettes({
  ink: { ground: C.ink, main: C.orange, second: C.paper, accent: C.amber },
  paper: { ground: '#EFECE4', main: '#D4480F', second: '#17191E', accent: '#1F6FEB' },
  night: { ground: '#0B1026', main: '#7CE0C3', second: '#E6ECFF', accent: '#FF7AB6' },
}, { derived: DERIVED });

/** Each scene's field, by scene index: the open, the ten features, MORE, the outro. */
export const SCENE_FIELDS: readonly FieldName[] = [
  'orange',
  'orange', 'lime', 'blue', 'yellow', 'pink', 'teal', 'orange', 'blue', 'lime', 'pink',
  'yellow', 'orange',
];

export type Colors = Record<'ground' | 'main' | 'second' | 'accent' | keyof typeof DERIVED, string>;
/** A field's colors as hex, for paints that take no theme name. */
export const colorsOf = (name: FieldName) => FIELDS.get(name).colors as Colors;

const FieldContext = createContext<FieldName>('orange');
/** The colors of the field this scene stands on. */
export const useP = () => colorsOf(useContext(FieldContext));

export const DELTA_FONTS = { display: FONT.display, sans: FONT.sans, mono: FONT.mono };

/** A scene's theme: the font stacks and its field's palette. */
export function Field({ name, children }: { name: FieldName; children?: ReactNode }) {
  return (
    <FieldContext.Provider value={name}>
      <Theme fonts={DELTA_FONTS} palette={FIELDS.get(name)} colors={{ green: C.green, red: C.red, blue: C.blue, violet: C.violet, ink: C.ink, paper: C.paper }}>
        {children}
      </Theme>
    </FieldContext.Provider>
  );
}
