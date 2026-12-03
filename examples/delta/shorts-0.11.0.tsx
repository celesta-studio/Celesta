import { Composition } from '@celesta.studio/react';
import { DebugOverlay } from '@celesta.studio/debug';
import { FPS } from './components/theme';
import { Fonts } from './v0.11.0/fonts';
import { PORTRAIT } from './v0.11.0/layout';
import { Captions, Reel, Sound } from './v0.11.0/reel';
import { score } from './v0.11.0/score';
import { DURATION, SCENE_LIST } from './v0.11.0/timeline';

// DELTA 0.11.0 for YouTube Shorts: film-0.11.0.tsx at 1080×1920, on the
// same score and the same cuts. Each scene is laid out again for 9:16
// (v0.11.0/layout.ts): the board's cards are portrait, a page stacks its
// name, headline, slab and sentence, and everything meant to be read is
// inside the 'vertical-social' safe area. The guides show that area in the
// preview and in PNGs exported with --debug-guides.
//   celesta export --react --loudness streaming --preset 'YouTube Shorts' ./shorts-0.11.0.tsx delta-0.11.0-shorts.mp4

/** prepare(): synthesize the score to .celesta/score/<hash>.wav. */
export async function prepare() {
  await score.prepare();
}

export default function Root() {
  return (
    <Composition width={PORTRAIT.width} height={PORTRAIT.height} fps={FPS} durationInFrames={DURATION}
      lang="ja-JP" fontFallback="loaded" chapters={SCENE_LIST}>
      <Fonts />
      <Reel layout={PORTRAIT} />
      <Captions />
      <Sound />
      <DebugOverlay safeArea="vertical-social" />
    </Composition>
  );
}
