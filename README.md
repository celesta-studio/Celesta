<p align="center">
  <img src="docs/assets/readme/celesta-icon.png" width="128" height="128" alt="Celesta app icon">
</p>

<h1 align="center">Celesta</h1>

<p align="center">
  <strong>Motion, written down.</strong><br>
  Write video as React components in your own editor. Preview it frame by
  frame, adjust it in code or on the canvas, and export MP4, transparent MOV or
  WebM, GIF, or stills.
</p>

<p align="center">
  <a href="https://celesta.natsuneko.cat/en/#playground"><strong>Try in Browser</strong></a> ·
  <a href="https://github.com/celesta-studio/Celesta/releases/latest">Download</a> ·
  <a href="https://celesta.natsuneko.cat/en/docs/">Documentation</a> ·
  <a href="https://celesta.natsuneko.cat/ja/docs/">日本語</a> ·
  <a href="https://celesta.natsuneko.cat/en/showcase/">Showcase</a>
</p>

<p align="center">
  <a href="https://github.com/celesta-studio/Celesta/releases/latest"><img src="https://img.shields.io/github/v/release/celesta-studio/Celesta?style=flat-square" alt="Latest release"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square" alt="License: MIT OR Apache-2.0"></a>
</p>

https://github.com/user-attachments/assets/df585cd3-26a1-4d35-aaff-e36eea4e7d14

<p align="center">
  <a href="examples/reel/film.tsx"><em>Reel</em></a>, made with Celesta by Claude Opus 5.5.
  More in the <a href="docs/gallery.md">gallery</a> and the
  <a href="https://celesta.natsuneko.cat/en/showcase/">showcase</a>, where you can edit each one live.
</p>

## Every frame is a function call

A Celesta video is a React component. `useCurrentFrame()` gives you a number;
everything on screen is ordinary React and TypeScript from there.

```tsx
import {
  Composition, interpolate, Rect, Sequence, Text, useCurrentFrame,
} from '@celesta.studio/react';

function Title() {
  const frame = useCurrentFrame();
  const opacity = interpolate(frame, [0, 30], [0, 1], { extrapolateRight: 'clamp' });

  return (
    <Text
      x={960} y={540}
      anchorX={0.5} anchorY={0.5}
      opacity={opacity}
      style={{
        fontFamily: 'sans-serif',
        fontSize: 96,
        fill: { type: 'solid', color: '#ffffff' },
        align: 'center',
      }}
    >
      Hello, Celesta.
    </Text>
  );
}

export default function Root() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={150}>
      <Rect width={1920} height={1080} fill="#17233d" />
      <Sequence from={15} durationInFrames={135}>
        <Title />
      </Sequence>
    </Composition>
  );
}
```

Open the file in Celesta. The preview reloads every time you save, and
**Export…** writes the video.

## Why Celesta

- **Open source, with no fees.** Celesta is MIT OR Apache-2.0. There are no
  seats to buy and no per-render charges, for individuals or companies.
- **A native renderer, not a browser.** A Rust engine draws every frame on the
  GPU (wgpu). There is no headless browser to install, launch, or screenshot.
- **Edit in code or on the canvas.** Write and change scenes by hand in your
  own editor, and the preview reloads each time you save. Or move, rotate,
  resize, or retype a layer in the desktop app, or change its props in the
  Properties tab, and Celesta writes the change back into the same source, with
  undo. Either way, your code stays the one source of truth.
- **Hear it while you work.** Play with synchronized audio, scrub, or step
  frame by frame, and inspect layers and tracks.
- **Characters that talk.** Combine image or PSD portraits and VRM avatars with
  lip sync, blinking, subtitles, and voices from recordings or speech engines
  such as VOICEVOX and AivisSpeech.
- **Made for AI agents.** An Agent Skill teaches Claude Code, Codex, and other
  agents the API, and the bundled MCP server lets them inspect scenes, render
  frames, and export video.
- **Runs where you work.** A desktop app for macOS (Apple Silicon) and Windows
  (x64), a browser playground, a headless CLI for macOS, Windows, and Linux,
  and a Linux container.

## How Celesta compares

Several good tools turn code into video. This is how they differ, as each
project describes itself (checked December 2026; see each project for current
details).

