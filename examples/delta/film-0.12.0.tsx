import { Composition, FreezeFrame } from '@celesta.studio/react';
import { FPS, H, W } from './components/theme';
import { Fonts } from './v0.12.0/fonts';
import { Captions, POSTER_AT, Reel, Sound } from './v0.12.0/reel';
import { score } from './v0.12.0/score';
import { DURATION, SCENE_LIST } from './v0.12.0/timeline';

// DELTA 0.12.0 — DEPTH: what changed from Celesta v0.11.0 to v0.12.0, in
// sixty seconds. 0.12.0's largest change is <Scene3D>: 3D layers that
// share one space, one camera and one set of lights. So the film is set in
// one: a VRM avatar stands in a space that runs the whole sixty seconds,
// between each scene's name (behind her, in the scene's hue) and its page
// (in front of her). The camera has an angle for every scene, a light of
// the scene's hue comes from behind her, and in the outro two more members
// stand beside her and the three shadow each other.
//   cd examples/delta
//   celesta plugin install
//   python3 vrm0-to-vrm1.py <RadDollV3 .vrm> v0.12.0/assets/RadDollV3.vrm   (see README.md)
//   celesta export --react --loudness streaming ./film-0.12.0.tsx delta-0.12.0.mp4 \
//     --subtitles 'delta-0.12.0.{lang}.srt' --subtitles 'delta-0.12.0.{lang}.vtt'
//   celesta export --react --loudness streaming ./film-0.12.0.tsx delta-0.12.0.m4a   (the mix alone, new in 0.12.0)
// shorts-0.12.0.tsx is the same film laid out for 1080×1920.
//
//   v0.12.0/timeline.ts   the grid and the scene list
//   v0.12.0/theme.tsx     the dark, and a palette for each hue
//   v0.12.0/cast.tsx      the space: the camera, the lights, the avatar and her bone tracks
//   v0.12.0/open.tsx      thirty metres out, the name, the ten features, the move in
//   v0.12.0/page.tsx      a feature: its name behind her; headline, slab and sentence in front
//   v0.12.0/chapters.tsx, demos/, more.tsx   the ten features and eight lines
//   v0.12.0/outro.tsx     the version behind the three, "Every update is a diff." in front
//   v0.12.0/score.ts      the soundtrack, as data
//
// The avatar is RadDoll V3 by まおー (@三丁目の魔界, https://booth.pm/ja/items/3741802).
// Its terms do not allow redistribution, so it is not in the repository.

/** prepare(): synthesize the score to .celesta/score/<hash>.wav. */
export async function prepare() {
  await score.prepare();
}

export default function Root() {
  return (
    <>
      <Composition id="film" width={W} height={H} fps={FPS} durationInFrames={DURATION}
        lang="ja-JP" fontFallback="loaded" chapters={SCENE_LIST}>
        <Fonts />
        <Reel />
        <Captions />
        <Sound />
      </Composition>
      {/* The end card: the film's last frame. */}
      <Composition id="poster" width={W} height={H} fps={FPS} durationInFrames={1} lang="ja-JP" fontFallback="loaded">
        <Fonts />
        <FreezeFrame frame={POSTER_AT}><Reel /></FreezeFrame>
      </Composition>
    </>
  );
}
