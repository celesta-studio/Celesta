# Media, audio, fonts, and audio analysis

Media primitives (`Image`, `Video`, `Audio`, `Font`, `Assets`, `frameKeyframes`) from `@celesta.studio/react` and probing/spectrum/ducking helpers from `@celesta.studio/media-utils`.

## Contents

- [Image and animated images](#image-and-animated-images)
- [Video](#video)
- [Audio, fades, and ducking](#audio-fades-and-ducking)
- [Font and Assets](#font-and-assets)
- [Probing media in prepare()](#probing-media-in-prepare)
- [Audio spectrum analysis](#audio-spectrum-analysis)
- [Rational keyframes and frameKeyframes()](#rational-keyframes-and-framekeyframes)

## Image and animated images

`<Image src width? height? fit? startFrom? playbackRate? loop?>` supports PNG, JPEG, WebP, GIF, APNG, PNM, and SVG (up to `16384` px per side, `64M` pixels):

- Omit `width`/`height` for natural size; set one to preserve aspect ratio; set both to stretch, or pass `fit="contain"` (letterboxed) or `fit="cover"` (cropped).
- **Animated GIF / APNG / WebP:** Synced deterministically to the enclosing `<Sequence>` clock. Accepts `startFrom` (seconds, default `0`), `playbackRate` (default `1`), and `loop` (default `true`; `false` holds the final frame). Inside `<Static>`, draws frame 0.
- **SVGs:** Rasterized sharply at display size × transform scale. `var(--x, fallback)` uses its fallback; embedded backgrounds stay unless removed from the SVG.
- **Remote URLs:** `http(s)://` assets download once into the user cache (30 s connection/stall timeout; failed URLs back off for 30 s) and never revalidate unless the URL/query changes.

In the desktop editor, select the image layer in interactive mode to edit
**Start from**, **Playback rate**, and **Loop** under **Properties → Source**.
These settings have no effect on still images.

## Video

| Prop | Notes |
| --- | --- |
| `src` | Entry-relative path, `http(s)://` URL, or `<Assets>` ref. |
| `width`, `height` | Display box in pixels (one preserves aspect ratio; both stretch). No `fit` prop on `<Video>`—wrap in `<Fit>` or use `<MediaFrame>` (`@celesta-plugin/components`) for `contain`/`cover`. |
| `startFrom` | Trim offset in **seconds** into the source file at sequence frame 0 (default `0`). |
| `playbackRate` | Static positive finite number (default `1`). |
| `volume` | Linear gain (`>= 0`) or [keyframes](#rational-keyframes-and-framekeyframes) (default `1`). |
| `muted` | Silences soundtrack (default `false`). |
| `duckGroup`, `duck` | Audio ducking group or ducking rule (see [Ducking](#ducking)). |
| `loop` | Loops picture and audio past file end (default `false`: holds final frame in silence). |

- **`<Video>` plays its own audio stream.** Never add a separate `<Audio>` with the same `src` unless `<Video muted>` is set.
- **HDR input:** PQ/HLG and BT.2020 videos are automatically tone-mapped to SDR sRGB (203-nit reference white maps to ~50% SDR white). `preloadMedia()` reports `video.hdr` (`'pq' | 'hlg'`).
- **10-bit decoding:** The FFmpeg plugin can send supported 10-bit 4:2:0 SDR/HDR footage as P010 for GPU preview and export. Set `CELESTA_DECODE_YUV=0` before starting Celesta to compare against the plugin's RGBA decode path. CPU export and the SDR output format are unchanged.

## Audio, fades, and ducking

| Prop | Notes |
| --- | --- |
| `src` | Any audio or video file decodable by installed media plugins. |
| `startFrom` | Seconds into the source file (default `0`). |
| `playbackRate` | Positive number or [keyframes](#rational-keyframes-and-framekeyframes) (default `1`). |
| `pitch` | Semitones `-24`…`24`, number or keyframes (default `0`; `<Audio>` only). |
| `preservePitch` | `false` (default): rate shifts pitch; `true`: rate changes speed only and `pitch` alone transposes (`<Audio>` only). |
| `volume` | Linear gain or keyframes (default `1`). |
| `fadeIn`, `fadeOut` | Linear amplitude ramps in **seconds** at the audible edges of the enclosing `<Sequence>` (default `0`; `<Audio>` only). Timed on the timeline, unaffected by `loop`/`playbackRate`, and multiplied with `volume` and `duck`. |
| `muted`, `loop` | Booleans (defaults `false`). |
| `duckGroup`, `duck` | See below. |

```tsx
<Sequence durationInFrames={300}>
  <Audio src="./bgm.wav" volume={0.6} fadeIn={1.5} fadeOut={3} duck={{ under: 'voice' }} />
</Sequence>
```

After overwriting a local `<Audio>` file at the same path, choose **File → Reload** in the desktop editor to refresh playback and the timeline waveform. You can keep the same `src` even when the replacement has the same duration.

### Ducking

Assign foreground clips a `duckGroup` (`<Dialogue>` voices automatically belong to `"voice"` unless overridden or `null`) and give background `<Audio>` or `<Video>` clips `duck`:

```tsx
<Audio src="./narration.wav" duckGroup="voice" />
<Video src="./gameplay.mp4" duck={{ under: ['voice', 'sfx'], to: { db: -12 }, attack: 0.15, release: 0.4, holdGap: 0.6 }} />
```

- `duck.under`: group name or `string[]`.
- `duck.to`: target multiplier `0`–`1` (default `0.3`) or `{ db }` (`<= 0`).
- `duck.attack` (`0.15` s), `duck.release` (`0.4` s), `duck.holdGap` (`0.6` s: silences shorter than `holdGap` or `attack + release` stay ducked without pumping).
- Programmatic helpers from `@celesta.studio/media-utils`: `duckEnvelope(intervals, duck, { origin? })`, `checkDuckGroup(name)`, `resolveDuck(duck)`, and `duckGroups(clips)`.

## Font and Assets

Declare `<Font>`, `<Character>`, and reusable media refs inside `<Assets>` outside `<Sequence>`s so they remain active across the whole composition:

```tsx
<Assets>
  <Font src="./fonts/Inter-Bold.woff2" />
  <Font google="Noto Sans JP" weights={[500, 700]} text={allRenderedStrings.join('')} />
</Assets>
```

- `<Font src>` loads `.ttf`, `.otf`, `.woff`, `.woff2`, or `.css` `@font-face` stylesheets. Reference font files by their **internal family name** (not filename), and stylesheet faces by the CSS rule's `font-family` (a stylesheet family hides any OS-installed family of the same name).
- `<Font google="Family" weights={[400, 700]} subsets?={[…]} text?="…">`: downloads and caches Google Fonts faces offline. For CJK fonts, pass `text` (every character rendered in the video, mutually exclusive with `subsets`) to fetch one small subset per weight. `googleFont(family, options)` returns the stylesheet URL for `measureText({ fonts })` in `prepare()`.

## Probing media in prepare()

```tsx
import { mediaDurationInFrames, preloadMedia } from '@celesta.studio/media-utils';

let clipFrames = 150;
export async function prepare() {
  const info = await preloadMedia('./media/walk.mp4');
  clipFrames = mediaDurationInFrames(info, 30) ?? clipFrames; // rounds up (Math.ceil)
}
```

`preloadMedia(src)` returns `{ src, durationSeconds?, video?: { width, height, codec?, frameRate?, durationSeconds?, color?, hdr? }, audio: [{ codec?, sampleRate?, channels?, durationSeconds? }], animation?: { frameCount, durationSeconds } }`.

## Audio spectrum analysis

Decode and FFT-analyze audio once in `prepare()`, then sample deterministically per frame during render:

```tsx
import { loadAudioSpectrum, useAudioSpectrum } from '@celesta.studio/media-utils';
import type { AudioSpectrum } from '@celesta.studio/media-utils';

let spectrum: AudioSpectrum;
export async function prepare() {
  spectrum = await loadAudioSpectrum('./music.mp3', {
    bands: 32, scale: 'log', smoothing: { attack: 0.01, release: 0.2 },
  });
}

function Visualizer() {
  const { bands, rms } = useAudioSpectrum(spectrum); // bands: 0..1[], rms: linear
  return <>{bands.map((v, i) => <Rect key={i} x={i * 24} y={500} width={18} height={4 + v * 300} anchorY={1} fill="#4DD6FF" />)}</>;
}
```

- Options: `fftSize` (`2048`), `bands` (`32`), `scale` (`'log' | 'linear' | 'mel'`), `minFrequency` (`20`), `maxFrequency` (`16000`), `minDecibels` (`-80`), `maxDecibels` (`'auto'` or fixed dB ceiling), `smoothing` (seconds or `{ attack, release }`), `hopSeconds` (`1/240`).
- Non-hook helpers: `spectrumAt(spectrum, seconds)` and `analyzeAudioSpectrum({ sampleRate, samples }, options)`.

## Rational keyframes and frameKeyframes()

Audio props (`volume`, `playbackRate`, `pitch`) accept static numbers or keyframe curves timed from the innermost `<Sequence>` start. Always build them with `frameKeyframes(keys, { fps, origin? })` from `@celesta.studio/react`:

```tsx
const { fps } = useVideoConfig();
<Audio src="./bgm.wav" volume={frameKeyframes([
  { frame: 25, value: 0.8 },
  { frame: 30, value: 0.25, easing: 'ease-out' },
  { frame: 90, value: 0.25 },
  { frame: 95, value: 0.8, easing: 'ease-in' },
], { fps })} />
```

- Pass `origin` (the sequence's start frame on the outer timeline) when key `frame` numbers are written in composition frames rather than sequence-local frames.
- Two keys at the same `frame` create an instant step cut (a third throws). Boundary values clamp before the first and after the last key. `easing` uses kebab-case names (`'linear'`, `'ease-in-out-cubic'`, etc.).
