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

## What This scene writes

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

## What Shared value writes

A value written on the element is written there, as without the choice: every scene changes, including one that sets its own value for another prop. For a prop of your component that the current scene's call leaves out, the row shows and edits the parameter's default, such as `rectWidth = 200` in `{ label, rectWidth = 200 }`, without **Set at**; a parameter without a default gets one, such as `{ label, rectWidth = 240 }`, and its row shows the element's default, dimmed. The calls that pass the prop keep their value, and the line names their scenes. Only such a value spares the scenes that set their own: when every row of the element is a prop of your component, the timeline bands and the header's **Shared** row leave those scenes out; otherwise they show every instance.

When the current scene's call passes the prop itself, such as `rectWidth={260}` on Price's `<PriceTag>` (a call that leaves the prop out never does, even when something above the element overrides the value the preview draws), an edit of the shared value would change the other scenes but not this one. The row shows this scene's value, the one the preview draws, with its **Set at** line naming the call, and is locked with **This scene sets its own `rectWidth`**; dragging the layer, scrubbing the row, and editing the text on the canvas are locked for that prop too. When the call writes its value plainly, such as `rectWidth={260}`, you can edit the shared value from this scene: hover the row and click its **×**, whose tooltip reads **Use the shared value**. It removes the attribute from the call, and the row then shows the shared value and edits it. A value the call computes, such as `rectWidth={size * 2}`, has no **×**, nor does a prop the element can't do without whose parameter has no default written as a plain value; edit the shared value from a scene whose call leaves the prop out. To change this scene's value instead, choose **This scene**.

## When an option can't be chosen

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

## Removing a value

Under **This scene**, a row whose value is passed at the current scene's call has the **×**, whose tooltip reads **Use the shared value**: it removes the attribute from the call, so the scene uses the shared value again. A value written on the element has no **×** under **This scene**, since removing it would reach every scene, and emptying its field puts the value back. Under **Shared value**, a value written on the element is removed as usual, a row this scene sets itself, with the value written plainly at the call, has the **×** with **Use the shared value** too, which removes the attribute from the call, and a parameter's default has no **×**. The **Component** section is outside the choice: its rows write and remove at the call, as before.

## Dragging, scrubbing, and editing text

While you drag a layer, the label beside it has a second line, **Edits change this scene** (**Edits change this `<PriceTag>` only** when the scene calls the component more than once) or **Edits change the shared value**, and the header says the same under the element's name. A drag, a scrub, and a text edited on the canvas write under the option in effect when they began. One that this option would refuse doesn't begin: the canvas offers no handle for a prop it can't write, and no size handles when it can't write one of the layer's size props (the **Size** toggle's warning then names that prop and the reason, such as **Width: This scene sets its own `rectWidth`**), and a scrub or a double-click shows the reason instead, as a locked row does. If that option is disabled by the time you release or commit, the edit is refused with the reason instead of being written under the other one. A refused text edit stays open, with the reason at the top-left of the preview, so you can choose an option and press Enter again; selecting another layer, moving the playhead, starting playback, or a **File** command ends it without writing.

## While the scenes are scanned

Until the scan described in [See what an edit changes](/en/docs/editor/#see-what-an-edit-changes) answers, **Edits change** is followed by its state instead of the tabs:

| Line | Meaning |
| --- | --- |
| Scanning scenes… | The scan has not finished yet |
| Couldn’t scan scenes: `<error>` | The composition failed on some frame during the scan |
| Not found in the scene scan | The scan did not see this element |
| The scenes are not scanned | No scan runs for the composition |

Meanwhile, a value set at the call, in a row with **Set at** or in the **Component** section, is written at the call, as without the choice, unless you chose **Shared value** for the element earlier. Any other value committed in a row waits while the scan runs, with **Scanning scenes…** under the row, and is written when the scan finishes. If you chose an option for the element before, it is written under that option. Otherwise you didn't see the options when you committed it, so it is written only if the option in effect when the scan finishes is **This scene**; when **This scene** is disabled by then, it is not written to the shared value but refused with **The scenes were scanned while editing; edit again**. Selecting another layer, or turning interactive mode off, doesn't wait for the scan: the waiting values are not written, and **Not saved: the scenes were still being scanned** shows at the top-left of the preview until your next click. When no scan is running (the scan failed, the element was not found, or the scenes are not scanned), such a value is refused with the line's text.

A drag, a scrub, or a text edit never waits for the scan. One that would write such a value doesn't begin while the line shows anything but the tabs, and says why with the line's text; one already under way is refused with it when you release or commit. One that began while the scenes were being scanned, writing a value set at the call, and ends after the scan found the element shared, is refused with **The scenes were scanned while editing; edit again**, since you didn't see the options when you began.
