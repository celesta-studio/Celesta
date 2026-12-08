# Time, frame hooks, curves, and timeline wrappers

Frame-driven motion primitives from `@celesta.studio/react` and `<Camera>` from `@celesta.studio/layout`. (For multi-scene structure and transitions, see [scenes.md](scenes.md); for `<Motion>` element presets, see [components.md](components.md).)

## Contents

- [Frame determinism enforcement](#frame-determinism-enforcement)
- [Hooks](#hooks)
- [interpolate and interpolateColor](#interpolate-and-interpolatecolor)
- [Easings](#easings)
- [spring and progress](#spring-and-progress)
- [keyframes (holds, cuts, and drift)](#keyframes-holds-cuts-and-drift)
- [Sequence, Loop, and Stagger](#sequence-loop-and-stagger)
- [FreezeFrame, MotionBlur, and Trail](#freezeframe-motionblur-and-trail)
- [useBeat, useCue, Camera, and timecodes](#usebeat-usecue-camera-and-timecodes)

## Frame determinism enforcement

Frames evaluate in arbitrary order during scrubbing and pipelined export. While rendering a frame, Celesta enforces determinism:

- `Math.random()` is reseeded at the start of each frame from that frame's timestamp (particles placed with `Math.random()` flicker every frame; use `random(seed)` from `@celesta.studio/math` instead).
- `Date.now()`, `performance.now()`, and `new Date()` return the frame's timestamp in milliseconds (`1500` at 1.5 s); module scope and `prepare()` retain the real wall clock.
- Calling any of those during render emits a `nondeterministic_render` warning.

## Hooks

| Hook | Returns |
| --- | --- |
| `useCurrentFrame()` | Current frame relative to the innermost `<Sequence>` (integer normally; fractional such as `12.25` inside `<MotionBlur>` / `<Trail>`, so `Math.floor()` before array indexing). |
| `useCurrentTime()` | Exact rational `{ value, timescale }` seconds in the innermost `<Sequence>`. |
| `useVideoConfig()` | `{ width, height, fps, durationInFrames }` (`durationInFrames` is the innermost `<Sequence>`'s length when inside one). |
| `useIsPreview()` | `true` only in the desktop editor preview, `false` in CLI/MCP exports. |
| `useDebugGuides()` | `true` in desktop preview and `--debug-guides` still exports; `false` in video exports. |

## interpolate and interpolateColor

```tsx
const opacity = interpolate(frame, [0, 20, 40], [0, 1, 0], {
  easing: Easings.easeInOutSine,
  extrapolateLeft: 'clamp',     // default is 'extend'! ('extend' | 'clamp' | 'identity')
  extrapolateRight: 'clamp',
});

const fill = interpolateColor(frame, [0, 45], ['#101820', '#EF7B45']); // defaults to 'clamp'
```

- `inputRange` must be strictly increasing, finite, and the same length (`>= 2`) as `outputRange`; `NaN` inputs throw immediately.
- **`interpolate` defaults to `'extend'`**; always pass `'clamp'` when a motion should stop at its endpoints.
- **`interpolateColor` defaults to `'clamp'`**, accepts `#RRGGBB` / `#RRGGBBAA`, blends premultiplied sRGB, and returns uppercase `#RRGGBBAA` (`'identity'` extrapolation is not valid for colors).

## Easings

- Standard curves: `linear`, `easeIn`, `easeOut`, `easeInOut` (quadratic), and `easeIn*` / `easeOut*` / `easeInOut*` for `Sine`, `Quad`, `Cubic`, `Quart`, `Quint`, `Expo`, `Circ`, `Back`, `Elastic`, `Bounce`.
- `Easings.whip`: symmetric fast-pan curve covering 98% of travel in the middle third (`'whip'` in JSON/keyframe names).
- Parametric factories (build once outside render loops; React only):
  - `Easings.cubicBezier(x1, y1, x2, y2)` (`x1`, `x2` in `0`–`1`)
  - `Easings.steps(count)` (positive integer staircase)
  - `Easings.back(overshoot?)` → `{ easeIn, easeOut, easeInOut }` (default `1.70158`)
  - `Easings.elastic({ amplitude?, period? })` → `{ easeIn, easeOut, easeInOut }`

## spring and progress

- **`spring({ frame, fps, config?, from?, to?, delay?, durationInFrames? })`**: Analytical damped harmonic oscillator from `from` (`0`) to `to` (`1`). `config`: `{ stiffness: 100, damping: 10, mass: 1, overshootClamping: false }`. Frames before `delay` return `from`; `durationInFrames` clamps late frames to `to`.
- **`progress(frame, start, durationInFrames, easing?)`**: Clamped `0`–`1` progress across `[start, start + durationInFrames]` (`linear` default).

## keyframes (holds, cuts, and drift)

Evaluates multi-segment scalar or numeric-object tracks with per-segment easing, holds, instant cuts, and hold drift (for audio prop keyframes, use `frameKeyframes()` instead):

For a numeric primitive prop you want to tweak in the desktop **Properties**
inspector, write its keys as literal `{ frame, value, easing? }` objects in
`keyframes(useCurrentFrame(), [...])`, directly or in a single-use local
`const`. Use a named easing and leave out `drift`. The inspector can add at the
playhead and edit or delete those keys in the TSX source. Object-valued tracks,
drift, and custom easing functions still need to be edited in code.

To make a track editable through a component prop, write the call and key
array inline on that component's JSX attribute, without spreads. Forward the
prop directly to the primitive, not through another component. The inspector
writes only that call site if the scene scan finds just one instance for it.

```tsx
const { fps } = useVideoConfig();
const cam = keyframes(useCurrentFrame(), [
  { frame: 0,   value: { x: 960, y: 540, zoom: 1 } },
  { frame: 90,  value: { x: 860, y: 520, zoom: 1.12 }, easing: Easings.easeInOutCubic,
    drift: { x: -4, zoom: { log: 0.006 } } },           // creeps during [90, 150] hold
  { frame: 150, value: { x: 860, y: 520, zoom: 1.12 } }, // end of hold (next leg starts from drifted value)
  { frame: 150, value: { x: 320, y: 400, zoom: 1 } },    // two keys at same frame = instant cut
  { frame: 190, value: { x: 360, y: 400, zoom: 1.05 }, easing: Easings.whip },
], { fps });
<Camera {...cam}>…</Camera>
```

- Every key's `value` must have the exact same shape (number or flat numeric object). `easing` shapes the segment **ending** at that key.
- **Cuts:** Two keys on the same `frame` step instantaneously at `frame` (a third key on the same frame throws).
- **Drift:** Requires `{ fps }`. Applies only while a field holds (equal value on the next key, or after the final key): a number adds `rate` units/sec; `{ log: r }` multiplies by `e^(r * t)`/sec for smooth zoom creep.

## Sequence, Loop, and Stagger

- **`<Sequence from? durationInFrames? lang? fontFallback? …>`**: Mounts children only during `[from, from + durationInFrames)` (defaults `0` and `Infinity`), resetting `useCurrentFrame()` and child media clocks to `0`. Declare composition-wide `<Font>`/`<Character>` in `<Assets>` outside sequences.
- **`<Loop durationInFrames from? times? …>`**: Repeats children every `durationInFrames` frames (`times` may be fractional, e.g. `2.5`; omit `times` to repeat until parent end). Each cycle resets local frame and media clocks.
- **`<Stagger each from? durationInFrames?>`**: Wraps child `i` in `<Sequence from={from + i * each}>`. Children position themselves (`Stagger` is not a layout box).

## FreezeFrame, MotionBlur, and Trail

- **`<FreezeFrame frame>`**: Evaluates children at absolute composition `frame` (even past `durationInFrames`), muting all audio inside. `<ProjectTimeline />` / `<ProjectTrack />` cannot be used inside.
- **`<MotionBlur shutterAngle? samples?>`**: Averages `samples` (`8`) sub-frame renders across `shutterAngle` degrees (`180`, range `0`–`720`). Wrap only fast-moving elements, and pass a render function `{(subFrame) => …}` when computing props right at the boundary:

  ```tsx
  <MotionBlur shutterAngle={180} samples={8}>
    {(subFrame) => <Camera x={interpolate(subFrame, [0, 30], [0, 1920], { extrapolateRight: 'clamp' })}><World /></Camera>}
  </MotionBlur>
  ```

- **`<Trail copies? lagInFrames? trailOpacity?>`**: Renders `copies` (`4`) ghost echoes spaced `lagInFrames` (`1`) behind the live subtree, fading down from `trailOpacity` (`0.5`).

## useBeat, useCue, Camera, and timecodes

- **`useBeat({ bpm, beatsPerBar?, offset?, decay? })`** (or `beatAt(frame, fps, opts)`): Returns `{ framesPerBeat, beat, bar, beatInBar, progress, barProgress, pulse }` (`pulse` peaks at `1` on each beat and decays exponentially).
- **`useCue(cues)`** (or `cueAt(cues, frame)`): Given `{ at, … }[]` sorted by `at`, returns `null` before `cues[0].at`, else `{ cue, index, frame, previous, next }` (`frame` = frames elapsed since `cue.at`).
- **`<Camera x? y? zoom? rotation? shake? shakeFrequency? seed?>`**: Centers world point `(x, y)` in the current layout bounds, magnified by `zoom`, with deterministic Perlin `shake`.
- **Timecodes:** `timecodeToFrame('01:02.500', fps)` parses timestamps to frames; `frameToTimecode(frame, fps, { hours?: boolean })` formats `HH:MM:SS:FF` (or `MM:SS:FF`).
