import { Assets, Font } from '@celesta.studio/react';
import { japaneseText } from '../components/theme';
import { TEXT_PHRASE } from './demos/TextDemo';

/** The characters Noto Sans JP is loaded with: TEXT REVEAL's phrase is the only Japanese the film draws. */
export const JA_GLYPHS = [...new Set(japaneseText([TEXT_PHRASE]))].join('');

/** The film's fonts. */
export function Fonts() {
  return (
    <Assets>
      <Font google="Bebas Neue" />
      <Font google="Space Grotesk" weights={[400, 500, 700]} />
      <Font google="JetBrains Mono" weights={[400, 700]} />
      <Font google="Noto Sans JP" weights={[500, 700]} text={JA_GLYPHS} />
    </Assets>
  );
}
