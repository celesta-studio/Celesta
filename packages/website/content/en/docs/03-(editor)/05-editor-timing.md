In interactive mode, which **Select layers** turns on (see [Edit in the app](/en/docs/editor/)), the timeline changes when the selected element is drawn and how long a scene lasts, and Celesta writes the result into your source. Nothing is written while you drag: the bands or the chapters, and a label beside the edge you hold, follow the pointer, and the preview keeps showing the frame at the playhead. The value is written once, when you release the mouse. A press that moves less than 3 pixels is a click and jumps as a click on the band or chapter does. Press Escape before releasing to put everything back without writing; starting playback also ends a drag without writing. Values are whole frames, and a drag can go past the edges of the timeline's view.

While you drag, the edge you hold snaps to the playhead, to chapter edges, and to the edges of other bands that stay where they are, when it comes within 6 pixels of one; hold Shift to turn snapping off. An edge never snaps to where it started.

## Drag an element's band

When the selected element sits in a `<Sequence>` or a `<Series.Sequence>` of its own, the filled band at the playhead takes grips at that window's edges: the nearest one around the element counts, imported from `@celesta.studio/react` under any name, such as `Seq` or `C.Sequence`. The pointer turns into a resize arrow over an edge; drag an edge to move it, or the middle to move the whole window:

| Grip | `<Sequence>` writes | `<Series.Sequence>` writes |
| --- | --- | --- |
| Start edge | `from` and `durationInFrames`, so the end stays | `offset` and `durationInFrames` |
| End edge | `durationInFrames` | `durationInFrames` |
| Middle | `from` | `offset` |

- The values are frames of the timeline the window is placed on, such as its scene's: `from={30}` dragged 15 frames to the right becomes `from={45}`.
- A prop you left out starts from what the band shows, `from` and `offset` from 0 and `durationInFrames` from the window's length, and the drag adds it. Dragging the middle of a `<Sequence>` without `durationInFrames` adds it too, at the length shown, since without it the window would keep ending where its parent ends.
- A window keeps at least one frame, and a `<Series.Sequence>` doesn't start before its `<Series>`.
- Dragging the end or the middle of a `<Series.Sequence>` moves the items after it in the same `<Series>`, as `<Series>` places them, also those written inside `{…}`, such as `{show && <Series.Sequence>…}` or `{items.map(…)}`. Dragging its start edge leaves them where they are. Items one `.map()` draws are one element in your source, so their bands move together and the drag writes that element.
- Every band of the element drawn through the window moves with the drag, and so do those of the items after it in a `<Series>` when you drag the end edge or the middle.

The label names what changes, such as `from 30 → 45`, or `from 30 → 45 · durationInFrames 60 → 45` for the start edge. Dragging the middle of a `<Sequence>` without `durationInFrames` names the length it adds too, such as `from 30 → 45 · durationInFrames 60`. A `<Sequence>` whose frames are exactly those of the scene it is in, or of a part of it, counts as the scene's, unless it is written directly around the element: it has no grips, and the element is treated as one without timing of its own (see [Give an element its own timing](#give-an-element-its-own-timing) below). A `<Sequence>` written directly around the element, with the element among its children (or inside one of its `{…}` children), is the element's own whatever its length, so it has grips and no **Set timing**.

Each value is written by the rules of [Move, rotate, and resize layers](/en/docs/editor-transform/): a number is replaced, a prop you left out is added, a `const` used once is replaced where it is declared, and a prop of your component, such as `start` in `<Sequence from={start}>`, is written where the component is called. Whether the window is shared depends on the window, not on the selected element. It is shared when it is written inside one of your components and more than one call of that component draws it, such as a component that two scenes draw, or a `Delayed` component that wraps its children in a `<Sequence>` and that each scene calls around elements of its own. A window written once, such as a `<Sequence>` in one scene around a component other scenes draw too, is written where it is, whatever option the element shows. A window written directly in the component a `defineScenes` entry draws counts as that scene's own and is written where it is, even when you also call that component elsewhere; the drag then changes every place it is drawn. A shared window follows the option chosen above the property sections, as described in [Edit one scene or every scene](/en/docs/editor-scenes/), or **This scene** when the selected element shows no options, since only its window is shared: **This scene** moves the values the drag writes into new props of the component, such as `sequenceFrom` for the middle, and passes the new values at this scene's call; **Shared value** changes every scene that doesn't set its own. When the scene calls the component more than once, **This scene** passes them at the call that draws the selected element only, and the scene's other calls keep the old value as the new prop's default. While a shared window is dragged, the label has a second line, **Edits change this scene** (**Edits change this `<Delayed>` only** when the scene calls the component more than once) or **Edits change the shared value**. As with a drag on the canvas, a grip that option would refuse doesn't drag and shows the reason, such as **Scanning scenes…** while the scenes are scanned, or **This scene sets its own `sequenceFrom`** under **Shared value** when this scene's call passes that prop. The drag writes under the option in effect when you pressed; if that option can't write it by the time you release, nothing is written.

