Select a layer with **Select layers** on (see [Edit in the app](/en/docs/editor/)), and the **Properties** tab lists its props. Change one by typing, scrubbing, or choosing from a menu, and Celesta writes it into your source. You can also edit the text of a `<Text>` directly on the canvas.

## Edit properties

Below the header, the **Properties** tab lists the selected element's props in sections, one row per prop, in the order the element declares them. Every Celesta element starts with **Transform**: X, Y, Rotation, Scale (Scale X and Scale Y instead when your source writes either), Anchor X, Anchor Y, and Opacity. The sections after it depend on the element:

| Element | Sections after Transform |
| --- | --- |
| `<Rect>` | **Size** (Width, Height, Corner radius), **Appearance** (Fill, Stroke, Stroke width) |
| `<Text>` | **Text** (Text, Font family, Font size, Font weight, Color), **Layout** (Max width) |
| `<Image>` | **Source** (Source), **Size** (Width, Height, Fit) |
| `<Video>` | **Source** (Source, Start from, Playback rate, Loop), **Size** (Width, Height), **Audio** (Volume, Muted) |
| `<Group>` | — (**Transform** only) |
| `<Ellipse>`, `<Heart>` | **Size** (Width, Height), **Appearance** (Fill, Stroke, Stroke width) |
| `<Circle>` | **Size** (Radius), **Appearance** as for `<Ellipse>` |
| `<Triangle>` | **Size** (Width, Height, Apex, Corner radius), **Appearance** as for `<Ellipse>` |
| `<Polygon>` | **Size** (Radius, Sides, Corner radius), **Appearance** as for `<Ellipse>` |
| `<Star>` | **Size** (Radius, Points, Inner ratio, Corner radius), **Appearance** as for `<Ellipse>` |
| `<Pie>` | **Size** (Radius, Start angle, End angle, Corner radius), **Appearance** as for `<Ellipse>` |

Other elements, such as `<Path>`, `<Line>`, `<Arrow>`, and `<Mask>`, show only X, Y, Rotation, and Scale (or Scale X and Scale Y) under **Transform**.

Click a section's header to collapse it, and again to expand it; with the header focused (Tab), Space or Enter does the same. Sections collapse the same way in the **Inspector** and **React Preview** tabs. A collapsed section stays collapsed while you select other layers, until you quit Celesta.

Long field labels wrap to two lines so values and controls stay aligned without widening the right pane. Hover over a shortened label to read it in full.

Each row writes its prop where your source states it plainly, by the rules in [Move, rotate, and resize layers](/en/docs/editor-transform/): on the element, at the call of your component (the row then shows **Set at `<file>`:`<line>`**), or in a `const` used once. Strings, `true` and `false`, and the text of a `<Text>` are written like numbers, and a string keeps the quotes it was written with. Anything else is locked with its reason, as on the canvas. A prop your source leaves out shows, dimmed, the value it is drawn with: the default of your component's parameter when the prop is one, otherwise the value the layer received, or the element's own default. Entering a value adds the prop.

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

The rows of the built-in elements listed above show their unit after the value, such as `120 px`, `45 °`, or `2 s`; scales, anchors, opacity, and other ratios have none, and so do input rows and the rows of the other elements, such as `<Path>`. A component prop shows the `unit` its `registerComponent()` schema declares. A number you type may end in its row's unit, such as `120px`. Escape in a field puts the source's value back. A value the row can't take, such as a word in a number row or a number outside the prop's range, shows a message under the row and is not written. **Opacity** takes 0 to 1 and **Font weight** 1 to 1000; sizes, radii, stroke widths, **Font size**, **Max width**, and a video's **Start from**, **Playback rate**, and **Volume** take 0 or more; an image's or video's **Width** and **Height** take 1 or more, a shape's **Stroke width** 0.1 or more, and **Sides** and **Points** take whole numbers of 3 or more. A color is `#RRGGBB`, `#RRGGBBAA`, or the name of a color of your `<Theme>`, such as `accent`, written as you type it; a name shows no swatch. A menu whose source holds a value that is not one of its choices, such as `fit="fill"`, shows that value until you choose another. **Choose…** writes the file's path relative to the entry file's folder, copying a file from outside that folder into its `assets` folder first. **None** writes an empty path over a written one, and nothing when the prop is left out.

To remove a prop your source writes, so its default applies again, empty its field and press Enter (or leave the field), or hover the row and click the **×** at its end; switches and menus have the **×** too. The attribute goes from the element, a property from its `style={{ … }}`, or, in a row with **Set at**, the attribute from the call, so your component's default applies. The row then shows, dimmed, the value drawn without it. Props an element can't do without, such as a `<Rect>`'s **Width** and **Height**, an `<Image>`'s **Source**, or the **Text** of a `<Text>`, have no **×**, and emptying their field puts the value back, unless the value is set at a call whose parameter has a default written as a plain value, such as `rectWidth={260}` passed to `{ rectWidth = 200 }`: removing it there lets the default apply. So do the props your component's `registerComponent()` schema marks `required: true`, whether they show in the **Component** section or in a row with **Set at**; a component without a schema can have any of its props removed. The same goes for props your source leaves out, locked rows (except one locked because the current scene sets its own value, see [Edit one scene or every scene](/en/docs/editor-scenes/)), rows animated with keyframes, and input rows. For a shared element, what the **×** removes follows the option chosen at the top of the panel, as described in [Edit one scene or every scene](/en/docs/editor-scenes/).

