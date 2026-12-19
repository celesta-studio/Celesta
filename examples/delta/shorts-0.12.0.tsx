import { Composition, Group } from '@celesta.studio/react';
import { DebugOverlay } from '@celesta.studio/debug';
import { Fonts } from './v0.12.0/fonts';
import { PORTRAIT, SCALE } from './v0.12.0/layout';
import { Captions, Reel, Sound } from './v0.12.0/reel';
import { score } from './v0.12.0/score';
import { DURATION, FPS, SCENE_LIST } from './v0.12.0/timeline';

// DELTA 0.12.0 for YouTube Shorts: film-0.12.0.tsx laid out at 1080×1920
// and drawn at 2160×3840, on the same score, the same cuts and the same 3D
// space at 60 fps. The camera has a 9:16 placement for every scene
// (v0.12.0/cast.tsx), a page stacks its name, headline, slab and sentence,
// and everything meant to be read is inside the 'vertical-social' safe
// area. The guides show that area in the preview and in PNGs exported with
// --debug-guides.
//   celesta export --react --loudness streaming --preset 'YouTube Shorts' ./shorts-0.12.0.tsx delta-0.12.0-shorts.mp4

/** prepare(): synthesize the score to .celesta/score/<hash>.wav. */
export async function prepare() {
  await score.prepare();
}

export default function Root() {
  return (
    <Composition width={PORTRAIT.width * SCALE} height={PORTRAIT.height * SCALE} fps={FPS} durationInFrames={DURATION}
      lang="ja-JP" fontFallback="loaded" chapters={SCENE_LIST}>
      <Fonts />
      <Group scale={SCALE}><Reel layout={PORTRAIT} /></Group>
      <Captions />
      <Sound />
      <DebugOverlay safeArea="vertical-social" />
    </Composition>
  );
}
