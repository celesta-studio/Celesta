# Seamless loops (Shorts, TikTok, Reels)

In a seamless loop, **frame `N` (`durationInFrames`, one past the last rendered frame) evaluates to the exact same visual state and velocity as frame `0`**, and audio crosses the boundary without clicks or AAC encoder silence smear.

## Contents

- [Fix loop length to integer beats and bars](#fix-loop-length-to-integer-beats-and-bars)
- [Periodic motion formulas](#periodic-motion-formulas)
- [Seam rules for sequences, noise, and video](#seam-rules-for-sequences-noise-and-video)
- [Seamless loop audio](#seamless-loop-audio)
- [Check the loop](#check-the-loop)

## Fix loop length to integer beats and bars

Choose a BPM where `BEAT = (FPS * 60) / BPM` is an exact integer (at 30 fps: `60`, `75`, `90`, `100`, `120`, `150`; at 60 fps: also `72`, `80`, `144`) and `LOOP / FPS * sampleRate` is an integer sample count:

```ts
export const FPS = 30;
export const BPM = 75;
export const BEAT = (FPS * 60) / BPM; // 24 frames
export const BAR = BEAT * 4;          // 96 frames
export const LOOP = BAR * 4;          // 384 frames (12.8 s = 614,400 samples @ 48 kHz)
if (!Number.isInteger(BEAT)) throw new Error('BPM must divide FPS * 60 evenly');
```

Use `LOOP` directly in loop math—inside a `<Sequence>`, `useVideoConfig().durationInFrames` is the sequence's duration, not the root loop's.

## Periodic motion formulas

| Motion | Periodic expression (`frame` = root frame) | Seamless condition |
| --- | --- | --- |
| Orbit / oscillation | `Math.sin(k * TAU * frame / LOOP)` | `k` is an integer (`1`, `2`, …) |
| Periodic wave | `sineWave(frame / period)` (`triangleWave`, `squareWave`, `sawtoothWave`) | `LOOP % period === 0` |
| Beat pulse | `useBeat({ bpm: BPM }).pulse` / `.progress` / `.barProgress` / `.beatInBar` | `BEAT` and `BAR` divide `LOOP` (avoid `.beat` and `.bar`, which increment forever) |
| Full rotation | `rotation={(360 * k * frame / LOOP) % 360}` | `k` is an integer (`% 360` keeps frame `LOOP` numerically equal to `0` for `--loop` checks!) |
| Tiled scroll | `x={-((speed * frame) % tileWidth)}` | `(speed * LOOP) % tileWidth === 0` |
| Organic drift | `loopNoise(seed, frame / 20, LOOP / 20)` / `loopFbm(...)` | Always periodic over `LOOP` |

## Seam rules for sequences, noise, and video

- **No global fade-in / fade-out** or one-off intro titles; frame `0` is already mid-action.
- **Events crossing the end** (`from + durationInFrames > LOOP`) must render a twin shifted `-LOOP` frames earlier so their tail appears at frame `0`:

  ```tsx
  function SeamEvent({ from, durationInFrames, children }: { from: number; durationInFrames: number; children: React.ReactNode }) {
    return (
      <>
        <Sequence from={from} durationInFrames={durationInFrames}>{children}</Sequence>
        <Sequence from={from - LOOP} durationInFrames={durationInFrames}>{children}</Sequence>
      </>
    );
  }
  ```

- **2D/3D looping noise field:** Sample `noise3D` along a circle in `(x, z)` (`angle = TAU * frame / LOOP`, `noise3D('field', col / 6 + r * Math.cos(angle), row / 6, r * Math.sin(angle))`).
- **`<Video>` clips** must themselves be seamless loops whose frame count divides `LOOP` (`<Video loop>`).

## Seamless loop audio

- Render music with its reverb/release overhang past `LOOP`, then overlap the tail onto frame `0` (and omit `fadeIn`/`fadeOut`):

  ```tsx
  <Audio src="./score-with-tail.wav" />
  <Sequence from={-LOOP}><Audio src="./score-with-tail.wav" /></Sequence>
  ```

- **Always export MP4/MOV/M4A loops with `--loop`** (MCP: `loop: true`) so the AAC encoder primes its filterbank with the end of the soundtrack and hides the lead-in via container edit lists—preventing the ~10 ms frame-0 transient smear on replay.

## Check the loop

1. **Automated scene seam diff (`frame N` vs `frame 0` and `N + 1` vs `1`):**
   ```sh
   node <skill>/scripts/inspect.mjs film.tsx --loop
   ```
   Exits `1` listing exact layer paths and property mismatches if anything jumps at the seam (MCP: `inspect` with `loop: true`).
2. **Visual seam contact sheet** (normal bar transition `95 → 96` beside loop seam `383 → 0`):
   ```sh
   Celesta-export --json --react film.tsx --frames 95,96,383,0 --contact-sheet --columns 4 /tmp/seam.png
   ```
3. **Export with `--loop`** (`Celesta-export --json --loop --react film.tsx film.mp4`) and verify duration equals `LOOP / FPS` via `ffprobe`.