| | **Celesta** | [Remotion](https://www.remotion.dev/) | [raea](https://github.com/shinyobjectz/raea) | [fframes](https://github.com/dmtrKovalenko/fframes) |
| --- | --- | --- | --- | --- |
| You write | React and TypeScript | React and TypeScript | React and TypeScript | Rust |
| Frames are drawn by | Native GPU renderer (Rust, wgpu) | Headless Chromium, encoded with FFmpeg | Native GPU renderer (Rust) | Skia on the GPU (Rust) |
| License | MIT OR Apache-2.0 | [Remotion License](https://www.remotion.dev/docs/license): free for individuals and companies of up to 3 people; a paid company license above that | FSL-1.1-ALv2: no use in a competing product; each version becomes Apache-2.0 after two years | MIT |
| Visual editing | Desktop app; canvas edits are written back to the same source you edit by hand | Remotion Studio | Desktop app with chat and a timeline | Preview window and editor |

Choose **Remotion** if your scenes depend on HTML, CSS, and browser libraries,
or you want its large ecosystem, cloud rendering, and embeddable player.
Choose **raea** for 3D scenes and an app with a built-in chat. Choose **fframes** if you
would rather write your videos in Rust.

Celesta draws its own layers rather than a web page, so HTML, CSS, and DOM
libraries do not carry over: scenes use Celesta's text, shape, media, and layout
components instead. If you are moving from Remotion, keep your components'
frame math and data, and follow
[Your first scene in Celesta, coming from Remotion](https://celesta.natsuneko.cat/en/docs/remotion-migration/).

## Get started

**In your browser.** Open the
[playground](https://celesta.natsuneko.cat/en/#playground)
([日本語](https://celesta.natsuneko.cat/ja/#playground)) or edit a project in
the [showcase](https://celesta.natsuneko.cat/en/showcase/). Browser previews
are silent; use the desktop app for synced audio, PSD portraits, and full
native export.

**On your desktop.**

1. [Download and install Celesta](https://celesta.natsuneko.cat/en/docs/installation/)
   for macOS (Apple Silicon) or Windows (x64). The packages include the React
   runtime, Node.js, and media plugins, so there is nothing else to install.
2. Choose **File › Create New Project…**, pick a template, and select a folder.
3. Edit the generated `film.tsx` in your text editor. Save to reload the
   preview, then choose **Export…** to write a video.

**On a Linux server.** Download the `Celesta-<version>-linux-x64.tar.gz`
CLI/exporter archive from [Releases](https://github.com/celesta-studio/Celesta/releases/latest),
or use the [headless container](packaging/linux/README.md). See
[Headless Linux rendering](https://celesta.natsuneko.cat/en/docs/headless-linux/).

| Next step | Guide |
| --- | --- |
| Start a project or use a template | [Create a project](https://celesta.natsuneko.cat/en/docs/create-project/) |
| Write your first scene | [React compositions](https://celesta.natsuneko.cat/en/docs/react-compositions/) |
| Play, scrub, and inspect | [Preview](https://celesta.natsuneko.cat/en/docs/preview/) |
| Export video or check frames from the CLI | [Export](https://celesta.natsuneko.cat/en/docs/export/) |
| Find components and hooks | [API reference](https://celesta.natsuneko.cat/en/docs/reference/) |
| Resolve setup or rendering problems | [Troubleshooting](https://celesta.natsuneko.cat/en/docs/troubleshooting/) |

## Use with AI agents

Install the [Celesta Agent Skill](skills/celesta) to teach coding agents such
as Claude Code and Codex to write, inspect, and export compositions. Add the
[Celesta from Remotion skill](skills/celesta-from-remotion) to port an existing
Remotion project:

```sh
npx skills add celesta-studio/Celesta --skill celesta --skill celesta-from-remotion
```

The desktop packages also ship `Celesta-mcp`, an MCP server for project
initialization, scene inspection, PNG frame and contact-sheet rendering, video
export, and documentation matching the installed version. Register it with
Claude Code on macOS:

```sh
claude mcp add celesta -- /Applications/Celesta.app/Contents/MacOS/Celesta-mcp
```

On Windows, register `Celesta-mcp.exe` from the install folder. Plugins can
ship their own Agent Skills too: `celesta skills sync` (`Celesta-cli` in the
desktop packages) copies those of a project's plugins next to it. See the
[skill setup guide](skills/celesta/references/setup.md) for runtime setup and
[inspection tools](skills/celesta/scripts) for checks without the GUI.

## Contributing

Celesta is in active development. Bug reports, ideas, and pull requests are
welcome.

- [Open an issue](https://github.com/celesta-studio/Celesta/issues) for a bug,
  with your operating system, the steps to reproduce it, and any error message.
- Use [GitHub Discussions](https://github.com/celesta-studio/Celesta/discussions)
  for questions, feature ideas, or to share what you made.
- Read [CONTRIBUTING.md](CONTRIBUTING.md) to build from source, run the checks,
  and find your way around the repository.

## License

Celesta's own source code, and its executables, are licensed under
[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). Video and audio are read and
written by separate media plugins under their own licenses: the bundled FFmpeg
plugin is LGPL, and the optional H.264 encoder `ffmpeg-x264` is GPL.
See [Licensing](docs/licensing.md) for the details.
