A component used in several scenes draws its elements in each of them, so an edit of one may change the others. This chapter covers choosing what such an edit changes, and changing when elements appear and how long scenes last on the timeline. Both work with **Select layers** on, as described in [Edit in the app](/en/docs/editor/).

## Edit one scene or every scene

An element written inside one of your components is drawn by every call of it. When the selected element has more than one instance, such as the `<Rect>` of a `<PriceTag>` you call in the Intro, Price, and Outro scenes, you choose before you commit whether an edit changes this scene or the value the scenes share. The line at the top of the panel becomes the choice, and stays in view while you scroll the panel, so you can see and switch it while editing rows further down:

```text
Edits change  [ This scene ]  [ Shared value ]
              Shared value is used in Intro, Outro · Price sets its own
```

- **This scene**, the default, writes the edit for the instances in the current scene only.
- **Shared value** writes the value every scene uses unless it sets its own.

The chosen option is the raised tab, as in the tool row at the top of the viewer. Click the other one to choose it. Celesta remembers the choice for that element for the rest of the session, so editing a background again doesn't ask again. After one of Celesta's own edits, the element you are editing keeps its choice even when the edit moves it, such as one that adds a line above it; the other elements in the files that edit wrote may have moved too, so they go back to the default. When a file changes outside Celesta, or you choose **File → Reload**, the elements written in the files that changed go back to the default once the composition has reloaded, since lines may have moved in them; the elements in other files keep their choice. A reload that fails changes no choice. If Celesta can't tell which files changed, such as when it can't read the composition's folder, every element goes back to the default. While the pointer is over a tab, the timeline bands and the header's **Shared** row show the instances that option would change; otherwise they show the instances the chosen option changes.

The line under the tabs names the scenes the shared value reaches and the scenes that set their own value, which a **Shared value** edit leaves as they are: **Shared value is used in Intro, Outro · Price sets its own**. A scene sets its own when its call of the component passes any of the props the element's rows read. Several such scenes read **Price, Sale set their own**, and more than three are counted, such as **5 scenes**. In a composition without chapters, the line reads **Shared value is used everywhere**; when every scene sets its own, it reads **Shared value is used in no scene**. Celesta reads each scene's call in the background after the scan; until then, for an element whose rows read props of your component, the line reads **Checking which scenes set their own…**, since it can't yet tell those scenes from the ones the shared value reaches. A disabled option's reason, listed below, still shows in its place.

When the current scene calls the component more than once, such as a Sale and a Second `<PriceTag>` in Price, **This scene** writes the call of the instance you selected only, and the other calls in the scene keep their values. While **This scene** is in effect, or the pointer is over it, the line reads **Edits this `<PriceTag>` only · this scene calls it 2 times**, and the timeline bands show the selected instance alone. The tab's tooltip reads **Write the edit for this call only**. While you drag the layer or scrub one of its rows, the preview moves the copies drawn by the selected call only, as the edit will be written; the Second tag stays where it is. With **Shared value**, every copy follows. In a composition without chapters, where the whole timeline is one scene, the line and the tooltip stay as for one call.

### What This scene writes

A value your component receives as a prop, shown with **Set at** in its row, is written at the current scene's call, as without the choice. Any other value is moved into a new prop of the component: its current value becomes the prop's default, so the other scenes keep it, and the new value is passed at this scene's call. Choosing **This scene** in the Price scene and setting the width to 260:

```tsx
// before
function PriceTag({ label }: Props) {
  return <Rect width={200} … />;
}
// Price.tsx
<PriceTag label="Sale" />

// after
function PriceTag({ label, rectWidth = 200 }: Props) {
  return <Rect width={rectWidth} … />;
}
// Price.tsx
<PriceTag label="Sale" rectWidth={260} />
```

The new prop is named after the element's tag and the prop, such as `rectWidth`, `textFontSize`, or `rectX`; when your component's file already uses that name, or the scene's call already writes it (passed on through `...rest`), a number is added, such as `rectWidth2`. The default is written the way the value was, such as `"200"` for `width="200"`. A component without a parameter gets one (`function PriceTag({ rectWidth = 200 })`), and a parameter with `...rest` gets the new prop before it. When the parameter's type is a type literal, or an `interface` or `type` declared in the same file (also through `FC<Props>`, `memo<Props>`, or `forwardRef<…, Props>`), it gains an optional field, such as `rectWidth?: number`. A prop the element leaves out is moved the same way, with its default when Celesta knows it, and a `const` used once inside the component takes the new prop as its value. Moving the layer writes `x` and `y` together. The edit writes two files, often, and is still one change; one undo restores both.

