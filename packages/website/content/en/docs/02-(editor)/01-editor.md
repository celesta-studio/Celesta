The preview is also an editor. With a React composition open, you can select a layer on the canvas, open the line that wrote it in your text editor, and change it by dragging or typing. Celesta writes each change into your source file, and undo steps back through those changes.

This chapter covers selecting layers, moving and resizing them on the canvas, and editing their properties and text. [Shared elements and timing](/en/docs/editor-scenes/) covers elements drawn in more than one scene and timing on the timeline, and [Add elements on the canvas](/en/docs/editor-add/) covers adding new elements.

## Find a layer's source

Turn on **Select layers** with the pointer button next to **Safe areas** below the viewer, **View → Select Layers**, or `V`. This interactive mode is available when you open a React composition. It records where each element was written and where each layer is drawn, which slows down scenes with thousands of layers, so the preview starts without it; turn it off again to play such scenes at full speed. Switching restarts the composition's runtime, which takes a moment.

In interactive mode, click a layer in the preview to select it. An orange outline marks it, and the **Properties** tab, next to **React Preview**, starts with a header that says what it is: an icon for the kind of element, its tag, such as `Rect`, and **in `<Title>`** when it is written inside one of your components. Below the tag, the element's position, such as `Title.tsx:12`, opens it in your text editor. The rest of the header tells you where the layer appears and what an edit of it changes, as described below.

The **Layer** section at the bottom of the tab shows the layer's ID. Expand its **Source chain** to see where the layer was written: **Source** gives the element nearest the layer, such as a `<Rect>` in `Title.tsx`, as its name and `file:line:column`, and **Called from** lists the elements around it, from the nearest outward, such as the `<Title>` that renders it and the `<Sequence>` it sits in. Click any row to open that position in your text editor. Click an empty part of the canvas to clear the selection.

A layer is hit anywhere inside the box it is drawn in, including transparent pixels of an image and the gaps between glyphs. A `<Rect>` with a stroke and no fill is hit only on its stroke, so you can select what is inside an outline. Where layers overlap, the one drawn last wins. A layer that is not in the frame being shown reads **Not in this frame**. A reload after an edit made outside Celesta, or turning interactive mode off, clears the selection. Celesta's own edits from the canvas, the property rows, or the props file's **Properties** section, and undo and redo, keep it. While the preview reloads after one of them, the tab keeps showing the layer with a small spinner in the header, and the property rows are read-only until the reloaded composition has drawn the layer again.

Celesta opens the position in the editor named by the `VISUAL` environment variable, then `EDITOR`. It can include arguments, such as `code -n`. On Windows, a command installed as a script, such as VS Code's `code.cmd`, can be named without its extension. On macOS and Linux, Celesta also asks your login shell for them when the app does not have them, such as when it was started from the Dock or Finder, so variables set in your shell profile still apply. VS Code (`code`), Cursor, Windsurf, Zed, Sublime Text, JetBrains IDEs, and TextMate open at the line and column; other editors are passed `+line file`. With neither variable set, the file opens in your system's default application, without a position.

Editors that run inside a terminal, such as `vim`, `nano`, and `emacs -nw`, cannot be started from the app. Celesta shows a message instead; set `VISUAL` to a graphical editor.

## See what an edit changes

An element written once can be drawn in many places: a component you use in several scenes draws its elements in each of them, and an element inside `.map()` is drawn once per item. Moving one of those layers moves the others too, so the header says where the selected layer appears and where else the same element is drawn. To know that, Celesta scans the whole composition frame by frame in the background, when you turn interactive mode on and after every reload while it is on. The scan runs in a separate runtime, so the preview stays responsive while it works; a long composition takes a while. After one of Celesta's own edits, the header and the timeline keep showing the last scan's answer until the new scan finishes.

Scenes are the chapters the composition declares with `chapters` on `<Composition>`. A part listed inside a scene counts as that scene, so an element in two parts of one scene is not shared. The current scene is the chapter at the playhead.

