import { createContext, useContext } from 'react';
import type { ReactNode } from 'react';
import { Theme, alpha, definePalettes, mix } from '@celesta.studio/react';
import { C, FONT } from '../components/theme';

// 0.12.0's look: the dark, with one hue a scene. The hue is the scene's
// name, set as large as the frame takes behind the avatar, and the light
// that comes from behind her. Each hue is a role palette: `ground` is the
// dark, `main` the hue, `second` the type on the dark.
const HUES = {
  orange: '#FF5A1F',
  lime: '#C8F03C',
  blue: '#6C8CFF',
  yellow: '#FFD21F',
  pink: '#FF74B4',
  teal: '#2ED6B0',
} as const;
export type FieldName = keyof typeof HUES;

export const GROUND = '#08090B';

const DERIVED = {
  panel: mix('ground', 'second', 0.04),
  raised: mix('ground', 'second', 0.08),
  line: mix('ground', 'second', 0.15),
  dim: mix('ground', 'second', 0.68),
  grey: mix('ground', 'second', 0.8),
  tint: alpha('main', 0.16),
  /** The hue, a step darker: the number that crosses with a cut. */
  shade: mix('main', 'ground', 0.3),
  /** The hue, quieter. */
  soft: mix('main', 'ground', 0.55),
} as const;

export const FIELDS = definePalettes(
  Object.fromEntries(Object.entries(HUES).map(([name, hue]) => [name, { ground: GROUND, main: hue, second: C.paper, accent: C.amber }])),
  { derived: DERIVED },
);

/** Each scene's hue, by scene index: the open, the ten features, MORE, the outro. */
export const SCENE_FIELDS: readonly FieldName[] = [
  'orange',
  'orange', 'yellow', 'pink', 'blue', 'lime', 'teal', 'orange', 'blue', 'yellow', 'pink',
  'lime', 'orange',
];

export type Colors = Record<'ground' | 'main' | 'second' | 'accent' | keyof typeof DERIVED, string>;
/** A hue's colors as hex, for paints that take no theme name. */
export const colorsOf = (name: FieldName) => FIELDS.get(name).colors as Colors;

const FieldContext = createContext<FieldName>('orange');
/** The colors of the hue this scene is lit with. */
export const useP = () => colorsOf(useContext(FieldContext));

export const DELTA_FONTS = { display: FONT.display, sans: FONT.sans, mono: FONT.mono };

/** A scene's theme: the font stacks and its hue's palette. */
export function Field({ name, children }: { name: FieldName; children?: ReactNode }) {
  return (
    <FieldContext.Provider value={name}>
      <Theme fonts={DELTA_FONTS} palette={FIELDS.get(name)} colors={{ green: C.green, red: C.red, blue: C.blue, violet: C.violet, ink: C.ink, paper: C.paper }}>
        {children}
      </Theme>
    </FieldContext.Provider>
  );
}