After that, editing the same element in another scene writes that scene's call, such as `rectWidth={180}` on the Intro's `<PriceTag>`, and the component stays as it is.

When the scene calls the component more than once, the value is passed at the selected instance's call only; the scene's other calls leave the new prop out, so they keep the old value as its default. A value written on the element of a component the frame draws more than once, such as the `x` of both price tags, is locked with **Rendered 2 times from this element** under **Shared value**, since writing it there would move every copy. Under **This scene**, when the selected instance's call draws it alone, it is moved into a new prop like any other value, so you can drag one of the tags on the canvas: `x` and `y` go to its call, and the other tag stays where it is. While you drag, or scrub the **X** or **Y** row, the preview draws every copy at the new place; once you release, only the selected call is written, and only the selected copy moves. When that call draws the element more than once itself, such as in `.map()`, the value stays locked.

### What Shared value writes

A value written on the element is written there, as without the choice: every scene changes, including one that sets its own value for another prop. For a prop of your component that the current scene's call leaves out, the row shows and edits the parameter's default, such as `rectWidth = 200` in `{ label, rectWidth = 200 }`, without **Set at**; a parameter without a default gets one, such as `{ label, rectWidth = 240 }`, and its row shows the element's default, dimmed. The calls that pass the prop keep their value, and the line names their scenes. Only such a value spares the scenes that set their own: when every row of the element is a prop of your component, the timeline bands and the header's **Shared** row leave those scenes out; otherwise they show every instance.

When the current scene's call passes the prop itself, such as `rectWidth={260}` on Price's `<PriceTag>` (a call that leaves the prop out never does, even when something above the element overrides the value the preview draws), an edit of the shared value would change the other scenes but not this one. The row shows this scene's value, the one the preview draws, with its **Set at** line naming the call, and is locked with **This scene sets its own `rectWidth`**; dragging the layer, scrubbing the row, and editing the text on the canvas are locked for that prop too. When the call writes its value plainly, such as `rectWidth={260}`, you can edit the shared value from this scene: hover the row and click its **×**, whose tooltip reads **Use the shared value**. It removes the attribute from the call, and the row then shows the shared value and edits it. A value the call computes, such as `rectWidth={size * 2}`, has no **×**, nor does a prop the element can't do without whose parameter has no default written as a plain value; edit the shared value from a scene whose call leaves the prop out. To change this scene's value instead, choose **This scene**.

### When an option can't be chosen

An option that can't write the edit is dimmed; the line under the tabs and the tab's tooltip give the reason. When **This scene** is disabled, **Shared value** is chosen instead. The reasons below are shown for the `<Rect>` of `PriceTag` and its `rectWidth`; Celesta names your component and prop. **This scene** is disabled when:

| Reason | Meaning |
| --- | --- |
| Can’t find where `<PriceTag>` is called | Celesta can't find the call that renders this scene's instance, or can't read its file |
| Passes through `<Card>` | Another of your components, here `<Card>` around `<PriceTag>`, sits between the scene and the component the element is written in. Scenes written as components and placed by hand, such as `<Sequence><PriceScene /></Sequence>`, count as one too |
| The scenes reuse the same call (`.map()` or `defineScenes`) | One call renders the component for several scenes, such as scenes made by `defineScenes` and drawn by one `<Scenes>` |
| `<PriceTag>` is called here for other scenes too | The call that renders this scene's instance also renders instances in other scenes, such as a call inside `.map()` |
| `<PriceTag>` here draws this element more than once | This scene calls the component more than once, and the selected instance's call draws the element more than once itself, such as a call inside `.map()`; writing that call would change every copy it draws |

The next reasons belong to a row. Under **This scene**, the row is locked with its reason, and the option is disabled only when no row can be written:

