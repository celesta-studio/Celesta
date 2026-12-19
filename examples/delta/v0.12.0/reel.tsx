import type { ComponentType } from 'react';
import { Group, Rect, Scenes, Subtitles, Text, defineScenes, interpolate, useCurrentFrame } from '@celesta.studio/react';
import { ScoreAudio } from '@celesta-plugin/score';
import { FONT, solid } from '../components/theme';
import { CAPTIONS, CAPTION_LANGUAGES } from './captions';
import { Cast } from './cast';
import { CHAPTERS } from './chapters';
import { LANDSCAPE, LayoutContext, useLayout } from './layout';
import type { Layout } from './layout';
import { MoreFront } from './more';
import { OpenBack, OpenFront } from './open';
import { OutroBack, OutroFront } from './outro';
import { NameBack, PageBack, PageFront, number } from './page';
import { score } from './score';
import { Field, GROUND, SCENE_FIELDS, colorsOf } from './theme';
import { DURATION, FEATURE_COUNT, SCENE_LIST, frames } from './timeline';

// The release in one 3D space. Every scene is two layers, and the space
// (cast.tsx) is drawn between them: the back is the dark and the scene's
// name, the front is what is read. Both lists are played by <Scenes>, so
// each scene's two halves sit in their own <Sequence>s and error
// boundaries; the next scene's hue crosses the frame on each cut.

type Half = { Back: ComponentType; Front: ComponentType };

const PAGES: readonly Half[] = CHAPTERS.map((chapter, index) => ({
  Back: () => <PageBack index={index} />,
  Front: () => <PageFront chapter={chapter} index={index} />,
}));
const halfOf = (i: number, id: string): Half =>
  i === 0 ? { Back: OpenBack, Front: OpenFront }
    : i <= FEATURE_COUNT ? PAGES[i - 1]
      : id === 'more' ? { Back: () => <NameBack name="MORE" />, Front: MoreFront }
        : { Back: OutroBack, Front: OutroFront };

/** A scene under its hue's palette. */
const onField = (Scene: ComponentType, index: number): ComponentType => function Scene_() {
  return <Field name={SCENE_FIELDS[index]}><Scene /></Field>;
};

const listOf = (side: keyof Half) => defineScenes(SCENE_LIST.scenes.map(({ id, name, desc, durationInFrames }, i) => ({
  id, name, desc, durationInFrames, Scene: onField(halfOf(i, id)[side], i),
})));
const BACK = listOf('Back');
const FRONT = listOf('Front');

/** The end card: the poster. */
export const POSTER_AT = DURATION - 1;

export function Reel({ layout = LANDSCAPE }: { layout?: Layout }) {
  return (
    <LayoutContext.Provider value={layout}>
      <Rect width={layout.width} height={layout.height} fill={GROUND} />
      <Scenes scenes={BACK} />
      <Cast />
      <Scenes scenes={FRONT} />
      <Stinger />
    </LayoutContext.Provider>
  );
}

const STING = frames(6);

/** The next scene's hue crossing the frame, covering it on the cut, with the scene's number a step darker. */
function Stinger() {
  const frame = useCurrentFrame();
  const { width, height, portrait } = useLayout();
  // Not into the first feature (the camera moves there) nor into the outro (its hit lands on a hard cut).
  const cut = SCENE_LIST.scenes.find((scene) => scene.index > 1 && scene.id !== 'outro' && Math.abs(frame - scene.from) <= STING);
  if (!cut) return null;
  const band = width * 1.3;
  const x = interpolate(frame - cut.from, [-STING, STING], [width + 40, -band - 40]);
  const label = cut.index <= FEATURE_COUNT ? number(cut.index - 1) : '+';
  const colors = colorsOf(SCENE_FIELDS[cut.index]);
  return (
    <Group x={x}>
      <Rect x={-36} width={36} height={height} fill={colors.ground} />
      <Rect width={band} height={height} fill={colors.main} />
      <Text x={band / 2} y={height / 2} anchorX={0.5} anchorY={0.5} style={{ fontFamily: FONT.display, fontSize: portrait ? 620 : 760, fill: solid(colors.shade) }}>{label}</Text>
    </Group>
  );
}

/** The subtitles: one <Subtitles> a language. */
export function Captions() {
  return <>{CAPTION_LANGUAGES.map((lang) => <Subtitles key={lang} lang={lang} cues={CAPTIONS[lang]} />)}</>;
}

/** The score: synthesized by the score plugin in prepare(), played from its file. */
export function Sound() {
  return <ScoreAudio score={score} />;
}
