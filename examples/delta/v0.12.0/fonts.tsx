import { Assets, Font } from '@celesta.studio/react';

/** The film's fonts. It draws no Japanese, so Noto Sans JP loads with the credit's four characters only. */
export const JA_GLYPHS = 'まおー三丁目の魔界';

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
