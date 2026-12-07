# Ready-made components (`@celesta.studio/components`)

High-level layout, motion, typography, and data-visualization components built on Celesta's public primitives. All color and `fontFamily` props accept `<Theme>` names. (For `<CaptionTrack>`, see [subtitles.md](subtitles.md).)

## Contents

- [Panel and Badge](#panel-and-badge)
- [PatternBackground](#patternbackground)
- [FrameChrome, TitleCard, and LowerThird](#framechrome-titlecard-and-lowerthird)
- [Motion (element entrance, hold, and exit)](#motion-element-entrance-hold-and-exit)
- [Counter, StatCard, BarChart, Ranking, and formatNumber](#counter-statcard-barchart-ranking-and-formatnumber)
- [Callout](#callout)
- [MediaFrame](#mediaframe)
- [TypewriterText](#typewritertext)

## Panel and Badge

- **`<Panel width height padding? fill? stroke? strokeWidth? cornerRadius? shadow? clip? anchorX? anchorY?>`**: Fixed-size card (`width × height` includes `padding`, which accepts a number or `{ top?, right?, bottom?, left? }`). Children lay out from `(0, 0)` at the padded content top-left, and nested `<Center>`/`useLayoutBounds()` see the inner content box. Draws `shadow` (requires `fill`) → `fill` → children (`clip`ped to rounded box when `clip` is true) → inner `stroke`.
- **`<Badge padding? cornerRadius? leading? leadingWidth? gap? maxWidth? …>`**: Auto-sized `Panel` measured from its text (`children` may include `<Span>`) via `useTextMetrics` (requires native inspection/export). Use `cornerRadius="pill"` for chips. If `leading` (icon/dot) is passed, `leadingWidth` is required.

```tsx
import { Badge, Panel } from '@celesta.studio/components';

<Panel x={120} y={600} width={720} height={280} padding={32} fill="#182030" stroke="#2C3A50" cornerRadius={20} clip>
  <Text maxWidth={656} fontSize={32} color="#F4F1EA">Body copy inside padding.</Text>
</Panel>

<Badge x={120} y={80} fill="#204060" cornerRadius="pill" fontFamily="Inter" fontSize={26} color="#ffffff">
  CHAPTER 01
</Badge>
```

## PatternBackground

Fills the canvas (or `x`, `y`, `width`, `height`, `cornerRadius`) using a single `<Instances>` batch (max `maxMarks`, default `100,000`):

```tsx
import { PatternBackground } from '@celesta.studio/components';

<PatternBackground pattern="dots" spacing={64} size={4} background="#101820" color="#ffffff" opacity={0.12} />
<PatternBackground pattern="stripes" spacing={28} size={10} angle={-30} speedX={28} color="accent" />
```

- `pattern`: `'dots'` (`dotShape?: 'circle' | 'square'`), `'grid'`, `'stripes'` (`angle` deg, default `45`), or `{ marks }` (static mark list or `({ column, row, x, y }) => mark[]`).
- `spacing` (`40` or `[x, y]`), `offsetX`/`offsetY`, `speedX`/`speedY` (px/s), `variation={{ opacity?, scale?, seed? }}`.

## FrameChrome, TitleCard, and LowerThird

- **`<FrameChrome margin? corners? title? subtitle? timecode? chapters? scenes? caption? progress? segments? …>`**: Responsive HUD around the canvas edge. Place beside `<Scenes scenes={SCENES} />` on the root timeline; `blendMode="difference"` with `progressBlendMode="normal"` stays legible over light and dark scenes.
- **`<TitleCard title subtitle? kicker? kickerRule? chapter? align? verticalAlign? background? safeArea? enter? exit? stagger? …>`**: Full-bleed or transparent title screen that auto-fits `title` via `useFitText` (`titleSize` down to `minTitleSize`, `maxTitleLines`) and staggers pieces with `<Motion>`. Pass `safeArea="vertical-social"` on vertical canvases while keeping `background` edge-to-edge.
- **`<LowerThird title subtitle? placement? safeArea? margin? background? accent? accentWidth? enter? exit? textEnter? stagger? …>`**: Auto-sized corner band (`'bottom-left'` default, `'bottom-center'`, `'bottom-right'`, `'top-left'`, `'top-right'`) with an outer accent bar. Wrap in `<Sequence from durationInFrames>` for its active span.

```tsx
import { FrameChrome, LowerThird, TitleCard } from '@celesta.studio/components';

<TitleCard chapter="01" kicker="OVERVIEW" kickerRule title="Code is the cut" subtitle="Celesta" background="ground" color="second" accentColor="accent" />
<Sequence from={30} durationInFrames={120}>
  <LowerThird title="Kanon" subtitle="Motion Designer" accent="#60A0FF" />
</Sequence>
```

## Motion (element entrance, hold, and exit)

Animates a single element or subtree at the start (`enter`) and/or end (`exit`) of its window (`from`, `durationInFrames`, or the enclosing `<Sequence>`):

```tsx
import { Motion } from '@celesta.studio/components';

<Motion enter="fade-up" exit={{ type: 'fade', durationInFrames: 12 }}>
  <Text x={960} y={540} anchorX={0.5} fontSize={64} color="#ffffff">Enter, hold, exit</Text>
</Motion>
```

- Presets: `'fade'`, `'fade-up'`, `'fade-down'`, `'fade-left'`, `'fade-right'` (`distance` default `64` px), `'scale'` (`scaleFrom` default `0.8`, pivots around `x`/`y` + `originX`/`originY`).
- Default transition duration is `0.5 s` (`Easings.easeOutCubic`, reversed on exit); shrinks proportionally if the window is shorter than `enter + exit`. Use `<TransitionSeries>` ([scenes.md](scenes.md)) to transition between whole scenes.

## Counter, StatCard, BarChart, Ranking, and formatNumber

All share deterministic number formatting (`locale` default `'en-US'`, `decimals` default `0`, `prefix`, `suffix`, `formatter`) and count timing (`delay` `0`, `durationInFrames` `30`, `easing` `easeOutExpo`). `formatNumber(value, format)` formats numbers directly.

- **`<Counter value from? …>`**: Counting `<Text>` (use a monospaced font + `anchorX={1}` to keep digits aligned).
- **`<StatCard value label? note? align? width? height? …>`**: Pre-sized `Panel` stacking `label`, `<Counter>`, and `note` without layout jitter during counting.
- **`<BarChart data width max? order? stagger? valuePosition? …>`**: Horizontal bars (`data: { id, label?, value, color?, textColor?, note? }[]`, values `>= 0`) whose bar lengths and numbers animate in lockstep (`order`: `'input' | 'descending' | 'ascending'`; `valuePosition`: `'end' | 'right'`).
- **`<Ranking order data width formatRank? …>`**: `BarChart` with an explicit `order` and a leading rank column.

## Callout

Measured note box (`width` fixed, height auto-measured from `title` and `text`) connected to `target={{ x, y }}` in parent coordinates:

```tsx
import { Callout } from '@celesta.studio/components';

<Callout target={{ x: 960, y: 540 }} x={1220} y={260} width={440}
  side="auto" route="elbow" lineProgress={progress(frame, 0, 20)}
  title="Key detail" text="Measured box with target arrow" fill="#182030" color="#F4F1EA" lineColor="#FF4D1F" />
```

- `side`: `'auto' | 'top' | 'right' | 'bottom' | 'left'`; `route`: `'straight' | 'elbow'`; `head`: `'arrow' | 'none'`. Takes no `scale`/`rotation` (wrap in `<Motion enter="fade">`, not sliding presets, so `target` stays pinned).

## MediaFrame

Fits an image or video (`kind="image" | "video"`) into a padded, rounded `Panel` with `fit="contain" | "cover"` and an optional `caption` below:

```tsx
import { MediaFrame } from '@celesta.studio/components';

// For kind="video", pass sourceWidth and sourceHeight from preloadMedia() in prepare():
<MediaFrame kind="video" src="./demo.mp4" sourceWidth={1920} sourceHeight={1080}
  x={120} y={120} width={960} height={540} fit="cover" cornerRadius={24} caption="Live capture" />
```

## TypewriterText

Types `children` (supports `<Span>`) at `framesPerChar` (default `1`) from `from` (`0`) with `pauses` (`{ '、': 6, '。': 12 }`) and an accurately placed glyph caret (`caretShape="line" | "block"`, `caretColor`, `blinkFrames`), anchored to the **finished** text box so centered lines never shift while typing:

```tsx
import { TypewriterText } from '@celesta.studio/components';

<TypewriterText x={160} y={300} from={12} framesPerChar={2} caretShape="block" fontFamily="JetBrains Mono" fontSize={40} color="#F4F1EA">
  pnpm run build
</TypewriterText>
```
