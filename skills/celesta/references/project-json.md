# `.celesta.json` project format reference

Explicit JSON timeline format validated strictly on load. For computed visuals, prefer React compositions or combine both via `<ProjectTimeline />` ([project-data.md](project-data.md)). Validate any `.celesta.json` by rendering frame 0 to PNG (`Celesta-export --json project.celesta.json --frame 0 /tmp/check.png`).

## Contents

- [Top-level skeleton and rational time](#top-level-skeleton-and-rational-time)
- [settings and assets](#settings-and-assets)
- [tracks, items, and effects](#tracks-items-and-effects)
- [Item content types](#item-content-types)
- [Transforms, keyframes, and easing names](#transforms-keyframes-and-easing-names)
- [Validation rules](#validation-rules)
- [Complete minimal example](#complete-minimal-example)

## Top-level skeleton and rational time

All six top-level keys (`version`, `settings`, `assets`, `characters`, `tracks`, `properties`) are required (strict JSON: no comments or trailing commas):

```json
{
  "version": 0,
  "settings": { "width": 1920, "height": 1080, "frameRate": { "numerator": 30, "denominator": 1 }, "sampleRate": 48000 },
  "assets": {},
  "characters": {},
  "tracks": [],
  "properties": {}
}
```

Every `Time` is `{ "value": n, "timescale": d }` (`n / d` seconds, `timescale > 0`), e.g. `{ "value": 15, "timescale": 30 }` = frame 15 at 30 fps (`0.5 s`). Every item `range` is `{ "start": Time, "duration": Time }`.

## settings and assets

- **`settings`**: `width` (`> 0`, even for video export), `height` (`> 0`, even), `frameRate` (`{ numerator, denominator }`, e.g. `30000/1001` for 29.97 fps), `sampleRate` (e.g. `48000`), optional `duration` (`Time`, defaults to latest item end), optional `masterVolume` (`>= 0`), optional `reactEntry` (path to `.tsx` registering `component` items).
- **`assets`**: Map of `assetId → { "type": "video" | "audio" | "image" | "font", "name"?: string, "source": { "type": "file", "path": "./…" } | { "type": "url", "url": "https://…" } }`. Relative paths resolve from the `.celesta.json` folder; font assets are referenced by internal font family name.

## tracks, items, and effects

- **Tracks** draw in array order (**later tracks draw on top**): `{ "id", "name", "kind": "video" | "audio" | "overlay" | "dialogue", "enabled"?: true, "muted"?: false, "solo"?: false, "locked"?: false, "items": […] }`.
- **Items**: `{ "id" (unique across entire project!), "name"?, "range", "content", "enabled"?: true, "transform"?, "opacity"?: numberOrKeyframes, "blendMode"?: "normal" | …, "effects"?: {…} }`.
- **`effects`** (all numeric/color fields accept static values or keyframes; note that stylize filters like `pixelate`/`chromaKey` and custom WGSL `shader` are React-only):
  - `blur` (`0`–`64`), `shadow` (`{ color, blur, offsetX, offsetY }`), `glow` (`{ color, blur }`)
  - Color filters (applied before `shadow`/`glow`/`blur`): `brightness` (`>= 0`), `contrast` (`>= 0`), `saturation` (`>= 0`), `hue` (deg), `grayscale` (`0`–`1`), `invert` (`0`–`1`), `tint` (`{ color, amount? }`), `vignette` (`{ amount, radius?, softness? }`).

## Item content types

- **`video`**: `{ "type": "video", "asset": "id", "sourceRange"?: { "start": Time, "duration"?: Time }, "playbackRate"?: numberOrKeyframes, "volume"?: numberOrKeyframes, "muted"?: false, "duckGroup"?: "…", "duck"?: {…} }`. Plays both picture and audio (no `loop` field in JSON).
- **`audio`**: Same as `video` (referencing an `audio` asset) plus `pitch` (`-24`…`24`, number or keyframes), `preservePitch` (`boolean`), and `fadeIn` / `fadeOut` (`Time`, linear ramps on the item's `range`). `duck` takes `{ "under": "voice" | […], "to"?: 0.3 | { "db": -10 }, "attack"?: Time, "release"?: Time, "holdGap"?: Time }`.
- **`image`**: `{ "type": "image", "asset": "id", "width"?, "height"?, "fit"?: "contain" | "cover" }`. Animated GIF/APNG/WebP assets loop from `range.start`.
- **`text`**: `{ "type": "text", "text": "Line 1\nLine 2", "style": TextStyle }` (solid/gradient `Paint` objects, `#RRGGBB`/`#RRGGBBAA` colors; no `maxWidth` auto-wrap on track text items—use `\n`).
- **`dialogue`**: `{ "type": "dialogue", "character": "id", "text": "…", "audio"?: "assetId", "expression"?: "…", "volume"?: 1, "duckGroup"?: "voice", "lipSync"?: [{ "time": Time, "shape": "a" | … }] }` (see [dialogue.md](dialogue.md#json-project-dialogue)).
- **`component`**: `{ "type": "component", "component": "RegisteredName", "props": { … } }` (requires exporting with `--react entry.tsx --project file.celesta.json`).

## Transforms, keyframes, and easing names

- **Anchor & position:** In JSON, `anchor` defaults to **`{ "x": 0.5, "y": 0.5 }` (center)** and `position` defaults to **`(0, 0)` (top-left corner)**—always set `transform.position` (e.g. `{ "x": 960, "y": 540 }` on 1080p)!
- **`transform` fields:** `position` (`{ x, y }`), `scale` (`{ x, y }`), `rotation` (deg), `anchor` (`{ x, y }`), `origin` (`{ x, y }` px pivot offset), `skew` (`{ x, y }` deg), `rotationX` (deg), `rotationY` (deg), `perspective` (px `> 0`), `backfaceVisibility` (`"visible" | "hidden"`).
- **Keyframes** (times relative to `item.range.start`, non-empty, ascending; `easing` shapes the segment **into** that keyframe):

  ```json
  "opacity": {
    "type": "keyframes",
    "keyframes": [
      { "time": { "value": 0, "timescale": 30 }, "value": 0 },
      { "time": { "value": 15, "timescale": 30 }, "value": 1, "easing": "ease-out-cubic" }
    ]
  }
  ```

- **Easing names:** `linear`, `ease-in`, `ease-out`, `ease-in-out`, `ease-{in,out,in-out}-{sine,quad,cubic,quart,quint,expo,circ,back,elastic,bounce}`, and `whip`.

## Validation rules

Load fails with `path: message` (`project_validation`) if: `version !== 0`; dimensions/rates `<= 0`; track IDs or project-wide item IDs are empty or duplicated; `range.start < 0` or `range.duration <= 0`; asset or character references are missing or wrong kind; `opacity` outside `0..1`, `volume < 0`, `playbackRate <= 0`, `pitch` outside `-24..24`; colors are not `#RRGGBB`/`#RRGGBBAA`; or keyframe lists are empty or out of order.

## Complete minimal example

```json
{
  "version": 0,
  "settings": {
    "width": 1920, "height": 1080,
    "frameRate": { "numerator": 30, "denominator": 1 },
    "sampleRate": 48000,
    "duration": { "value": 5, "timescale": 1 }
  },
  "assets": {
    "clip": { "type": "video", "source": { "type": "file", "path": "./media/clip.mp4" } }
  },
  "characters": {},
  "tracks": [
    {
      "id": "main", "name": "Main", "kind": "video",
      "items": [{
        "id": "shot-1",
        "range": { "start": { "value": 0, "timescale": 1 }, "duration": { "value": 5, "timescale": 1 } },
        "content": { "type": "video", "asset": "clip", "volume": 0.8 },
        "transform": { "position": { "x": 960, "y": 540 } }
      }]
    },
    {
      "id": "titles", "name": "Titles", "kind": "overlay",
      "items": [{
        "id": "title-1",
        "range": { "start": { "value": 0, "timescale": 1 }, "duration": { "value": 3, "timescale": 1 } },
        "content": {
          "type": "text", "text": "Stage 1",
          "style": { "fontSize": 108, "fontWeight": 700, "align": "center", "fill": { "type": "solid", "color": "#FFFFFFFF" } }
        },
        "transform": { "position": { "x": 960, "y": 540 } }
      }]
    }
  ],
  "properties": {}
}
```