| Reason | Meaning |
| --- | --- |
| `PriceTag` doesn’t take its props as `{ … }` | The component's parameter is written as `(props)` or `(...args)` |
| `PriceTag`’s props type is in another file | The parameter's type is imported |
| Can’t add `rectWidth` to `PriceTag`’s props type | The type has no type literal to add the field to, such as `type Props = Base & Other` |
| Can’t be set per scene yet | The value is animated with keyframes, is in a `style={{ … }}` object, or is an input row's `const` |
| This file is outside the project | The component's file or the call's file is outside the entry file's folder, or inside `node_modules` |

Under **Shared value**, a row is locked, and the option disabled when every row is, except by **This scene sets its own**, which locks the row but never the option:

| Reason | Meaning |
| --- | --- |
| Every scene sets `rectWidth` itself | The parameter has no default, and every call passes the prop |
| This scene sets its own `rectWidth` | The current scene's call passes the prop; the row shows this scene's value. When the call writes the value plainly, the row's **×** removes it from the call; otherwise, edit the shared value from a scene whose call leaves the prop out |
| `rectWidth`’s shared value is written as an expression | The default is computed, such as `{ rectWidth = W * 2 }` |
| `PriceTag` doesn’t take its props as `{ … }` | The component reads `props.rectWidth`, which has no default to write |
| Can’t find where `rectWidth`’s shared value is written | Celesta can't find the parameter in the component |
| This file is outside the project | The component's file is outside the entry file's folder, or inside `node_modules` |

If the option you chose is disabled, such as when you chose **This scene** in Price and select the element in a scene whose call also renders other scenes, Celesta doesn't switch to the other one: neither tab is raised, the line shows the reason in the warning color, and edits are refused with it until you choose an option.

### Removing a value

Under **This scene**, a row whose value is passed at the current scene's call has the **×**, whose tooltip reads **Use the shared value**: it removes the attribute from the call, so the scene uses the shared value again. A value written on the element has no **×** under **This scene**, since removing it would reach every scene, and emptying its field puts the value back. Under **Shared value**, a value written on the element is removed as usual, a row this scene sets itself, with the value written plainly at the call, has the **×** with **Use the shared value** too, which removes the attribute from the call, and a parameter's default has no **×**. The **Component** section is outside the choice: its rows write and remove at the call, as before.

### Dragging, scrubbing, and editing text

While you drag a layer, the label beside it has a second line, **Edits change this scene** (**Edits change this `<PriceTag>` only** when the scene calls the component more than once) or **Edits change the shared value**, and the header says the same under the element's name. A drag, a scrub, and a text edited on the canvas write under the option in effect when they began. One that this option would refuse doesn't begin: the canvas offers no handle for a prop it can't write, and no size handles when it can't write one of the layer's size props (the **Size** toggle's warning then names that prop and the reason, such as **Width: This scene sets its own `rectWidth`**), and a scrub or a double-click shows the reason instead, as a locked row does. If that option is disabled by the time you release or commit, the edit is refused with the reason instead of being written under the other one. A refused text edit stays open, with the reason at the top-left of the preview, so you can choose an option and press Enter again; selecting another layer, moving the playhead, starting playback, or a **File** command ends it without writing.

### While the scenes are scanned