A grip that can't drag shows a not-allowed pointer, and hovering over it shows why. A grip is locked by the reason of a prop it writes, as listed in [Move, rotate, and resize layers](/en/docs/editor-transform/): `from={cut - 9}` locks the start edge and the middle with **Written as an expression: cut - 9**, and the end edge still drags. Every grip is locked by reasons such as these:

| Reason | Meaning |
| --- | --- |
| Timing inside a loop or freeze frame can’t be dragged | The window nearest the element is inside a `<Loop>` or a `<FreezeFrame>` |
| Not a `<Sequence>` or `<Series.Sequence>` of @celesta.studio/react | The window comes from another wrapper, or from a `Sequence` your file doesn't import from `@celesta.studio/react` |
| Couldn’t find this element in the source | The file no longer has the window where the preview found it, such as while a save is still reloading |
| The source is still being read | Celesta is reading the element's source, such as right after you select it |
| Select the layer again | What Celesta read for the layer is no longer current, such as right after one of its own writes |
| This file is outside the project | The window is written in a file outside the entry file's folder, or inside `node_modules` |
| Not saved: the code failed to reload | The composition failed to reload after one of Celesta's writes |
| Not saved: the preview stopped unexpectedly | The preview stopped; restart Celesta |

When a drag is released and nothing is written, a note beside the grip says why, starting with **Not written:**, until your next click or until you select another layer: the option you dragged under can't write it any more, such as **Not written: The scenes were scanned while editing; edit again**, the source was reloaded during the drag, or the write failed, such as **Not written: The source changed while editing**.

## Drag a scene's end

On the **Chapters** row, the end of a chapter drags when the chapter comes from a `defineScenes` entry Celesta can write. Dragging it changes the entry's `durationInFrames`, and the scenes after it in the same list move, as `defineScenes` places them. Over an end that drags, the pointer turns into a resize arrow and the end is highlighted. The label shows the change, such as `durationInFrames 90 → 100`: the entry's value, then the value the release writes.

```ts
const SCENES = defineScenes([
  { id: 'intro', durationInFrames: 90, Scene: Intro },
  { id: 'main', durationInFrames: 120, Scene: Main },
]);
```

After every reload, Celesta reads the `.ts`, `.tsx`, `.mts`, and `.cts` files in the entry file's folder and below (skipping `node_modules`, `dist`, `.tmp`, and `.git`) for calls of `defineScenes([...])` imported from `@celesta.studio/react` (also under another name, or as `C.defineScenes` with `import * as C`), and reads the entries of each list that are written out: `{ … }` entries whose `id` is a string. Until it has read them, each end keeps what the previous read found. The chapter's id must belong to one entry only, and that entry's `durationInFrames` must be a number, or a `const` of the same file that nothing else reads and the file doesn't export.

A list can hold other items too, such as `...CHAPTERS.map(…)`. Celesta doesn't know which scenes those items make, so an entry written before one doesn't drag (the scenes after it would move by an unknown amount), and an entry written after the last one does.

The composition's length follows the drag when the entry file writes it as the list's length, such as `<Composition durationInFrames={SCENES.durationInFrames}>`, where `SCENES` is the list's `const` in the same file, or is imported from a relative path under a name the list's file exports it as: `export const SCENES = defineScenes(…)`, `export { SCENES }` or `export { S as SCENES }`, or the default export for `import SCENES from './timeline'`. The path is followed as the bundler does: `./timeline` names `timeline.tsx`, else `timeline.ts`, else a `timeline` folder's `index.tsx` or `index.ts`; `./timeline.ts` names that file; and `./timeline.js` (or `.jsx`) names that file, else `timeline.ts` or `timeline.tsx`. Then lengthening a scene lengthens the composition. Otherwise, such as with `durationInFrames={300}`, the composition keeps its length: the drag stops before a chapter that moves with it would start at or after the composition's end, and before the dragged end passes it, and **The composition is 300 frames long** shows beside the end.

- A scene can shrink to 0 frames, which keeps it in the list but never plays it, and no scene after it starts before the list's first scene.
- When the composition's length follows the list, shortening it stops before a chapter that stays where it is would start at or after the new end, since a chapter there fails the next reload. The last scene keeps at least 1 frame, and a part inside it holds the end after its start, with **Chapter `<id>` starts at frame `<frame>`** beside the end.
- A chapter cut short by the composition's end is written as the length you see plus the drag; dragging it back to exactly its entry's length writes nothing.
- The scenes after the dragged one in its list move, and so do the chapters that start inside one of them, such as parts listed with `listChapters(plan, { from: SCENES.scenes[1].from })`. Other chapters stay where they are: parts inside the dragged scene, and chapters that start after the list's end or in a gap between its scenes. A chapter placed at a written frame inside a later scene, such as with `listChapters(plan, { from: 250 })`, moves while you drag too, and is back at its frame after the reload.
- The end snaps to the playhead, to the edges of the chapters that don't move, and to the edges of the selected element's bands that end before the dragged end (those after it may move with the later scenes).
- A scene list is not a prop of a component, so **Edits change** doesn't apply.

