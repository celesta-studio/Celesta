Place layers on the canvas, group them, and arrange a scene. To change how layers look, with blur, color correction, or blend modes, see [Effects](/en/docs/effects/).

## Coordinates and anchors

The canvas origin is the top-left corner, measured in pixels. A layer’s `x` and `y` place its **anchor**, which is the top-left corner by default. Set `anchorX` and `anchorY` between 0 and 1 to move it: `0.5` is the center and `1` the right or bottom edge. Rotation (in degrees) and scale turn around the anchor too.

```tsx title="Centered, rotated, and scaled"
<Rect x={960} y={540} anchorX={0.5} anchorY={0.5}
  width={400} height={400} cornerRadius={48}
  rotation={12} scale={0.8} opacity={0.9} fill="#a68bbf" />
```

`scaleX` and `scaleY` override `scale` on one axis. `opacity` multiplies down through groups. A `Group` below 1 fades its children together as one picture, as CSS `opacity` does, so overlapping children do not show through one another.

## Skew and 3D

Every layer and `Group` can lean and turn in depth, as CSS transforms do:

| Prop | Meaning |
| --- | --- |
| `skewX`, `skewY` | Shear in degrees, as CSS `skew()`. `skewX` slants vertical edges, `skewY` horizontal ones. |
| `rotationX`, `rotationY` | Turn in degrees about the horizontal and vertical axes, as CSS `rotateX()` and `rotateY()`. Positive `rotationY` turns the right edge away; positive `rotationX` tilts the top edge away. |
| `perspective` | The viewing distance in pixels for the layer’s own 3D rotation, as CSS `perspective()`. Smaller values look more dramatic. Without it (or when it is not positive) the rotation is orthographic and parallel edges stay parallel. |
| `originX`, `originY` | The point, in pixels from the anchor (from a `Group`'s own origin), that scale, skew, and every rotation turn about, which is also the vanishing point of `perspective`. Defaults to 0. It does not move the layer: untransformed, it stays where `x` and `y` put it. |
| `backfaceVisibility` | `"visible"` (the default) or `"hidden"`, which skips the layer, and for a group everything in it, while its back faces the viewer. |

The transforms apply in this order, from the layer outward: `scale`, skew, `rotation`, `rotationY`, `rotationX`, `perspective`, then `x`/`y`. As with `rotation` and `scale`, everything turns about the anchor. A `Group` has no size, so it turns about its own origin. `originX` and `originY` move that pivot without moving the layer. The vanishing point of a `perspective` is that same pivot, so a layer recedes toward it, not toward the center of the canvas.

```tsx title="A full-screen group turning about the middle of the canvas"
<Group originX={960} originY={540} rotationY={angle} perspective={2000}>
  {children}
</Group>
```

Skew and 3D rotation without a perspective only reshape the layer, so they cost no more than a non-uniform scale. A layer with both `perspective` and a 3D rotation is drawn through its own picture, which is then projected onto its parent. Only the part that shows on the canvas is drawn, as sharp as its most magnified part on screen, so text and paths stay crisp up close, and the far side is filtered as it shrinks, without shimmer. The picture is limited to the largest GPU texture and to four times the canvas’s pixel area (in the browser editor, also to about 16.7 million pixels). A plane that reaches far into the distance, such as a text crawl many screens tall, would not fit at one sharpness, so it is drawn in bands by distance, each as sharp as its own nearest part: the near lines stay crisp while the far ones get the few pixels they need, and the seams between bands do not show. A text layer too large for one texture is drawn only where it shows. A plane that is very large but barely recedes, and one whose content uses `shader` or a stylize effect, is still drawn at one sharpness and may come out softer. Because it is a picture of its own, a group drawn this way is isolated: its children’s `blendMode`s mix only with each other, as in CSS. It is drawn this way only while it is turned: at a 3D rotation of exactly 0 it is flat and not isolated, so with a turn that starts from 0, such as `rotationY={frame * 4}`, blended children can mix differently from the second frame on. Start from a small angle, such as `rotationY={1 + frame * 4}`, to keep it isolated throughout.

Children are flattened into their parent’s plane, as CSS `transform-style: flat` does. A turned group’s children are not sorted by depth: they draw in the order they are written, each in the plane of the group. To make a card with two faces, put each face in its own group and hide the one that faces away. Whether a layer faces away follows the turns of all its parents: a face inside a group turned 180 degrees is hidden until the card has turned over. A mirror (`scaleX={-1}`) does not turn a layer away. A layer exactly edge-on counts as facing the viewer but draws nothing.

```tsx title="A card that turns over"
<Group x={960} y={540} rotationY={frame * 4} perspective={1400}>
  <Group backfaceVisibility="hidden">
    <Rect x={-170} y={-235} width={340} height={470} cornerRadius={28} fill="#f4efe6" />
    <Text anchorX={0.5} anchorY={0.5}
      style={{ fontSize: 64, align: 'center', fill: { type: 'solid', color: '#1d3557' } }}>Front</Text>
  </Group>
  <Group rotationY={180} backfaceVisibility="hidden">
    <Rect x={-170} y={-235} width={340} height={470} cornerRadius={28} fill="#1d3557" />
    <Text anchorX={0.5} anchorY={0.5}
      style={{ fontSize: 64, align: 'center', fill: { type: 'solid', color: '#ffffff' } }}>Back</Text>
  </Group>
</Group>
```

Effects on a layer with a `perspective` and a 3D rotation (`blur`, `shadow`, `glow`, and the color and stylize filters) apply after the projection, in output pixels, as they do after any other transform. Effects on layers inside it are measured in output pixels too, so a blur does not change size as the layer turns. Custom `shader`s and the built-in filters on those inner layers run in the layer’s own picture instead, so their pixels are the picture’s pixels, which shrink with the projection on the far side. Blur, shadow, and glow radii are capped at 64 pixels everywhere; inside the layer the cap counts the picture’s pixels, so where the picture is finer than the output, as up close, a large blur comes out smaller than it would elsewhere. Pointer hit tests follow the projected shape.

The CPU reference renderer does not draw skew, `rotationX`, or `rotationY` and refuses a scene that uses them, as it does for `rotation`. Preview, export, and the browser editor draw them. The browser editor draws each picture in perspective as many small flat triangles with Canvas 2D, so even a large layer, such as a floor across the canvas, takes a few hundredths of a second per frame there. Its edges can sit up to half a pixel from where preview and export put them, and its far side can be a little softer or sharper; preview and export project on the GPU. See `examples/with-3d-transform.tsx` for a card flip, leaning cards, and a tilted floor of tiles.

## Shapes

`Rect` draws a rectangle with an optional `cornerRadius`, `fill`, and inner `stroke` with `strokeWidth`. Colors are hex strings, with an optional alpha channel: `#RRGGBB` or `#RRGGBBAA`. A square with a corner radius of half its size makes a circle.

## Group and arrange

`Group` has no size of its own. Its children are placed relative to its `x`/`y`, and its rotation, scale, and opacity apply to all of them. The layout helpers build on it:

**Layout helpers**

| API | Use it for |
| --- | --- |
| `Center` | Moves the origin to the center of the canvas or the enclosing `SafeArea`. |
| `SafeArea` | Insets its children by `padding` (a number, `{ top, right, bottom, left }`, or the `'vertical-social'` preset) and shrinks the area nested helpers see. |
| `Stack` | Places each child `spacing` pixels apart, `vertical` by default or `horizontal`. |
| `Grid` | Places children into `columns` of `columnWidth` × `rowHeight` cells, with optional gaps. |
| `Fit` | Scales content designed at `sourceWidth` × `sourceHeight` to `contain` or `cover` the current area. |
| `LayoutBounds` | Makes `width` × `height` the area nested helpers see, without moving or drawing anything. |

```tsx title="A centered list inside a safe margin"
<SafeArea padding={96}>
  <Center>
    <Stack spacing={96} y={-96}>
      {['Write', 'Preview', 'Export'].map((step) => (
        <Text key={step} anchorX={0.5} anchorY={0.5}
          style={{ fontSize: 64, fill: { type: 'solid', color: '#332f3b' } }}>
          {step}
        </Text>
      ))}
    </Stack>
  </Center>
</SafeArea>
```

Helpers position child origins; they do not measure what the children draw. Anchor children at `0.5` when you want them centered on those points.

## Panels

`Panel` from `@celesta.studio/components` draws a box of a given `width` and `height` with a `fill`, a border (`stroke`, `strokeWidth`, drawn inside the edge), a `cornerRadius`, and a `shadow` cast by the background. Its children start inside its `padding` (a number or `{ top, right, bottom, left }`), and `Center`, `Fit`, and `useLayoutBounds()` inside see the area within the padding. It draws the shadow, the background, the children, then the border, so content never covers the border; `clip` cuts the children to the rounded box. `anchorX` and `anchorY` pick the point placed at `x`/`y`, which `rotation` and `scale` turn about. Sizes, padding, the radius, and the border width must be finite and not negative.

```tsx title="A caption card"
<Panel x={120} y={600} width={720} height={320} padding={32}
  fill="#182030" stroke="#2C3A50" cornerRadius={20} clip
  shadow={{ color: "#00000099", blur: 32, offsetX: 0, offsetY: 16 }}>
  <Text maxWidth={656} style={{ fontSize: 40 }}>What this step does.</Text>
</Panel>
```

`Badge` from `@celesta.studio/components` is a label on a `Panel` sized from its measured text, so the background fits Japanese, Latin, and proportional fonts and follows the text as it changes. It takes the text's `style` (or the `fontFamily`, `fontSize`, `fontWeight`, and `color` shorthand), the panel's `fill`, `stroke`, `shadow`, and anchors, a `padding` (8 above and below, 16 at the sides by default), and a `cornerRadius` (8 by default, or `"pill"` for round ends; there is no separate chip component). `leading` draws a decoration such as a dot before the text, in a box `leadingWidth` wide and one line tall, `gap` before the text. With `maxWidth`, long text wraps and the badge grows taller.

```tsx title="A chapter label and a chip with a dot"
<Badge x={120} y={80} fill="#204060" fontSize={28} color="#FFFFFF">第1章</Badge>
<Badge x={120} y={160} fill="#10121A" cornerRadius="pill" fontSize={22} color="#5BC0FF"
  leading={<Center><Rect anchorX={0.5} anchorY={0.5} width={8} height={8} cornerRadius={4} fill="#3D5BFF" /></Center>}
  leadingWidth={8} gap={12}>
  {"<Composition fps={30}>"}
</Badge>
```

## Vertical video for Shorts, TikTok, and Reels

Use a 1080×1920 canvas. The players draw their own UI over the video: the caption, channel name, and progress bar cover about the bottom 20%, and the like, comment, and share buttons run down the right edge. Keep everything meant to be read (headlines, subtitles, logos, calls to action) inside `<SafeArea>`, and let backgrounds, footage, and decoration run to the edges. The `'vertical-social'` preset keeps top 10%, right 18.5%, bottom 20%, and left 1/15 of the canvas clear (top 192, right 200, bottom 384, left 72 px at 1080×1920). It is a rough guide, not a platform specification, and does not follow changes to the platforms' UI; pass `{ top, right, bottom, left }` when you know better.

```tsx title="Copy inside the platform safe area, background to the edges"
<Composition width={1080} height={1920} fps={30} durationInFrames={300}>
  <Image src="./bg.jpg" width={1080} height={1920} />
  <SafeArea padding="vertical-social">
    <Center>
      <Text anchorX={0.5} anchorY={0.5} maxWidth={760}
        style={{ fontSize: 96, align: 'center' }}>
        Readable copy
      </Text>
    </Center>
  </SafeArea>
  <DebugOverlay safeArea="vertical-social" />
</Composition>
```

To check, give `<DebugOverlay>` the same safe area and export PNG frames or a contact sheet with `--debug-guides` (see [Export](/en/docs/export/)). The area the UI covers is shaded; every line of text must stay inside the outline, including while it moves.

## Clip a group

Give a `Group` a `clip` to draw its children only inside a rectangle, `{ x, y, width, height, cornerRadius }`, in the group’s own coordinates. Use it for a mask reveal, a wipe, or content that scrolls inside a panel. The clip moves, scales, and rotates with the group, its edge is anti-aliased, and clips nested inside one another intersect.

```tsx title="Text sliding up from behind an edge"
<Group x={120} y={200} clip={{ width: 720, height: 96 }}>
  <Text y={96 * (1 - reveal)}
    style={{ fontSize: 88, fill: { type: 'solid', color: '#332f3b' } }}>
    Layer it.
  </Text>
</Group>
```

## Mask a group

Give a `Group` a `mask` to show its children only where another drawing is: text, a path, an image, or a whole subtree, in the group’s own coordinates. The mask is never shown itself. Wrap it in `<Mask mode="luminance" invert>` to use its brightness instead of its alpha, or to show the children where the mask is not drawn. A masked group is isolated, so its children’s blend modes mix only with each other, and its blur, shadow, and glow follow the cut-out shape. Masks draw the same in preview, export, and the browser editor.

```tsx title="Stripes inside letters"
<Group mask={
  <Text x={960} y={540} anchorX={0.5} anchorY={0.5}
    style={{ fontSize: 360, fontWeight: 900 }}>
    CELESTA
  </Text>
}>
  <Stripes />
</Group>
```
