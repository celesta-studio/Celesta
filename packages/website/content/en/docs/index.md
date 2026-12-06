Celesta is a code-first video editor. You write a video as React components in TypeScript, preview it in the Celesta desktop app, and export it as an MP4. Because the video is source code, you can keep it in Git, reuse components across scenes, and build scenes from data.

## How it works

1. **Write a composition.** A composition is a React component that sets the video's size, frame rate, and length, and draws layers such as text, shapes, images, and video. You write it in your own text editor.
2. **Preview it in the app.** Celesta reloads the preview each time you save. Play and scrub through it to check the picture and the sound. You can also select a layer to open the line that wrote it, or drag it on the canvas, and Celesta writes the change into your source.
3. **Export.** Write an MP4 from the app or the command line. Transparent video, animated GIFs, the soundtrack alone, and still frames are available too.

This composition draws a five-second title card. `useCurrentFrame()` returns the number of the frame being drawn, and the title's opacity is computed from it, so the title fades in over the first second.

```tsx file=examples/first-scene.tsx title="first-scene.tsx"
```

## Start here

Read these chapters in order:

1. [Install Celesta](/en/docs/installation/): download the app for macOS or Windows. Everything needed to preview and export is included.
2. [Make your first video](/en/docs/first-video/): create a project from a template, change one line, and export an MP4, without writing code.
3. [Your first React composition](/en/docs/react-compositions/): write the title card above and learn how a composition is put together.
4. [Preview your work](/en/docs/preview/): playback, shortcuts, and checking your work in the app.

Then continue with the guides, starting with [Frames, timing & animation](/en/docs/animation/).

If you already use Remotion, read [Your first scene in Celesta, coming from Remotion](/en/docs/remotion-migration/) after installing. To render on a server without a display, see [Headless Linux rendering backend](/en/docs/headless-linux/).

## How these docs are organized

| Section | Contents |
| --- | --- |
| Getting started | Install the app, make a first video and a first composition, preview, and set up a project |
| Guides | Animation, scenes, layout and effects, text, media, dialogue, data, and export |
| Edit in the app | Select layers on the canvas and write your edits back into the source |
| Reference | The components, hooks, and functions of every Celesta package |
| Packages | Optional packages for math, code, speech synthesis, Lottie, and synthesized sound |
| More | Examples, plugins, troubleshooting, building from source, and headless Linux |

Celesta is open source under the MIT or Apache-2.0 license. The desktop app runs on macOS and Windows. On Linux, [build it from source](/en/docs/build-from-source/) or use the headless command-line tools.
