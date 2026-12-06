In interactive mode, which **Select layers** turns on (see [Edit in the app](/en/docs/editor/)), a selected layer can be moved, rotated, resized, and scaled, and the result is written into your source. Drag inside the outline to move it, drag a square handle at a corner or an edge to resize it (or scale it, with the **Scale** handles), and drag the handle above the top edge to rotate it (hold Shift to snap to 15°). Rotation and scale turn about the layer's pivot unless you choose **Center**, as described under [Turn about the center or the pivot](#turn-about-the-center-or-the-pivot). You can also type a value into the **Transform** rows below the header of the **Properties** tab and press Enter or leave the field; [Edit properties and text](/en/docs/editor-properties/) describes every row of the tab. One drag or one committed field is one change, even when it writes two files: Celesta replaces only the number it changes and leaves the rest of your formatting and comments as they are, and the preview keeps the selection when it reloads.

Celesta writes a value only where your source states it plainly, on an element written directly in your file, or at the call of the component that element is written in:

- A number such as `x={80}` or `rotation={-12}` is replaced.
- A prop you left out is added, such as `x={140}` on a `<Rect>` with no `x`.
- A prop written as `interpolate(frame, [0, 30, 60], [100, 600, 300])` can be edited on a frame that is one of the listed keyframes, such as 30; the matching output value is changed. The frame is the value `frame` has where the element is written, so a `<Sequence>` between the `useCurrentFrame()` call and the element does not shift it. Between keyframes the field is read-only and shows **Between keyframes at 0 and 30**, with buttons that jump to them. Celesta does not insert keyframes.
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
| May be set by `style` | A font or color row of a `<Text>` whose `style` is not written as an object, or has a spread that could set the value (see [Edit properties and text](/en/docs/editor-properties/)) |
| Rendered `<count>` times from this element | An element in `.map()`, or in one of your components drawn more than once in the frame; editing it would move every copy. For a component, **This scene** can move the selected copy alone when the call that renders it draws it alone (see [Edit one scene or every scene](/en/docs/editor-scenes/)) |
| Can’t tell which frame this animation reads | `frame` could hold more than one frame (each `<Sequence>` or `<FreezeFrame>` around the element gives another), and those frames give different keyframes with the same value |
| This file is outside the project | The value is written in a file outside the entry file's folder, or inside `node_modules`: the element's file, or the call site's for a value set there |
| Couldn’t find this element in the source | The file no longer has the element where the preview found it, such as while a save is still reloading |
| The source has syntax errors | Fix the file first; every field is locked until it parses |

If a file the drag would write changes while you drag, Celesta discards the drag and says so instead of writing over your edit. Dragging on the canvas edits `x`, `y`, `rotation`, and `scale` (or `scaleX` and `scaleY`, when written), the props that hold the layer's size, such as `width`, and `anchorX` and `anchorY`, as described under [Resize with the Size handles](#resize-with-the-size-handles) and [Move the anchor](#move-the-anchor). Skew is not edited.

A layer inside a `<Group>` or `<Stack>` moves with its parent. A child of a `<Stack>` stays editable: its `x` and `y` are offsets from the place the `<Stack>` gives it. Under **Source chain**, each row of **Called from** that is a Celesta element drawing its own layer, such as a `<Group>`, has a **Select** button that selects that layer; a group is outlined as the box around its children, and dragging anywhere inside it moves the whole group. A row of one of your components, such as `<PriceTag>`, has a **Select** button too when the component draws everything in one layer written in your source, such as a `<Group>` around a `<Rect>` and a `<Text>`: it selects that layer, the root of this instance, so dragging moves the whole price tag. A component that draws several layers side by side has no root to select. A `<Stack>` or `<SafeArea>` row has no **Select** button: they are components, and the groups they create are not written in your source.

## Select a whole component instance

To select instances from the canvas rather than from **Source chain**, choose **Instance** in the **Select** [**Layer** | **Instance**] toggle at the start of the canvas tools (see the next section). With **Layer**, the default, a click selects the innermost layer under the pointer, as described above. With **Instance**, a click selects the outermost instance of your components under the pointer: clicking the `<Rect>` of a `<PriceTag>` selects the `PriceTag`'s root `<Group>`, and dragging moves the tag's `<Rect>` and `<Text>` together. For a moment the `<Rect>` is outlined first: Celesta looks up where it was written before it can tell which instance it is in.

- **Double-click** inside the selected instance to go one level in: the outermost instance inside it is selected, or the layer under the pointer when there is none. Double-click a selected text to edit it, as with **Layer**.
- Once you have gone in, a click inside the same instance picks among what it contains, such as another price tag in the same `<Film>`. A click outside it, or on an empty part of the canvas, starts again from the outermost instance.
- **Cmd-click** (macOS) or **Ctrl-click** (Windows and Linux) selects the innermost layer under the pointer, whichever toggle is chosen.
- When the layer's source can't be found, the click selects the layer itself.

An instance's root is edited like any other layer, including **Edits change**: for a `<PriceTag>` that two scenes draw, **This scene** moves only the price tag of the scene you selected it in, by giving `PriceTag` new props written on that scene's call, and **Shared value** moves both.

## Turn about the center or the pivot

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

## Resize with the Size handles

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

## Move the anchor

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