- **Appears in** lists the scenes the selected layer is on screen in. In a composition without chapters, it lists the time ranges instead, such as `00:00:02:00–00:00:04:00`; past the first three, the rest are counted, such as **and 2397 more**.
- **Shared** appears in the warning color when the same element is also drawn in other scenes, such as **also in Intro, Outro (3 instances)**. With more than three other scenes, it counts them instead, such as **also in 11 other scenes (71 instances)**. Each place your code renders the element, such as each `<Title>` you wrote, is one instance. Hover over the row to list the `file:line:column` each instance is rendered from, after the scene names when the row only counts them. While **Edits change** offers its options (see [Edit one scene or every scene](/en/docs/editor-scenes/#edit-one-scene-or-every-scene)), the row stays and reads **this scene only** when the chosen option changes no other scene.
- **Can’t move** lists the transform props that are locked and why, one reason per row, such as **X, Y — Written as an expression: W / 2**. The reasons are listed in [Move layers on the canvas](#move-layers-on-the-canvas).

At the top of the panel, above the header, one line says what committing a change would do. It stays there while the header and the property sections scroll beneath it. For a shared element, a choice of what an edit changes takes its place, as described in [Edit one scene or every scene](/en/docs/editor-scenes/#edit-one-scene-or-every-scene).

| Line | Meaning |
| --- | --- |
| Changes this scene only | The element is drawn in one place, and in no other scene |
| Changes `<count>` places in this scene | The element is drawn in more than one place in the current scene, such as by two `<Title>`s or in `.map()`, and in no other scene. The moments `<MotionBlur>` and `<Trail>` draw count as one place |
| Also changes `<scenes>` | The element is also drawn in the scenes named, shown in the warning color. With the playhead between chapters, every scene the element is in is named. More than three scenes are counted instead, such as **Also changes 11 other scenes**; hover over the line to list them |
| Scanning scenes… | The scan has not finished yet |
| Couldn’t scan scenes: `<error>` | The composition failed on some frame during the scan; the rest of the preview works as before |
| Not found in the scene scan | The scan did not see this element, such as when it has no source position |

The line is shown for an element that is not shared: one with a single instance, or one written directly in a scene rather than inside one of your components. An element written inside one of your components with more than one instance, such as the `<Rect>` of `const PriceTag = ({ label }) => <Rect width={200} … />` used in Intro and Price, is shared. It shows **Edits change** with the options **This scene** and **Shared value** instead, and the **Shared** row and the timeline bands count the instances the option in effect changes.

On the timeline, the **Composition** row marks where the element is drawn: a filled band for the selected layer in the current scene, and an outlined band for each other place an edit of it also changes. Hover over a band to see its scene (or its timecodes in a composition without chapters), its frames, and where that instance is rendered from; click a band to jump to its first frame. Bands of one instance less than a pixel apart at the current zoom are drawn as one, whose tooltip says how many ranges it covers. In the **Chapters** row, the chapters the selected layer appears in are underlined. Until the scan finishes, a single filled band shows the frames the layer's sequences let it be drawn in. The filled band at the playhead also changes the element's timing, with grips or a **Set timing** button, and a chapter's end changes its scene's length, as described in [Change timing on the timeline](/en/docs/editor-scenes/#change-timing-on-the-timeline).

## Move layers on the canvas

In interactive mode, a selected layer can be moved, rotated, resized, and scaled, and the result is written into your source. Drag inside the outline to move it, drag a square handle at a corner or an edge to resize it (or scale it, with the **Scale** handles), and drag the handle above the top edge to rotate it (hold Shift to snap to 15°). Rotation and scale turn about the layer's pivot unless you choose **Center**, as described under [Turn about the center or the pivot](#turn-about-the-center-or-the-pivot). You can also type a value into the **Transform** rows below the header of the **Properties** tab and press Enter or leave the field; [Edit properties](#edit-properties) describes every row of the tab. One drag or one committed field is one change, even when it writes two files: Celesta replaces only the number it changes and leaves the rest of your formatting and comments as they are, and the preview keeps the selection when it reloads.

Celesta writes a value only where your source states it plainly, on an element written directly in your file, or at the call of the component that element is written in:

- A number such as `x={80}` or `rotation={-12}` is replaced.
- A prop you left out is added, such as `x={140}` on a `<Rect>` with no `x`.
- A prop written as `interpolate(frame, [0, 30, 60], [100, 600, 300])` can be edited on a frame that is one of the listed keyframes, such as 30; the matching output value is changed. The frame is the value `frame` has where the element is written, so a `<Sequence>` between the `useCurrentFrame()` call and the element does not shift it. Between keyframes the field is read-only and shows **Between keyframes at 0 and 30**, with buttons that jump to them. Celesta does not insert keyframes into `interpolate()` ranges.
- A `const x = 80` used by one element is replaced where it is declared.
- A prop of your component, such as `x` in `const PriceTag = ({ x }) => <Rect x={x} />`, is written where the component is called, such as `<PriceTag x={40} />`, by the rules above. When the call leaves the prop out and the parameter has a default (`{ x = 0 }`), the prop is added to the call. Renamed props (`{ x: left }`) and `props.x` are followed too.

A row whose value is set at a component's call site shows an arrow and **Set at `<file>`:`<line>`** under its field, such as **Set at scenes/price.tsx:12**, with the file relative to the entry file's folder. Dragging the layer or typing into the row writes that call, which may be in another file than the element. One drag can write both files, such as a call site's `x` and a `rotation` written on the element; it is still one change, and one undo restores both files. Because each call is edited on its own, an element in a component you call in several places is not locked as rendered more than once when its value is set at the call. A value passed at a call inside `.map()` is editable too, and changes every copy that call renders.

Anything else is locked: its field shows a lock icon and the reason, the header's **Can’t move** rows list it, and the outline turns dashed when nothing on the layer can be moved. The reasons are below; a word in angle brackets, such as `<name>`, stands for the part taken from your source.

| Reason | Meaning |
| --- | --- |
| Set by a component, not written on this element | The element nearest the layer is your own component (or another library's), not a Celesta element such as `<Rect>` |
| Written as an expression: `<expression>` | A value such as `W / 2` or `i * 24`, or a value of another kind than the row takes, such as `anchorY="baseline"` in the **Anchor Y** row |
| Comes from `<name>`, which can’t be traced | An import, a `let`, a parameter of an outer component read inside a nested one, an object property, or a name declared more than once in the component, such as again inside a block or loop |
| Comes from `<component>`’s caller | The call site passes on a prop it received itself, such as `<PriceTag x={x} />` inside `Card`. Celesta follows one call, not the call of that call |
| Can’t find where `<component>` is called | The value is a prop of the component, but Celesta can't find the call that renders this layer, or can't read its file |
| `<name>` is used in `<count>` places | Editing the shared `const` would move other elements too |
| Between keyframes at `<frame>` and `<frame>` | The frame is not one of the keyframes; use the buttons to jump to one |
| Outside the keyframes | The frame is before the first or after the last keyframe |
| Computed by `<function>`() | A call such as `spring()` |
| A layout component sets this value | The element received another value than the one written: a parent, such as a layout component, replaced it |
| May be set by a spread ({...props}) | The element has `{...props}` and no value of its own, or the spread comes after the value |
| May be set by `style` | A font or color row of a `<Text>` whose `style` is not written as an object, or has a spread that could set the value (see [Edit properties](#edit-properties)) |
| Rendered `<count>` times from this element | An element in `.map()`, or in one of your components drawn more than once in the frame; editing it would move every copy. For a component, **This scene** can move the selected copy alone when the call that renders it draws it alone (see [Edit one scene or every scene](/en/docs/editor-scenes/#edit-one-scene-or-every-scene)) |
| Can’t tell which frame this animation reads | `frame` could hold more than one frame (each `<Sequence>` or `<FreezeFrame>` around the element gives another), and those frames give different keyframes with the same value |
| This file is outside the project | The value is written in a file outside the entry file's folder, or inside `node_modules`: the element's file, or the call site's for a value set there |
| Couldn’t find this element in the source | The file no longer has the element where the preview found it, such as while a save is still reloading |
| The source has syntax errors | Fix the file first; every field is locked until it parses |

If a file the drag would write changes while you drag, Celesta discards the drag and says so instead of writing over your edit. Dragging on the canvas edits `x`, `y`, `rotation`, and `scale` (or `scaleX` and `scaleY`, when written), the props that hold the layer's size, such as `width`, and `anchorX` and `anchorY`, as described under [Resize with the Size handles](#resize-with-the-size-handles) and [Move the anchor](#move-the-anchor). Skew is not edited.

A layer inside a `<Group>` or `<Stack>` moves with its parent. A child of a `<Stack>` stays editable: its `x` and `y` are offsets from the place the `<Stack>` gives it. Under **Source chain**, each row of **Called from** that is a Celesta element drawing its own layer, such as a `<Group>`, has a **Select** button that selects that layer; a group is outlined as the box around its children, and dragging anywhere inside it moves the whole group. A row of one of your components, such as `<PriceTag>`, has a **Select** button too when the component draws everything in one layer written in your source, such as a `<Group>` around a `<Rect>` and a `<Text>`: it selects that layer, the root of this instance, so dragging moves the whole price tag. A component that draws several layers side by side has no root to select. A `<Stack>` or `<SafeArea>` row has no **Select** button: they are components, and the groups they create are not written in your source.

### Select a whole component instance

To select instances from the canvas rather than from **Source chain**, choose **Instance** in the **Select** [**Layer** | **Instance**] toggle at the start of the canvas tools (see the next section). With **Layer**, the default, a click selects the innermost layer under the pointer, as described above. With **Instance**, a click selects the outermost instance of your components under the pointer: clicking the `<Rect>` of a `<PriceTag>` selects the `PriceTag`'s root `<Group>`, and dragging moves the tag's `<Rect>` and `<Text>` together. For a moment the `<Rect>` is outlined first: Celesta looks up where it was written before it can tell which instance it is in.

- **Double-click** inside the selected instance to go one level in: the outermost instance inside it is selected, or the layer under the pointer when there is none. Double-click a selected text to edit it, as with **Layer**.
- Once you have gone in, a click inside the same instance picks among what it contains, such as another price tag in the same `<Film>`. A click outside it, or on an empty part of the canvas, starts again from the outermost instance.
- **Cmd-click** (macOS) or **Ctrl-click** (Windows and Linux) selects the innermost layer under the pointer, whichever toggle is chosen.
- When the layer's source can't be found, the click selects the layer itself.

An instance's root is edited like any other layer, including **Edits change**: for a `<PriceTag>` that two scenes draw, **This scene** moves only the price tag of the scene you selected it in, by giving `PriceTag` new props written on that scene's call, and **Shared value** moves both.

### Turn about the center or the pivot

While **Select layers** is on, a row of tools sits at the top of the viewer, above the frame (which makes room for it). It starts with the **Add** menu, described in [Add elements on the canvas](/en/docs/editor-add/), and the **Select** [**Layer** | **Instance**] toggle, described under [Select a whole component instance](#select-a-whole-component-instance) above. While a layer is selected, two more labelled toggles follow them; in each, the choice you made is the raised tab. The first, **Rotate about** [**Center** | **Pivot**], sets what the rotation handle and the **Scale** handles turn about; a cross on the selected layer marks that point:

- **Pivot**, the default, turns the layer about its pivot, the point the renderer turns it about: its anchor (`anchorX` and `anchorY` of its box, the top-left corner unless you set them), moved by `originX` and `originY` when you set those. Only `rotation` or the scale is written. The cross sits on the pivot, and Alt-dragging it moves the anchor (see [Move the anchor](#move-the-anchor) below).
- **Center** keeps the middle of the layer's box where it is. To do that, Celesta also writes `x` and `y`: a rotation writes `rotation`, `x`, and `y` together, as one change, which writes two files when `x` and `y` are passed through from a component call. The cross sits on the middle of the box. It only marks that point: its tooltip says **Rotates about the center; switch to Pivot to move the anchor** (or, when the anchor couldn't move in **Pivot** either, **Rotates about the center; the anchor can’t move:** and the reason, as listed under [Move the anchor](#move-the-anchor); for an element without anchor props, such as a `<Path>`, just **Rotates about the center**). Holding Alt over it and pressing does nothing.

**Center** needs `x` and `y` that Celesta can write: each a number, a prop left out, or a value passed through from a component call, as described above. It also needs a `rotation`, scale, size, and anchor that are not animated with keyframes: `x` and `y` written on one keyframe would keep the middle still on that keyframe only, and the layer would drift on the others. A layer that doesn't meet these turns about its pivot even with **Center** chosen, and the cross sits on the pivot. The toggle then keeps **Center** chosen, so the next layer you select uses it again, and shows a warning icon whose tooltip gives the reason:

| Tooltip | Meaning |
| --- | --- |
| x or y can’t be edited | `x` or `y` is animated with keyframes or locked, such as a value computed in your code |
| Rotation or scale is animated | `rotation` or a scale is animated with keyframes |
| Size or anchor is animated | A size prop, `anchorX`, or `anchorY` is animated with keyframes |
| No flat box to center on | The layer is turned in its own perspective |

The same reason, after **Pivot —**, shows when you hover over the rotation handle or a **Scale** handle, and beside the layer while you drag one.

### Resize with the Size handles

The second toggle, **Handles** [**Size** | **Scale**], sets what the corner and edge handles do. With **Size**, the default, they change the props that hold the layer's size, and the edge or corner opposite the one you drag stays where it is, whichever of **Center** and **Pivot** is chosen:

| Element | Handles | Writes |
| --- | --- | --- |
| `<Rect>`, `<Image>`, `<Video>`, `<Ellipse>`, `<Triangle>`, `<Heart>` | Four corners and four edges: an edge changes one side, a corner both | `width`, `height` |
| `<Circle>`, `<Polygon>`, `<Star>`, `<Pie>` | Four corners, which resize evenly | `radius` |
| `<Text>` | The left and right edges | `maxWidth` |

The handles sit on the box those props describe, which is drawn as the selection outline, and follow the layer's rotation, scale, and skew; a drag is measured along the layer's own axes. Hold Shift while you drag a corner to keep the box's proportions. A `<Text>`'s box is its layout box: dragging an edge starts from its `maxWidth` when set, otherwise from the width of its longest line, wraps the text to the new width, writes `maxWidth` in whole pixels, and adds it when it is left out. An `<Image>` or `<Video>` that leaves out `width` or `height` sizes it from the picture's proportions; dragging the other side writes it at its current size, so only the side you drag changes.

When the edge that stays is not where the anchor is, such as the left and top edges of a layer anchored at its top-left corner, Celesta also writes `x` and `y` to keep it there. That needs `x` and `y` that Celesta can write, as for **Center**, and a `rotation`, scale, and anchor that are not animated with keyframes; otherwise those handles are hidden. A size stops at its prop's range, such as 1 for an image's **Width**, and never goes below 1 pixel, so dragging an edge past the opposite one does not flip the box. A size animated with keyframes can be resized on one of its keyframes, as in its row. The handles that would move the anchor along that size's direction are hidden, since the `x` and `y` they write would keep the edge still on that keyframe only. The handles that don't move the anchor along that axis still work: for a `width` animated on a layer anchored at its top-left corner, the left edge and the two left corners are hidden, and the right edge, the top and bottom edges, and the two right corners work.

An element without size props, such as a `<Group>` or a `<Path>`, or one whose size can't be written, gets the **Scale** handles instead. The toggle keeps **Size** chosen for the next layer and shows a warning icon whose tooltip gives the reason:

| Tooltip | Meaning |
| --- | --- |
| No size to resize | The element has no size props, or the preview didn't report its size |
| `<Row>`: `<reason>` | A size row is locked, such as **Height: Written as an expression: h * 2**; the reasons are listed above |
| Size can’t be edited here | A size prop has no row Celesta can write |
| x or y can’t move | Every handle would move the anchor, and `x` or `y` is animated with keyframes or locked |
| Rotation or scale is animated | Every handle would move the anchor, and `rotation` or a scale is animated with keyframes |
| Anchor is animated | Every handle would move the anchor, and `anchorX` or `anchorY` is animated with keyframes |
| Size is animated | Every handle would move the anchor along a size animated with keyframes |
| No flat box to resize | The layer is turned in its own perspective |

With **Scale**, the corner and edge handles scale the layer, writing `scale`, or `scaleX` and `scaleY` when your source writes either. The rotation handle works the same in both tools.

### Move the anchor

With **Pivot** in effect, the cross marks the pivot of the selected layer. Hold Alt (Option) and drag the cross to move the anchor: Celesta writes `anchorX` and `anchorY` as fractions of the layer's box (0 at its left or top edge, 1 at its right or bottom; a value outside the box is kept), and moves `x` and `y` with the cross, so the layer stays where it is on screen. The box is the one the anchor refers to: a `<Text>`'s layout box, a shape's `width` × `height` (twice its `radius` for a `<Circle>`), or an image's or video's picture. While Alt is held, the pointer over the cross is an open hand, and the cross takes the press even when it sits on a handle. Like **Center**, moving the anchor needs `x` and `y` that Celesta can write, and an anchor, `rotation`, scale, and size that are not animated with keyframes. Rotation then turns about the new anchor. With **Center** in effect, the cross marks the middle of the box instead and does not move the anchor; choose **Pivot** to move it.

When the cross can't be dragged, the pointer over it shows a not-allowed sign while Alt is held, and hovering over it shows the reason:

| Tooltip | Meaning |
| --- | --- |
| `<Row>`: `<reason>` | The row's own lock reason, such as **X: Comes from DX, which can’t be traced** for an `x` set from an imported constant, or **Anchor Y: Written as an expression: "baseline"** for a `<Text>` with `anchorY="baseline"` |
| X is animated, Y is animated | `x` or `y` is animated with keyframes |
| Anchor is animated | `anchorX` or `anchorY` is animated with keyframes |
| Rotation or scale is animated | `rotation` or a scale is animated with keyframes |
| Size is animated | A size prop is animated with keyframes |
| A group’s anchor has no effect | A `<Group>` places its children by its position alone |
| No box to anchor in | The layer is turned in its own perspective, or the preview didn't report its size |

A `<Path>`, `<Line>`, `<Arrow>`, and other elements without anchor props have no anchor to move.

## Edit properties

Below the header, the **Properties** tab lists the selected element's props in sections, one row per prop, in the order the element declares them. The elements in the table below start with **Transform**: X, Y, Rotation, Scale (Scale X and Scale Y instead when your source writes either), Anchor X, Anchor Y, and Opacity. Each also has **Effects** and **Advanced Transform**, after its element-specific sections:

| Element | Element-specific sections |
| --- | --- |
| `<Rect>` | **Size** (Width, Height, Corner radius), **Appearance** (Fill, Stroke, Stroke width) |
| `<Text>` | **Text** (Text, Font family, Font size, Font weight, Color), **Layout** (Max width) |
| `<Image>` | **Source** (Source, Start from, Playback rate, Loop), **Size** (Width, Height, Fit) |
| `<Video>` | **Source** (Source, Start from, Playback rate, Loop), **Size** (Width, Height), **Audio** (Volume, Muted) |
| `<Group>` | — |
| `<Ellipse>`, `<Heart>` | **Size** (Width, Height), **Appearance** (Fill, Stroke, Stroke width) |
| `<Circle>` | **Size** (Radius), **Appearance** as for `<Ellipse>` |
| `<Triangle>` | **Size** (Width, Height, Apex, Corner radius), **Appearance** as for `<Ellipse>` |
| `<Polygon>` | **Size** (Radius, Sides, Corner radius), **Appearance** as for `<Ellipse>` |
| `<Star>` | **Size** (Radius, Points, Inner ratio, Corner radius), **Appearance** as for `<Ellipse>` |
| `<Pie>` | **Size** (Radius, Start angle, End angle, Corner radius), **Appearance** as for `<Ellipse>` |

Under **Effects**, set **Blur** from 0 to 64 pixels or choose a **Blend mode**. The default, **normal**, draws the layer over the layers beneath it. On a group, a different mode blends the combined result of its children with the backdrop.

Under **Advanced Transform**, **Origin X/Y** move the pivot relative to the anchor in pixels, without moving the untransformed layer. **Skew X/Y** shear it, and **Rotation X/Y** tilt it, in degrees. **Perspective** sets the viewing distance in pixels (0 means no perspective); **Backface visibility** controls whether the layer is drawn when its back faces the viewer.

For an animated GIF, APNG, or WebP in an `<Image>`, **Start from** sets the offset in seconds, **Playback rate** sets the speed (1 is normal), and **Loop** is on by default. Turn **Loop** off to hold the last frame. These rows do not affect still images or images inside `<Static>`.

For `<Line>` and `<Arrow>`, **Transform** has X, Y, Rotation, and Scale (or Scale X and Scale Y). **Geometry** edits the two endpoints (X1/Y1 and X2/Y2) in pixels relative to the shape's own origin. **Appearance** edits the stroke color and width. An `<Arrow>` also has **Arrowhead** controls for head length, width, and placement (start, end, or both). The default head length and width are four times the stroke width. Dash patterns are still set in source.

Other elements, such as `<Path>` and `<Mask>`, show only X, Y, Rotation, and Scale (or Scale X and Scale Y) under **Transform**.

Click a section's header to collapse it, and again to expand it; with the header focused (Tab), Space or Enter does the same. Sections collapse the same way in the **Inspector** and **React Preview** tabs. A collapsed section stays collapsed while you select other layers, until you quit Celesta.

Long field labels wrap to two lines so values and controls stay aligned without widening the right pane. Hover over a shortened label to read it in full.

Each row writes its prop where your source states it plainly, by the rules in [Move layers on the canvas](#move-layers-on-the-canvas): on the element, at the call of your component (the row then shows **Set at `<file>`:`<line>`**), or in a `const` used once. Strings, `true` and `false`, and the text of a `<Text>` are written like numbers, and a string keeps the quotes it was written with. Anything else is locked with its reason, as on the canvas. A prop your source leaves out shows, dimmed, the value it is drawn with: the default of your component's parameter when the prop is one, otherwise the value the layer received, or the element's own default. Entering a value adds the prop.

Each row has a control for its kind of value:

| Value | Control | Written when |
| --- | --- | --- |
| Number | The value and its unit; drag the value or the row's label to scrub it, click the value to type | You press Enter or leave the field, or release the drag |
| Text, the **Text** row of a `<Text>` | A field that grows to several lines | You press Enter or leave the field; Shift+Enter starts a new line |
| String, such as **Font family** | A field | You press Enter or leave the field |
| On or off, such as **Loop** | A switch | At once |
| One of a list, such as **Fit** | A menu | At once |
| Color | A field and a swatch that opens a picker | You press Enter or leave the field, or close the picker |
| File, such as **Source** | A field with **Choose…** and **None** | You press Enter, leave the field, or choose a file |

The rows of the built-in elements listed above show their unit after the value, such as `120 px`, `45 °`, or `2 s`; scales, anchors, opacity, and other ratios have none, and so do input rows and the rows of the other elements, such as `<Path>`. A component prop shows the `unit` its `registerComponent()` schema declares. A number you type may end in its row's unit, such as `120px`. Escape in a field puts the source's value back. A value the row can't take, such as a word in a number row or a number outside the prop's range, shows a message under the row and is not written. **Opacity** takes 0 to 1 and **Font weight** 1 to 1000; sizes, radii, stroke widths, **Font size**, **Max width**, **Start from** and **Playback rate** for images and videos, and a video's **Volume** take 0 or more; an image's or video's **Width** and **Height** take 1 or more, a shape's **Stroke width** 0.1 or more, and **Sides** and **Points** take whole numbers of 3 or more. A color is `#RRGGBB`, `#RRGGBBAA`, or the name of a color of your `<Theme>`, such as `accent`, written as you type it; a name shows no swatch. A menu whose source holds a value that is not one of its choices, such as `fit="fill"`, shows that value until you choose another. **Choose…** writes the file's path relative to the entry file's folder, copying a file from outside that folder into its `assets` folder first. **None** writes an empty path over a written one, and nothing when the prop is left out.

To remove a prop your source writes, so its default applies again, empty its field and press Enter (or leave the field), or hover the row and click the **×** at its end; switches and menus have the **×** too. The attribute goes from the element, a property from its `style={{ … }}`, or, in a row with **Set at**, the attribute from the call, so your component's default applies. The row then shows, dimmed, the value drawn without it. Props an element can't do without, such as a `<Rect>`'s **Width** and **Height**, an `<Image>`'s **Source**, or the **Text** of a `<Text>`, have no **×**, and emptying their field puts the value back, unless the value is set at a call whose parameter has a default written as a plain value, such as `rectWidth={260}` passed to `{ rectWidth = 200 }`: removing it there lets the default apply. So do the props your component's `registerComponent()` schema marks `required: true`, whether they show in the **Component** section or in a row with **Set at**; a component without a schema can have any of its props removed. The same goes for props your source leaves out, locked rows (except one locked because the current scene sets its own value, see [Edit one scene or every scene](/en/docs/editor-scenes/#edit-one-scene-or-every-scene)), rows animated with keyframes, and input rows. For a shared element, what the **×** removes follows the option chosen at the top of the panel, as described in [Edit one scene or every scene](/en/docs/editor-scenes/#edit-one-scene-or-every-scene).

While Celesta reloads after writing a value, the rows stay editable: the field you typed in keeps the keyboard focus, you can go on typing, and a value you commit meanwhile is written once the reload finishes; until then, its row says **Saving…**. Leaving a field commits it, also when you leave it by selecting another layer, clicking an empty part of the preview, moving the playhead, or starting playback: what you typed is written as if you had pressed Enter, and text the row can't take is dropped. When a value is still waiting for the reload, the new selection shows once that value is written. Turning interactive mode off waits the same way: until the value is written, the **Select layers** button shows a spinner and the layer stays selected, and turning the mode on again meanwhile keeps it on with the selection. If the code fails to reload, the waiting values are not written, and their rows say **Not saved: the code failed to reload**. If the preview stops unexpectedly, they say **Not saved: the preview stopped unexpectedly**, and no value is written from the rows until you restart Celesta.

To scrub a number, drag its value or its label left or right. A press becomes a drag once the pointer has moved a few pixels; a click on the value without dragging opens its field to type, and so does Tab or, on a value that has the keyboard focus, Enter. Each pixel changes the value by the prop's step: 0.01 for **Scale**, **Scale X**, **Scale Y**, **Anchor X**, **Anchor Y**, **Playback rate** for images and videos, and a video's **Volume**, 100 for **Font weight** (a font's faces come in weights 100 apart), and for a component prop, the `step` its `registerComponent()` schema declares. A prop without a step changes by 0.01 when its range ends at 1 or below, such as **Opacity**, and by 1 otherwise. Holding Shift makes each step ten times larger. A value stops at the prop's range. A prop your source leaves out starts from the dimmed value its row shows. The preview follows while you drag, including the other layers drawn from the same value, and the value is written once, when you release the mouse. Press Escape before releasing to put everything back without writing; releasing with the value back where it started writes nothing either. Text you typed in the row you scrub gives way to the scrubbed value. Text you typed but haven't committed in another row stays in its field, which keeps the keyboard focus; otherwise pressing a label or a value moves the focus out of the fields, so `⌘ Z` (`Ctrl Z`) right after a scrub undoes it. Rows that are locked or animated with keyframes don't scrub, and neither do input rows, whose value a click opens to type. Nothing scrubs during playback; a click on a value still opens it to type. Dragging a layer on the canvas and scrubbing a row never run together: starting one ends the other without writing.

The number rows of the props file's **Properties** section scrub the same way by their value (their label doesn't drag). Their value is written to the props file once, when you release, and the preview follows after the reload that write starts. When the props file holds a value other than the default, the row shows a ↺ button (**Reset to default**). It removes the prop from the props file, so its default applies.

A value computed from others, such as `width={textWidth + padding * 2}`, stays locked, and the names it reads are listed below its row as indented input rows, such as **textWidth** and **padding**. Each input is traced by the same rules, so a `const` used once, or a prop of your component set at the call (with its own **Set at** line), can be edited there; the others show their lock reason. Inputs are one level deep: an input that is itself an expression is not expanded. A value computed at your component's call, such as `<PriceTag x={left + 8} />`, lists no inputs.

The **Font family**, **Font size**, **Font weight**, and **Color** rows of a `<Text>` follow its `style`, since `style` wins over those props. When `style={{ … }}` sets the value (`fill` for **Color**), the row edits it there. Otherwise the row edits the prop itself, adding `fontSize={48}` beside a `style` that doesn't set it. When `style` is not written as an object, such as `style={mono(20)}`, or a spread in it or on the element could set the value, the row is locked with **May be set by `style`**.

When the element is written inside one of your components and Celesta finds the call that renders it, a **Component** section follows, such as **Component · PriceTag**, with **Set at `<file>`:`<line>`** for that call. While **Edits change** shows at the top of the panel, a line under the section's **Set at** line reads **Writes this call only, whatever Edits change says**: the section's rows write that call under either option chosen at the top of the panel (see [Edit one scene or every scene](/en/docs/editor-scenes/#edit-one-scene-or-every-scene)). It lists the props written at the call in the order they are written, so you can change `label="Sale"` on `<PriceTag>` while a `<Rect>` inside it is selected. A prop a row above already shows with **Set at** is not repeated, and `key`, `ref`, spreads, and children are left out. A number gets a number field, a string a text field, and `true` or `false` a switch. When the component is registered with `registerComponent()`, its schema gives the control and the range instead, a field's `label` names its row (a prop the schema leaves out shows its name as written), a number field with `integer: true` takes whole numbers only, a field with `required: true` can't be removed, and a value of another kind than the schema's is locked. When the schema is typed with your props, as in `ComponentPropertySchema<BadgeProps>`, TypeScript makes you mark each prop the props type requires `required: true`, and only those. A value that is not written plainly is locked with its reason.

**Can’t move** looks at the transform props only. A row of the **Component** section always writes its call, so it changes only the instances that call renders. For a shared element, every other row, a scrub, a drag on the canvas, and a text edited on the canvas write under the option chosen at the top of the panel, as described in [Edit one scene or every scene](/en/docs/editor-scenes/#edit-one-scene-or-every-scene).

### Edit keyframes

Select a layer in interactive mode and open **Properties**. A property driven by a supported `keyframes()` call lists its keys with their local frame, value, and easing. When available, use **Go to** to move the timeline playhead to a key. With playback paused, move to a frame without a key and select **Add at playhead** to insert one at the current value.

Select **Edit** beside a key to change its local frame, value, or the easing of the segment that ends there. **Save** writes the change into the TSX file, reordering keys by frame if needed. You can also **Delete keyframe**, except when it is the last key. These source edits can be undone. For an animation written on a layer shared across scenes, choose **Shared value** to edit the shared animation.

The inspector supports numeric keys written as literal `{ frame, value, easing? }` objects, with an optional named easing, in a direct `keyframes(useCurrentFrame(), [...])` call or a single-use local `const`. For example, with `keyframes` and `useCurrentFrame` imported from `@celesta.studio/react`:

```tsx
const x = keyframes(useCurrentFrame(), [
  { frame: 0, value: 160 },
  { frame: 48, value: 640, easing: 'ease-in-out' },
]);
return <Rect x={x} y={220} width={120} height={120} fill="#3d8fe8" />;
```

Object-valued keys, drift, custom easing functions, and key lists shared across multiple calls remain source-only. If Celesta cannot identify the animation's local clock, it shows the keys but cannot add at the playhead or jump to a key.

You can also edit an animation passed through a component prop. For example, if `Card` passes its `left` prop directly to a `<Rect>` as `x`, write `<Card left={keyframes(useCurrentFrame(), [{ frame: 0, value: 160 }])} />` and select the resulting layer. Celesta edits the keys on that `<Card>` call, regardless of the selected edit scope; other calls to `Card` keep their own values. The scene scan must confirm that the call belongs to one instance. For a passed track, write both the call and its key list inline, without prop spreads. Calls that render multiple instances or pass the value through another component stay source-only.

## Edit text on the canvas

In interactive mode, double-click a `<Text>` in the preview to edit its text where it is drawn, in its own font, size, colors, and wrapping, also when it is rotated, mirrored, or tilted in 3D. A text that isn't selected yet is selected by the first click, and the edit begins as soon as Celesta has read its source. Playback pauses. While you edit, the handles and the cross go and the outline stays; a steady caret in the accent color marks where you type, and a selection is shaded in it.

The preview redraws the text with every key you press, but nothing is written until you commit, and your code is not run meanwhile: what it computes from the text, such as a frame sized to it, keeps its old size until the commit's reload. A text revealed with `visibleCharacters` shows in full while you edit; the reload brings the reveal back.

| Key | What it does |
| --- | --- |
| Arrows, `Home` / `End` | Move the caret; with Shift, select. Up and down keep the caret's column across a shorter line |
| `⌘ A`, `⌘ C`, `⌘ X`, `⌘ V` (`Ctrl` on Windows and Linux) | Select all, copy, cut, and paste. Pasted text is plain, and its line breaks become ordinary ones |
| `Shift Enter` | Start a new line |
| `Enter`, `⌘ Enter` | Commit the edit |
| `Escape` | Leave without writing; the preview shows your source's text again |
| `Tab`, `⌘ Z`, `⌘ Shift Z` | Nothing while you edit; after the commit, one undo restores the whole edit |

While you edit, the keys go to the text: `Space`, `V`, `I`, `O`, and the arrows type or move the caret instead of playing, seeking, or switching modes. **File → New**, **Open…**, **Reload**, **Close**, and **Export** (and their shortcuts) commit the edit first, and **Reload**, **Close**, and quitting wait until it is written, for up to five seconds; `⌘ /` (loop) and **Show problems** leave it running.

Click inside the text to move the caret, drag to select, and Shift-click to extend the selection. A click outside the text's layout box commits the edit and then acts as usual. On a single line without `maxWidth`, the box ends at the last letter, so a click just past it is outside. A click anywhere else in the window, such as in the **Properties** tab or the tool row, commits the edit too, and the keyboard focus stays in what you clicked; the tab's **Text** row stays editable and shows the written text after the commit. Selecting another layer, clearing the selection, turning interactive mode off, moving the playhead, and starting playback also commit.

Japanese and other languages entered through an input method work as in a text field: the text being composed is drawn in the preview, underlined, and the candidate window opens at the caret. While composing, the first Escape goes to the input method and cancels the composition; the next one leaves the edit. Ending the edit in the middle of a composition, such as by clicking outside the text, writes what is shown.

A commit is written the way the **Text** row writes it: into the JSX text or the string where your source states it, into a `const` used once, or at your component's call for a text passed through a prop, such as `<Label text="Sale" />`. A text with line breaks is written as a string, such as `{"Sale\nToday"}`. It is one change, and one undo restores it. A text left as it was, or emptied, writes nothing (a `<Text>` needs its text, so emptying it puts the source's back). The preview keeps the new text after the commit, without flashing the old one, until the reload draws it. When another value is still being written, the commit waits its turn, as a row's does. If the write fails, such as when the file changed since you began, the preview shows the source's text again. The reason shows at the top-left of the preview, until your next click, and in the **Properties** tab.

A double-click doesn't begin an edit on a text Celesta can't write. It shows the reason beside the layer, styled like the label of a drag, until your next click:

| Note | Meaning |
| --- | --- |
| The **Text** row's lock reason, such as **Written as an expression: a + b** | The text is not written plainly in your source, such as a value computed in your code or `<Span>` children; the reasons are listed in [Move layers on the canvas](#move-layers-on-the-canvas) |
| Why the layer's source couldn't be read, such as **Not in this frame** | As the **Layer** section says |
| The code is reloading | The composition is reloading; double-click again when it has finished |
| The text isn’t drawn in this frame | The text is not in the frame shown, or a corner of it is behind the viewer |
| The text is edge-on to the view | The text is turned so far in 3D that it has no area to type in |
| The text can’t be edited here | The **Text** row has nothing Celesta can write |

A double-click on a text you have just committed waits while the commit is written, then shows **The code is reloading** while the composition reloads; once it has, double-click again to edit the new text. If your file changes outside Celesta while you edit, the edit ends without writing, and **The source changed while editing** shows at the top-left of the preview until your next click.

## Undo

Undo (`⌘ Z`, `Ctrl Z`) and redo (`⌘ Shift Z`, `Ctrl Shift Z`) step through the changes Celesta wrote, whether from the canvas, the property rows, or the props file's **Properties** section, in one history that holds up to 100 changes and is cleared when you open another file. Each committed row, switch, menu choice, picked color, chosen file, scrub, removed prop, text edited on the canvas, dragged band or scene end, and **Set timing** is one change. A change that wrote two files, such as a component's call site and the component, is undone and redone as one step. If a file the change wrote was edited elsewhere since, Celesta refuses to undo it rather than overwrite your edit, and neither file changes.
