import { Composition, FreezeFrame } from '@celesta.studio/react';
import { FPS, H, W } from './components/theme';
import { Fonts } from './v0.11.0/fonts';
import { Captions, POSTER_AT, Reel, Sound } from './v0.11.0/reel';
import { score } from './v0.11.0/score';
import { DURATION, SCENE_LIST } from './v0.11.0/timeline';

// DELTA 0.11.0 — FINAL: what changed from Celesta v0.10.0 to v0.11.0, in
// sixty seconds. 0.11.0 is about making a film: starting one from a
// terminal, agreeing on a rough cut, keyed motion and text, a palette, a
// score, review comments, checks, and new ways out. So the film is one
// being finished: its own scene list lands as rough-cut cards, the cards
// turn to their scenes' colors, and each feature's page (a field of its
// color, its name as large as the frame takes) starts as its card and is
// cut in on the beat, to a 120 BPM track. It ends on the series' line.
//   cd examples/delta
//   celesta plugin install
//   celesta export --react --loudness streaming ./film-0.11.0.tsx delta-0.11.0.mp4 \
//     --subtitles 'delta-0.11.0.{lang}.srt' --subtitles 'delta-0.11.0.{lang}.vtt'
// shorts-0.11.0.tsx is the same film laid out for 1080×1920.
//
//   v0.11.0/timeline.ts   the grid and the scene list, with each scene's sentence
//   v0.11.0/theme.tsx     a palette for each field of color, and each scene's field
//   v0.11.0/board.tsx     the scene list as cards: <ScenePlaceholder>, or its color
//   v0.11.0/open.tsx      the cards land, the title, the cards turn, the push in
//   v0.11.0/page.tsx      a feature: name, headline, diff, the demo's slab, caption
//   v0.11.0/chapters.tsx, demos/, more.tsx   the ten features and eight lines
//   v0.11.0/outro.tsx     "Every update is a diff.", and the ten features as chips
//   v0.11.0/score.ts      the soundtrack, as data
//
// Made with what is new: the soundtrack is the score plugin's, written in
// score.ts (no audio file); every color is a role of a palette or a blend
// (theme.tsx); the scene list carries each scene's sentence and the cards
// are the rough cut's own; the moves are keyframes() with drift, whip and
// the easing factories; the names and headlines are <TextReveal unit>;
// <Scenes> plays it, a boundary around each scene.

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