An end that can't drag shows a not-allowed pointer, and hovering over it shows why:

| Reason | Meaning |
| --- | --- |
| Reading source… | Celesta is still reading the files for the first time since the composition opened |
| Can’t find scene `<id>` in the source | No list has a written-out entry with this id, or more than one does. When a list holds items Celesta can't read, such as a spread, the next line names its file: **A `defineScenes` list in `timeline.ts` has entries Celesta can’t read**; the scene may come from one of them |
| Entries after it in its list can’t be read (a spread or `.map()`) | The list holds an item Celesta can't read after this entry |
| Not a `defineScenes` entry | The chapter is a part inside another chapter, such as one listed with `listChapters()`, and no list has an entry with its id |
| Written as an expression: `<expression>` | The length is computed, such as `S.field - S.words`; the next lines of the tooltip list each name it reads, with its value, such as `BAR = 30`, or with why it can't be traced |
| Exported, so other files may read it | The length is a `const` the file exports, so changing it could change other files |
| `<name>` is used in `<count>` places | The `const` is read elsewhere too |
| Scene `<id>` has no durationInFrames | The entry leaves out its length |

If the entry changed or got locked by the time you release, or the write fails, nothing is written and the label says why, such as **Not written: The source changed while editing**, until your next click. A drag released before Celesta has read the files for the current reload says **Not written: Reading source…**.

## Give an element its own timing

An element without a window of its own, such as a background drawn for its whole scene, has no grips. Instead, a **Set timing** button sits at the start of its filled band at the playhead, or just after the entry's file name when the band starts under it, and at the lane's left edge when the band starts before the part of the timeline in view. Clicking it pauses playback and wraps the element in a `<Sequence>` that starts at the playhead and runs to the end of the scene:

```tsx
// before: the playhead is 45 frames into a 120-frame scene
<Rect width={1280} height={720} fill="#14161C" />

// after
<Sequence from={45} durationInFrames={75}>
  <Rect width={1280} height={720} fill="#14161C" />
</Sequence>
```

- `from` counts from the start of the scene the element is drawn in. An element placed on the composition's own timeline, outside any `<Scenes>` or `<Sequence>`, gets the playhead's frame as `from` and runs to the end of the scene at the playhead, or to the composition's end outside every chapter.
- The `<Sequence>` is indented like the element and the element one level deeper, with the tabs or spaces your file uses; nothing else is reformatted. An element that shares its line with other code, such as `<Group><Rect /></Group>`, is wrapped on that line.
- Blank lines inside the element stay as they are.
- `Sequence` is added to the file's import from `@celesta.studio/react`, in order when its names are sorted, or on a new import line after the last import (after a comment at the end of that line), with that import's quotes and semicolon. In a file without imports, the new line goes first, quoted like the file's first string. A file that imports it under another name gets that name, such as `<Seq>` or `<C.Sequence>`.
- It is one change: one undo removes the `<Sequence>` and the import together.

The button's tooltip says **Animations inside start at the new start**. Inside a `<Sequence>`, `useCurrentFrame()` counts from the `<Sequence>`'s start, so a component inside the new `<Sequence>` that reads the frame, such as a title fading in with `interpolate(frame, [0, 20], [0, 1])`, now plays its animation from the playhead instead of the scene's start. That is what `<Sequence>` does, and Celesta leaves it so. A value computed outside the new `<Sequence>`, such as an `opacity` the scene's component computes from its own `frame`, keeps its timing; the element is just drawn on fewer frames.

For an element written inside one of your components that several scenes draw, **Set timing** writes the component, so every scene changes. It follows the option chosen above the property sections: it works under **Shared value**, and the `from` then counts from each scene's start. The `durationInFrames` is what is left of the current scene after the playhead and is written for every scene, so in a longer scene the element ends before the scene does. The button is disabled with the reason when it can't write:

| Reason | Meaning |
| --- | --- |
| Wrap the element in a parent first | The element is not a child of another element: it is the root of what a component returns, a prop's value, or written inside `{…}`, such as `{show && <Rect />}` or `.map()` |
| `Sequence` here is not Celesta’s | The file uses the name `Sequence` for something else: its own declaration, a type-only import, or an import from another module |
| No frame left after the playhead | The playhead is at the end of the scene |
| Can’t be set per scene yet | The element is shared and **This scene** is chosen; choose **Shared value** to give every scene the timing |
| Scanning scenes… | The scan hasn't told yet whether the element is shared; when it can't tell, one of the other texts under [While the scenes are scanned](/en/docs/editor-scenes/#while-the-scenes-are-scanned) shows instead |
| This file is outside the project | The element's file is outside the entry file's folder, or inside `node_modules` |
| The source has syntax errors | Fix the file first |

While Celesta reads the element's source, such as right after you select it or after one of its own writes, the button is hidden. After you move the playhead it stays, with what Celesta read before, while the source is read for the new frame; a click in that moment writes nothing and says **Not written: The source is still being read**. If the write fails, such as when the file changed meanwhile, a note beside the band says why, starting with **Not written:**, until your next click.
