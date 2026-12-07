# Multi-scene films, rough cuts, chapters, and transitions

Structuring multi-scene videos with `@celesta.studio/react` (`defineScenes`, `Scenes`, `useScene`, `ScenePlaceholder`, `SceneBoundary`, `listChapters`, `Series`) and `@celesta.studio/transitions` (`TransitionSeries`, `Transition`, `defineTransition`).

## Contents

- [Choose a scene container](#choose-a-scene-container)
- [defineScenes, Scenes, and useScene](#definescenes-scenes-and-usescene)
- [Rough-cut storyboarding](#rough-cut-storyboarding)
- [Chapters and SceneBoundary](#chapters-and-sceneboundary)
- [Series and computeSeries](#series-and-computeseries)
- [TransitionSeries and built-in transitions](#transitionseries-and-built-in-transitions)
- [Custom transitions (defineTransition)](#custom-transitions-definetransition)
- [Element-level Transition](#element-level-transition)

## Choose a scene container

| Need | Use |
| --- | --- |
| Multi-scene film with named chapters, rough-cut cards, and HUD awareness | `defineScenes` + `<Scenes>` + `<Composition chapters={SCENES}>` |
| Back-to-back scenes joined by crossfades, wipes, slides, blurs, or custom shaders | `<TransitionSeries>` + `computeTransitionSeries` |
| Simple back-to-back `<Sequence>` blocks without chapter metadata | `<Series>` + `computeSeries` |

## defineScenes, Scenes, and useScene

```tsx
import { Composition, Scenes, defineScenes, useScene } from '@celesta.studio/react';

const SCENES = defineScenes([
  { id: 'intro', name: 'COLD OPEN', durationInFrames: 90, Scene: Intro },
  { id: 'demo',  name: 'LIVE DEMO', durationInFrames: 240, Scene: Demo },
]);

function ChapterHud() {
  const cur = useScene(SCENES); // inside <Scenes>, call useScene() with no args
  if (!cur) return null;
  return <Text x={60} y={60} fontSize={28} color="#ffffff">{`${cur.name} (${Math.round(cur.progress * 100)}%)`}</Text>;
}

export default function Film() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={SCENES.durationInFrames} chapters={SCENES}>
      <Scenes scenes={SCENES} />
      <ChapterHud />
    </Composition>
  );
}
```

- `defineScenes(entries)` accepts `{ id, name?, durationInFrames, offset?, Scene?, desc?, status? }[]` (unique `id`s; negative `offset` overlaps, positive leaves a gap) and returns `{ scenes, durationInFrames }`.
- `useScene(list?, { clock?: 'root' })` (or `sceneAt(list, frame)`) returns `{ scene, index, id, name, from, durationInFrames, frame, progress, previous, next, scenes, totalDurationInFrames }` or `null`. Pass `{ clock: 'root' }` when reading a root chapter list from inside an unrelated `<Sequence>`.

## Rough-cut storyboarding

Before coding scene visuals, agree on pacing with `status: 'rough'` and a one-sentence `desc`:

```tsx
const SCENES = defineScenes([
  { id: 'title', name: 'Title', durationInFrames: 60, Scene: Title },
  { id: 'flow',  name: 'Architecture', durationInFrames: 150, status: 'rough', desc: 'Diagram animates left to right.' },
]);
```

- `<Scenes>` renders rough entries (or entries omitting `Scene`) as storyboard cards showing scene title, `desc`, index, duration, and progress bar (`<ScenePlaceholder>` renders the same card manually inside `<TransitionSeries>`).
- Pass `chapters={SCENES}` on `<Composition>` so `inspect` reports rough counts and video export emits `rough_scenes` in `codedWarnings`. Passing `--final` (MCP: `final: true`) fails the export if any rough scene remains.

## Chapters and SceneBoundary

- **`<Composition chapters={source}>`**: Accepts a `defineScenes` object, `planDialogue().scenes`, or `{ id, name?, from, durationInFrames, desc?, status? }[]`. Combine nested chapter lists with `listChapters(subScenes, { from: parentScene.from })`.
- **`<SceneBoundary id name?>`**: Automatically wraps every scene in `<Scenes>`, `<Series>`, and `<TransitionSeries>`. In desktop preview, a render-time throw shows an error card on that scene alone; in CLI/MCP inspection, stills, and video exports, it fails immediately with `SceneRenderError` (`scene "<id>" (<name>) threw while rendering: …`) so broken cards never ship.

## Series and computeSeries

```tsx
const ITEMS = [{ durationInFrames: 90 }, { durationInFrames: 180, offset: -15 }];
const { durationInFrames } = computeSeries(ITEMS);

<Series>
  <Series.Sequence durationInFrames={90}><Intro /></Series.Sequence>
  <Series.Sequence durationInFrames={180} offset={-15}><Main /></Series.Sequence>
</Series>
```

## TransitionSeries and built-in transitions

Automatically overlaps adjacent scenes by each transition's `durationInFrames` (`total = sum(scenes) - sum(transitions)`):

```tsx
import { TransitionSeries, computeTransitionSeries, iris, useTransitionVolume } from '@celesta.studio/transitions';

const TRANS = { type: iris({ feather: 32 }), durationInFrames: 20 } as const;
const { durationInFrames } = computeTransitionSeries([
  { durationInFrames: 90 }, TRANS, { durationInFrames: 180 },
]);

<Composition width={1920} height={1080} fps={30} durationInFrames={durationInFrames}>
  <TransitionSeries>
    <TransitionSeries.Sequence durationInFrames={90}><SceneA /></TransitionSeries.Sequence>
    <TransitionSeries.Transition {...TRANS} />
    <TransitionSeries.Sequence durationInFrames={180}><SceneB /></TransitionSeries.Sequence>
  </TransitionSeries>
</Composition>
```

| `type` | Factory & options (`@celesta.studio/transitions`) | Notes |
| --- | --- | --- |
| `'cut'` | — | Instant cut (`durationInFrames` must be omitted). |
| `'crossfade'` | `crossfade()` | Next fades in over opaque previous. |
| `'slide'` | `slide()` | Next pushes previous from `from` (`'left' \| 'right' \| 'top' \| 'bottom'`). |
| `'wipe'` | `wipe()` | Straight-edge reveal from `from`. |
| `'iris'` | `iris({ center?, direction?: 'open' \| 'close', feather? })` | Circular mask reveal. |
| `'clock-wipe'` | `clockWipe({ center?, startAngle?, direction? })` | Radial sweep from 12 o'clock (`0` deg). |
| `'zoom'` | `zoom({ direction?: 'in' \| 'out', scale?, center? })` | Simultaneous zoom + fade (`scale` default `1.5`). |
| `'dissolve'` | `dissolve({ cellSize?, seed? })` | Seeded grid cell reveal (`cellSize` `16` px). |
| `'blur'` | `blur({ amount? })` | Defocus cross-transition (`amount` `0`–`64`, default `32`). |
| `'flip'` / `'cube'` | `flip({ shade? })`, `cube({ shade? })` | Orthographic card flip / cube turn (`shade` `0.4`). |

- **Audio crossfading:** Inside a `TransitionSeries.Sequence`, pass `volume={useTransitionVolume(0.8)}` to `<Audio>`/`<Video>` to ramp volume over incoming/outgoing transitions. `useTransitionSeriesScene()` returns `{ index, enter, exit }`.
- Sub-canvas bounds: pass `width` and `height` on `<TransitionSeries>` (wrapped in `<Group x y clip={{ width, height }}>`) when embedding inside a smaller frame.

## Custom transitions (`defineTransition`)

```tsx
import { defineTransition } from '@celesta.studio/transitions';

const blinds = defineTransition({
  name: 'blinds',
  present: ({ progress, width, height }) => ({
    enter: {
      mask: <>{Array.from({ length: 8 }, (_, i) => (
        <Rect key={i} y={(i * height) / 8} width={width} height={(height / 8) * progress} fill="#ffffff" />
      ))}</>,
    },
    exit: { brightness: 1 - 0.4 * progress },
  }),
});
```

## Element-level Transition

`<Transition type durationInFrames direction? slideFrom? distance? scaleFrom? easing?>` animates a subtree at either the start (`direction="in"`) or end (`direction="out"`) of its `<Sequence>` (`type`: `'fade' | 'slide' | 'scale'` or array). For both entrance and exit on one element, prefer `<Motion>` ([components.md](components.md)); `applyTransition(props, spec, progress)` computes group props directly.
