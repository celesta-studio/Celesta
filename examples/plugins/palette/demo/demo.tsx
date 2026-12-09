// The palette plugin's demo: a swatch for each color brand.palette names.
// The plugin has hooks only, which run for a project that declares it: this
// folder is that project, and its celesta.config.json takes the plugin from
// ./plugins. Build it there and export from this folder:
//
//   node scripts/plugins/build.mts examples/plugins/palette --out examples/plugins/palette/demo/plugins
//   node scripts/plugins/build.mts plugins/ffmpeg
//   cargo run -p celesta-exporter -- --react examples/plugins/palette/demo/demo.tsx palette.mp4 --plugin-dir examples/plugins/palette/demo/plugins --plugin-dir plugins/dist
import { Fragment } from 'react';
import { Composition, Font, Rect, Text } from '@celesta.studio/react';

import colors from './brand.palette';

const LABEL = { fontFamily: 'Noto Sans JP', fontSize: 22, fill: { type: 'solid', color: colors.text ?? '#ffffff' } } as const;
const SWATCHES = Object.entries(colors).filter(([name]) => name !== 'background' && name !== 'text');

export default function Root() {
  return (
    <Composition width={1280} height={720} fps={30} durationInFrames={90}>
      <Font src="https://fonts.googleapis.com/css2?family=Noto+Sans+JP:wght@400;700" />
      <Rect width={1280} height={720} fill={colors.background ?? '#000000'} />
      <Text x={80} y={36} style={{ ...LABEL, fontSize: 40, fontWeight: 700 }}>@celesta-plugin/palette</Text>
      <Text x={80} y={96} style={LABEL}>brand.palette, imported through the plugin&apos;s bundler hook</Text>
      {SWATCHES.map(([name, color], index) => (
        <Fragment key={name}>
          <Rect x={80 + index * 380} y={200} width={340} height={340} fill={color} />
          <Text x={80 + index * 380} y={560} style={LABEL}>{`${name} ${color}`}</Text>
        </Fragment>
      ))}
    </Composition>
  );
}
