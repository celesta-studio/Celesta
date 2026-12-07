import { num, select } from './property-tables';
import type { BackfaceVisibility, BlendMode } from './scene';

export const BLEND_MODES = [
  'normal', 'multiply', 'screen', 'overlay', 'add', 'difference',
  'darken', 'lighten', 'colorDodge', 'colorBurn', 'hardLight', 'softLight', 'exclusion',
  'hue', 'saturation', 'color', 'luminosity',
] satisfies readonly BlendMode[];

export const BACKFACE_VISIBILITIES = ['visible', 'hidden'] satisfies readonly BackfaceVisibility[];
export const MAX_EFFECT_RADIUS = 64;

export const layerPropertyGroups = {
  Effects: {
    blur: num(0, { min: 0, max: MAX_EFFECT_RADIUS, unit: 'px' }),
    blendMode: select(BLEND_MODES, 'normal'),
  },
  'Advanced Transform': {
    originX: num(0, { unit: 'px' }),
    originY: num(0, { unit: 'px' }),
    skewX: num(0, { unit: '°' }),
    skewY: num(0, { unit: '°' }),
    rotationX: num(0, { unit: '°' }),
    rotationY: num(0, { unit: '°' }),
    perspective: num(0, { min: 0, unit: 'px' }),
    backfaceVisibility: select(BACKFACE_VISIBILITIES, 'visible'),
  },
};
