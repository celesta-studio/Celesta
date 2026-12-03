import type { ComponentType } from 'react';
import { Group, Rect, Scenes, Subtitles, Text, defineScenes, interpolate, useCurrentFrame } from '@celesta.studio/react';
import { ScoreAudio } from '@celesta-plugin/score';
import { C, FONT, solid } from '../components/theme';
import { CAPTIONS, CAPTION_LANGUAGES } from './captions';
import { CHAPTERS } from './chapters';
import { LANDSCAPE, LayoutContext, useLayout } from './layout';
import type { Layout } from './layout';
import { More } from './more';
import { Open } from './open';
import { Outro } from './outro';
import { Page, number } from './page';
import { score } from './score';
import { Field, SCENE_FIELDS, colorsOf } from './theme';
import { BAR, DURATION, FEATURE_COUNT, SCENE_LIST } from './timeline';

// The release as a film being finished, each scene a field of its own
// color. The open lays the scene list out as rough-cut cards on ink and
// turns them to their colors; each feature's page then starts as its card
// and is cut in on the beat; MORE lands eight lines; the outro is the
// series' line. <Scenes> plays the list, so every scene sits in its own
// <Sequence> and error boundary; the next scene's color crosses the frame
// on each cut.

const PAGES: readonly ComponentType[] = CHAPTERS.map((chapter, index) => function Feature() {
  return <Page chapter={chapter} index={index} />;
});

/** A scene under its field's palette. */
const onField = (Scene: ComponentType, index: number): ComponentType => function Scene_() {
  return <Field name={SCENE_FIELDS[index]}><Scene /></Field>;
};

/** The scene list with what each scene draws. */
export const FILM = defineScenes(SCENE_LIST.scenes.map(({ id, name, desc, durationInFrames }, i) => ({
  id, name, desc, durationInFrames,
  Scene: onField(i === 0 ? Open : i <= FEATURE_COUNT ? PAGES[i - 1] : id === 'more' ? More : Outro, i),
})));

/** The end card: the poster. */
export const POSTER_AT = DURATION - 1;

export function Reel({ layout = LANDSCAPE }: { layout?: Layout }) {
  return (
    <LayoutContext.Provider value={layout}>
      <Scenes scenes={FILM} />
      <Stinger />
    </LayoutContext.Provider>
  );
}

const STING = 6;

/**
 * The next scene's color crossing the frame, covering it on the cut, with
 * the scene's number a step darker: in ink it flashed as it crossed.
 */
function Stinger() {
  const frame = useCurrentFrame();
  const { width, height, portrait } = useLayout();
  const cut = SCENE_LIST.scenes.find((scene) => scene.index > 0 && Math.abs(frame - scene.from) <= STING);
  if (!cut) return null;
  const band = width * 1.3;
  const x = interpolate(frame - cut.from, [-STING, STING], [width + 40, -band - 40]);
  const label = cut.index <= FEATURE_COUNT ? number(cut.index - 1) : cut.id === 'more' ? '+' : 'Δ';
  const size = portrait ? 620 : 760;
  return (
    <Group x={x}>
      <Rect x={-36} width={36} height={height} fill={C.ink} />
      <Rect width={band} height={height} fill={colorsOf(SCENE_FIELDS[cut.index]).main} />
      <Text x={band / 2} y={height / 2} anchorX={0.5} anchorY={0.5} style={{ fontFamily: FONT.display, fontSize: size, fill: solid(colorsOf(SCENE_FIELDS[cut.index]).shade) }}>{label}</Text>
    </Group>
  );
}

/** Every language at once; --subtitles 'delta-0.11.0.{lang}.srt' writes one file each. */
export function Captions() {
  return <>{CAPTION_LANGUAGES.map((lang) => <Subtitles key={lang} lang={lang} cues={CAPTIONS[lang]} />)}</>;
}

/** The score: synthesized by the score plugin in prepare(), played from its file. */
export function Sound() {
  return <ScoreAudio score={score} />;
}

export { BAR };
