import { createContext, useContext } from 'react';
import { safeAreaInsets } from '@celesta.studio/layout';
import { H, W } from '../components/theme';

// The canvas the film is laid out for: 16:9, or the short's 9:16. The
// short keeps what is meant to be read inside the platforms' safe area
// ('vertical-social'); pictures and the ground fill the frame.
export interface Layout {
  width: number;
  height: number;
  portrait: boolean;
  safe: { top: number; right: number; bottom: number; left: number };
}

export const LANDSCAPE: Layout = { width: W, height: H, portrait: false, safe: { top: 0, right: 0, bottom: 0, left: 0 } };

export const SHORT = { width: 1080, height: 1920 } as const;
export const PORTRAIT: Layout = { ...SHORT, portrait: true, safe: safeAreaInsets('vertical-social', SHORT.width, SHORT.height) };

/**
 * The film is laid out on these canvases and drawn at twice their size:
 * 3840×2160 (4K UHD), and 2160×3840 for the short.
 */
export const SCALE = 2;

export const LayoutContext = createContext<Layout>(LANDSCAPE);
export const useLayout = () => useContext(LayoutContext);

/** The stage every demo draws into, in its own coordinates. */
export const STAGE = { width: 1110, height: 560 } as const;