While Celesta reloads after writing a value, the rows stay editable: the field you typed in keeps the keyboard focus, you can go on typing, and a value you commit meanwhile is written once the reload finishes; until then, its row says **Saving…**. Leaving a field commits it, also when you leave it by selecting another layer, clicking an empty part of the preview, moving the playhead, or starting playback: what you typed is written as if you had pressed Enter, and text the row can't take is dropped. When a value is still waiting for the reload, the new selection shows once that value is written. Turning interactive mode off waits the same way: until the value is written, the **Select layers** button shows a spinner and the layer stays selected, and turning the mode on again meanwhile keeps it on with the selection. If the code fails to reload, the waiting values are not written, and their rows say **Not saved: the code failed to reload**. If the preview stops unexpectedly, they say **Not saved: the preview stopped unexpectedly**, and no value is written from the rows until you restart Celesta.

To scrub a number, drag its value or its label left or right. A press becomes a drag once the pointer has moved a few pixels; a click on the value without dragging opens its field to type, and so does Tab or, on a value that has the keyboard focus, Enter. Each pixel changes the value by the prop's step: 0.01 for **Scale**, **Scale X**, **Scale Y**, **Anchor X**, **Anchor Y**, and a video's **Playback rate** and **Volume**, 100 for **Font weight** (a font's faces come in weights 100 apart), and for a component prop, the `step` its `registerComponent()` schema declares. A prop without a step changes by 0.01 when its range ends at 1 or below, such as **Opacity**, and by 1 otherwise. Holding Shift makes each step ten times larger. A value stops at the prop's range. A prop your source leaves out starts from the dimmed value its row shows. The preview follows while you drag, including the other layers drawn from the same value, and the value is written once, when you release the mouse. Press Escape before releasing to put everything back without writing; releasing with the value back where it started writes nothing either. Text you typed in the row you scrub gives way to the scrubbed value. Text you typed but haven't committed in another row stays in its field, which keeps the keyboard focus; otherwise pressing a label or a value moves the focus out of the fields, so `⌘ Z` (`Ctrl Z`) right after a scrub undoes it. Rows that are locked or animated with keyframes don't scrub, and neither do input rows, whose value a click opens to type. Nothing scrubs during playback; a click on a value still opens it to type. Dragging a layer on the canvas and scrubbing a row never run together: starting one ends the other without writing.

The number rows of the props file's **Properties** section scrub the same way by their value (their label doesn't drag). Their value is written to the props file once, when you release, and the preview follows after the reload that write starts. When the props file holds a value other than the default, the row shows a ↺ button (**Reset to default**). It removes the prop from the props file, so its default applies.

A value computed from others, such as `width={textWidth + padding * 2}`, stays locked, and the names it reads are listed below its row as indented input rows, such as **textWidth** and **padding**. Each input is traced by the same rules, so a `const` used once, or a prop of your component set at the call (with its own **Set at** line), can be edited there; the others show their lock reason. Inputs are one level deep: an input that is itself an expression is not expanded. A value computed at your component's call, such as `<PriceTag x={left + 8} />`, lists no inputs.

The **Font family**, **Font size**, **Font weight**, and **Color** rows of a `<Text>` follow its `style`, since `style` wins over those props. When `style={{ … }}` sets the value (`fill` for **Color**), the row edits it there. Otherwise the row edits the prop itself, adding `fontSize={48}` beside a `style` that doesn't set it. When `style` is not written as an object, such as `style={mono(20)}`, or a spread in it or on the element could set the value, the row is locked with **May be set by `style`**.

When the element is written inside one of your components and Celesta finds the call that renders it, a **Component** section follows, such as **Component · PriceTag**, with **Set at `<file>`:`<line>`** for that call. While **Edits change** shows at the top of the panel, a line under the section's **Set at** line reads **Writes this call only, whatever Edits change says**: the section's rows write that call under either option chosen at the top of the panel (see [Edit one scene or every scene](/en/docs/editor-scenes/)). It lists the props written at the call in the order they are written, so you can change `label="Sale"` on `<PriceTag>` while a `<Rect>` inside it is selected. A prop a row above already shows with **Set at** is not repeated, and `key`, `ref`, spreads, and children are left out. A number gets a number field, a string a text field, and `true` or `false` a switch. When the component is registered with `registerComponent()`, its schema gives the control and the range instead, a field's `label` names its row (a prop the schema leaves out shows its name as written), a number field with `integer: true` takes whole numbers only, a field with `required: true` can't be removed, and a value of another kind than the schema's is locked. When the schema is typed with your props, as in `ComponentPropertySchema<BadgeProps>`, TypeScript makes you mark each prop the props type requires `required: true`, and only those. A value that is not written plainly is locked with its reason.

**Can’t move** looks at the transform props only. A row of the **Component** section always writes its call, so it changes only the instances that call renders. For a shared element, every other row, a scrub, a drag on the canvas, and a text edited on the canvas write under the option chosen at the top of the panel, as described in [Edit one scene or every scene](/en/docs/editor-scenes/).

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
| The **Text** row's lock reason, such as **Written as an expression: a + b** | The text is not written plainly in your source, such as a value computed in your code or `<Span>` children; the reasons are listed in [Move, rotate, and resize layers](/en/docs/editor-transform/) |
| Why the layer's source couldn't be read, such as **Not in this frame** | As the **Layer** section says |
| The code is reloading | The composition is reloading; double-click again when it has finished |
| The text isn’t drawn in this frame | The text is not in the frame shown, or a corner of it is behind the viewer |
| The text is edge-on to the view | The text is turned so far in 3D that it has no area to type in |
| The text can’t be edited here | The **Text** row has nothing Celesta can write |

A double-click on a text you have just committed waits while the commit is written, then shows **The code is reloading** while the composition reloads; once it has, double-click again to edit the new text. If your file changes outside Celesta while you edit, the edit ends without writing, and **The source changed while editing** shows at the top-left of the preview until your next click.
