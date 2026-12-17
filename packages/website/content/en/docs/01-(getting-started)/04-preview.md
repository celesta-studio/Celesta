Choose **File → Open…** to open a React composition (`.tsx`, `.jsx`, `.ts`, or `.js`). Select an asset, track, or clip to inspect its details.

> [!NOTE]
> **Your source is your canvas**
> Edit the composition in your text editor. Celesta previews and exports it; save the source to update the preview.

Compositions reload when you save. You can also choose **File → Reload** to reload manually.

If you overwrite a local audio file referenced by `<Audio src="./score.wav" />`, choose **File → Reload**. Playback and the timeline waveform will reflect the new recording, even if its duration is unchanged.

An image file is read again when it changes. When you overwrite an image, or point an `<Image>`'s `src` at another file, the preview shows the new image from the next frame it draws, such as when you move the playhead or save the composition.

Below the viewer, the current timecode is on the left, the playback and frame navigation controls are in the middle, and **Loop playback** and **Safe areas** are on the right, along with **Select layers** for React compositions. When there is room, **Mark In** and **Mark Out** sit next to the timecode. If you narrow the viewer, use `I` and `O` or the **Mark** menu to set the range.
In the narrowest layout, **Go to Start** and **Go to End** remain in the **Playback** menu.

**Keyboard shortcuts**

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| Create a new project | `⌘ N` | `Ctrl N` |
| Open a project | `⌘ O` | `Ctrl O` |
| Reload the composition | `⌘ R` | `Ctrl R` |
| Play / pause | `Space` | `Space` |
| Step backward / forward | `←` / `→` | `←` / `→` |
| Jump backward / forward one second | `Shift ←` / `Shift →` | `Shift ←` / `Shift →` |
| Jump to the previous / next clip edge | `↑` / `↓` | `↑` / `↓` |
| Go to the start / end | `Home` / `End` | `Home` / `End` |
| Loop playback (the marked range if set) | `⌘ /` | `Ctrl /` |
| Toggle safe areas | `'` | `'` |
| Select layers (React compositions) | `V` | `V` |
| Zoom in / out / fit the timeline | `=` / `-` / `Shift Z` | `=` / `-` / `Shift Z` |
| Clear the export range | `Shift X` | `Shift X` |
| Mark export start / end | `I` / `O` | `I` / `O` |
| Add a review comment | `C` | `C` |

While a field has the keyboard focus, these keys type or move the caret instead: the arrow keys, `Home`, and `End` never move the playhead, even at the start or end of the text, and neither do the matching items of the **Playback** menu. Click outside the field to use them again.

## Listen as you look

Playback synchronizes the picture and audio. Use waveforms and track levels to check timing, mute or solo tracks to isolate a sound, and adjust the preview volume. Drag along the timeline ruler to scrub to a specific moment, or swipe sideways over the tracks to move the playhead back and forth. Pinch over the tracks to zoom the timeline, and hold Option (Alt) while you scroll over them to pan it.

The ruler keeps its tick marks when a timecode won't fit, and shows only complete timecodes. Hover over an abbreviated track name to see the full name.

## Debug guides

`<DebugOverlay />` outlines a safe area, shades the canvas outside it, and marks the center point, and `<DebugBounds>` outlines a group of layers. They appear in the Celesta preview, and in PNG frames and contact sheets exported with `--debug-guides`, but never in a video, so you can leave them in while you work. `useDebugGuides()` tells your own components when guides are drawn.

## Preview warnings

Warnings about the shown frame, such as a font that fell back to another or a term of a model's terms of use, appear in a yellow strip along the bottom of the preview, and the status bar counts them. Once you have read them, close the strip with its **×** button: the warnings it showed are acknowledged and stop being counted. The strip comes back only when a warning you have not acknowledged appears, and then lists just that one, with how many others are acknowledged. **Problems** keeps listing every warning, the acknowledged ones muted, and **Show acknowledged warnings again** brings them all back. Acknowledgements last until you quit Celesta, also when the same project is opened again (such as with **Reload Plugins**); opening another project starts without them. A plugin's notice is recognized by its plugin, the model it describes (the model's name and authors among its notices), and its text: the same model's notice stays acknowledged on a layer you moved or with another motion, and another model with the same terms is warned about again.

## When a scene throws

A scene of `<Scenes>`, `<Series>`, or `<TransitionSeries>` that throws while it renders draws an error card in the preview, with its name, id, and the error, and the rest of the composition keeps playing. **Problems** lists the error with its stack, and the status bar counts it. Exports fail on such a scene instead. See [When a scene throws](/en/docs/motion-toolkit/#when-a-scene-throws).

## Leave review comments

Review a video in Celesta and leave comments where something should change; an agent (or you, later) picks each one up at exactly that place. Comments are in the **Comments** tab beside **Problems**, which counts the open ones.

Move the playhead to the moment, or mark a span with `I` and `O`, select a layer if the comment is about one, and choose **Add comment…** (`C`, or **Mark → Add Comment…**). The comment is on the scene showing there: its time counts from the start of that chapter (`<Composition chapters>`, or the ids of `defineScenes`), so it stays on its scene when earlier scenes get longer or shorter. Choose **Pin**, then click the canvas, to point at a spot. Press `Enter` (or choose **Comment**) to save it; `Shift Enter` starts a new line, and `Escape` cancels.

Each comment is numbered. Its number shows on the timeline ruler, as a square at its first frame with a line to its end for a span, and on the canvas while the playhead is in it, when it has a pin. Click a comment in the list, on the ruler, or on the canvas to go to it: the playhead moves to its first frame and its layer is selected. The selected comment opens its thread, where you can reply and **Resolve** it (or **Reopen** a resolved one). **Show resolved** lists resolved comments too.

Comments are saved in the project folder, one file per comment in `celesta-comments/` beside `celesta.config.json`, so you can commit them with the source. Celesta reloads them when another program changes them, such as an agent resolving one through the MCP server's `list_comments`, `reply_to_comment`, and `resolve_comment` tools. Your name on comments is `git config user.name`, or the `CELESTA_AUTHOR` environment variable.

When a comment's scene is gone (its chapter id was removed or renamed), the comment is kept and marked **Scene "…" no longer exists**. It has no mark on the ruler; clicking it goes to where it last was.

## Edit from the preview

With **Select layers** on, the preview also edits React compositions: select a layer to open the line that wrote it, then move, resize, or retime it on the canvas. Celesta writes each change into your source. See [Edit in the app](/en/docs/editor/).