Until the scan described in [See what an edit changes](/en/docs/editor/#see-what-an-edit-changes) answers, **Edits change** is followed by its state instead of the tabs:

| Line | Meaning |
| --- | --- |
| Scanning scenes… | The scan has not finished yet |
| Couldn’t scan scenes: `<error>` | The composition failed on some frame during the scan |
| Not found in the scene scan | The scan did not see this element |
| The scenes are not scanned | No scan runs for the composition |

Meanwhile, a value set at the call, in a row with **Set at** or in the **Component** section, is written at the call, as without the choice, unless you chose **Shared value** for the element earlier. Any other value committed in a row waits while the scan runs, with **Scanning scenes…** under the row, and is written when the scan finishes. If you chose an option for the element before, it is written under that option. Otherwise you didn't see the options when you committed it, so it is written only if the option in effect when the scan finishes is **This scene**; when **This scene** is disabled by then, it is not written to the shared value but refused with **The scenes were scanned while editing; edit again**. Selecting another layer, or turning interactive mode off, doesn't wait for the scan: the waiting values are not written, and **Not saved: the scenes were still being scanned** shows at the top-left of the preview until your next click. When no scan is running (the scan failed, the element was not found, or the scenes are not scanned), such a value is refused with the line's text.

A drag, a scrub, or a text edit never waits for the scan. One that would write such a value doesn't begin while the line shows anything but the tabs, and says why with the line's text; one already under way is refused with it when you release or commit. One that began while the scenes were being scanned, writing a value set at the call, and ends after the scan found the element shared, is refused with **The scenes were scanned while editing; edit again**, since you didn't see the options when you began.

## Change timing on the timeline

In interactive mode, the timeline changes when the selected element is drawn and how long a scene lasts, and Celesta writes the result into your source. Nothing is written while you drag: the bands or the chapters, and a label beside the edge you hold, follow the pointer, and the preview keeps showing the frame at the playhead. The value is written once, when you release the mouse. A press that moves less than 3 pixels is a click and jumps as a click on the band or chapter does. Press Escape before releasing to put everything back without writing; starting playback also ends a drag without writing. Values are whole frames, and a drag can go past the edges of the timeline's view.

While you drag, the edge you hold snaps to the playhead, to chapter edges, and to the edges of other bands that stay where they are, when it comes within 6 pixels of one; hold Shift to turn snapping off. An edge never snaps to where it started.

### Drag an element's band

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

Each value is written by the rules of [Move layers on the canvas](/en/docs/editor/#move-layers-on-the-canvas): a number is replaced, a prop you left out is added, a `const` used once is replaced where it is declared, and a prop of your component, such as `start` in `<Sequence from={start}>`, is written where the component is called. Whether the window is shared depends on the window, not on the selected element. It is shared when it is written inside one of your components and more than one call of that component draws it, such as a component that two scenes draw, or a `Delayed` component that wraps its children in a `<Sequence>` and that each scene calls around elements of its own. A window written once, such as a `<Sequence>` in one scene around a component other scenes draw too, is written where it is, whatever option the element shows. A window written directly in the component a `defineScenes` entry draws counts as that scene's own and is written where it is, even when you also call that component elsewhere; the drag then changes every place it is drawn. A shared window follows the option chosen above the property sections, as described in [Edit one scene or every scene](#edit-one-scene-or-every-scene), or **This scene** when the selected element shows no options, since only its window is shared: **This scene** moves the values the drag writes into new props of the component, such as `sequenceFrom` for the middle, and passes the new values at this scene's call; **Shared value** changes every scene that doesn't set its own. When the scene calls the component more than once, **This scene** passes them at the call that draws the selected element only, and the scene's other calls keep the old value as the new prop's default. While a shared window is dragged, the label has a second line, **Edits change this scene** (**Edits change this `<Delayed>` only** when the scene calls the component more than once) or **Edits change the shared value**. As with a drag on the canvas, a grip that option would refuse doesn't drag and shows the reason, such as **Scanning scenes…** while the scenes are scanned, or **This scene sets its own `sequenceFrom`** under **Shared value** when this scene's call passes that prop. The drag writes under the option in effect when you pressed; if that option can't write it by the time you release, nothing is written.

A grip that can't drag shows a not-allowed pointer, and hovering over it shows why. A grip is locked by the reason of a prop it writes, as listed in [Move layers on the canvas](/en/docs/editor/#move-layers-on-the-canvas): `from={cut - 9}` locks the start edge and the middle with **Written as an expression: cut - 9**, and the end edge still drags. Every grip is locked by reasons such as these:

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

### Drag a scene's end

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

### Give an element its own timing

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
| Scanning scenes… | The scan hasn't told yet whether the element is shared; when it can't tell, one of the other texts under [While the scenes are scanned](#while-the-scenes-are-scanned) shows instead |
| This file is outside the project | The element's file is outside the entry file's folder, or inside `node_modules` |
| The source has syntax errors | Fix the file first |

While Celesta reads the element's source, such as right after you select it or after one of its own writes, the button is hidden. After you move the playhead it stays, with what Celesta read before, while the source is read for the new frame; a click in that moment writes nothing and says **Not written: The source is still being read**. If the write fails, such as when the file changed meanwhile, a note beside the band says why, starting with **Not written:**, until your next click.
