The `celesta-studio.vrm` plugin draws VRM 1.0 avatars (`.vrm`) in 3D, toon-shaded with MToon as UniVRM draws it, with expressions, blinking, lip sync, eyes that follow a target, motion clips (`.vrma`), and swinging hair and clothes. It is an official plugin in the [registry](/en/docs/plugin-registry/), published by `celesta-studio` with versions of its own, with a build for each of `macos-aarch64`, `windows-x86_64`, `windows-aarch64`, `linux-x86_64`, and `linux-aarch64`. Its source is in its own repository, [celesta-studio/celesta-plugin-vrm](https://github.com/celesta-studio/celesta-plugin-vrm). Add it to a project with:

```sh
celesta plugin add celesta-studio.vrm
```

Before it moved to its own repository, this plugin was `vrm`, imported as `@celesta-plugin/vrm`. That id stays in the registry and a project that locks it keeps working with Celesta 0.12, but it gets no new versions. `celesta-studio.vrm` needs Celesta 0.12.1 or later, so a project on Celesta 0.12.0 updates Celesta first. To move a project, run `celesta plugin remove vrm` and `celesta plugin add celesta-studio.vrm`, and import `Vrm` from `@celesta-plugin/celesta-studio.vrm`. The props are the same.

The desktop app reads the `celesta.lock` of a project you trust (saved trust, with `celesta.config.json`) and runs the locked versions, and offers to download them when you open such a project whose locked plugins are not downloaded.

The same goes for the first-party component plugins `aivis-speech`, `code`, `coeiroink`, `lottie`, `score`, `sharevox`, and `voicevox`, each described on its own page.

If generating tangents for an MToon normal map exceeds the loading limits, the avatar still opens. Celesta warns which mesh primitive uses default tangents instead; its normal-map shading may look different.

To build it from source instead, build it in a checkout of that repository, then install the folder it writes:

```sh
pnpm install && pnpm build   # writes dist/celesta-studio.vrm
```

Copy `dist/celesta-studio.vrm` into your user plugin folder, or pass `dist` to `celesta export` with `--plugin-dir`. Building needs Rust and Node.js 24 or later.

```tsx
import { Composition } from '@celesta.studio/react';
import { Vrm } from '@celesta-plugin/celesta-studio.vrm';

export default function Root() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={180}>
      <Vrm src="./avatar.vrm" camera="bust" lookAt="camera" expressions={{ happy: 0.4 }} mouth="a" />
    </Composition>
  );
}
```

| Prop | What it does |
| --- | --- |
| `src` | The `.vrm` file (VRM 1.0). |
| `width`, `height`, `aspect` | The layer's size in pixels. Give both, or one and `aspect` (width over height, 16:9 by default) for the other. `aspect` alone keeps the width at 1920; without any of them, 1920×1080. Each side, given or computed, must be from 1 to 16384 pixels, or `<Vrm>` throws. The avatar is drawn at that resolution: the layer is not scaled up from a smaller one. |
| `expressions` | Expression weights from 0 to 1, by VRM preset (`happy`, `angry`, `sad`, `relaxed`, `surprised`, `aa`, `blink`, …) or by the model's own custom names. They win over `blink` and the mouth. |
| `mouth` | A mouth shape (`'a'`, `'i'`, `'u'`, `'e'`, `'o'`, or `'closed'`), or vowel weights such as `{ aa: 0.5, oh: 0.3 }`. It sets all five vowels (`aa`, `ih`, `ou`, `ee`, `oh`): the ones it leaves out are 0, so a motion's mouth does not show through. |
| `lipSync`, `mouthSmoothing` | A lip-sync track (from `loadLipSync()`, or a spoken line's `lipSync`), used when `mouth` is not given, its shapes blended over `mouthSmoothing` frames (2 by default; 0 snaps). Like `mouth`, it sets all five vowels, so the mouth closes when the voice is silent. |
| `blink` | Automatic blink timing, seeded like a character portrait's. Set `false` to let a clip supply blinks instead. |
| `lookAt` | Where the eyes look: `'camera'`, a point `[x, y, z]` in the avatar's space, or `{ yaw, pitch }` in degrees (positive yaw to the avatar's right, positive pitch up). This overrides the motion's gaze. If neither specifies a gaze, the eyes look straight ahead. |
| `camera` | `'full'` (the default: the whole avatar), `'bust'` (from the waist up, starting at the humanoid's spine bone), `'face'`, or `{ position, target, fov?, near?, far? }` in the avatar's space (`fov` in degrees, 30 by default). |
| `lights` | `{ directional: [{ direction, color, intensity }], ambient }`, up to four lights (a fifth throws), colors as `#rgb` or `#rrggbb`. It replaces the reference light, so without `ambient` the ambient light is black. Without `lights`, the plugin's reference light: Unity's default directional light from the upper front and its default ambient color. A light's `intensity`, and its color times that intensity, must stay finite as 32-bit floats; otherwise the frame fails with an error naming `lights.directional[i].intensity`. |
| `motion` | One `.vrma` clip, played once from frame 0 of the enclosing sequence, then held at its last pose. Do not combine with `motions`. |
| `motions` | VRM animations (`.vrma`) on the timeline: `[{ src, from?, loop?, fadeIn?, fadeInEasing? }]`. `from` is the frame of the enclosing sequence the motion starts on (0 by default), `fadeIn` the frames over which it blends in from the motion before it (0 by default), and `fadeInEasing` the curve of that blend, any keyframe `easing` (`'linear'` by default). A non-finite `from`, a negative or non-finite `fadeIn`, or a `fadeInEasing` that is not an easing name throws. |
| `tracks` | Keyframed turns of humanoid bones on top of the motions: `{ head: { yaw: [{ frame, value, easing? }, …] }, … }`, with `pitch`, `yaw`, and `roll` in degrees, and `x`, `y`, and `z` in metres for `hips` only. Eye bones cannot be tracked if the avatar's lookAt turns them. |

The avatar's space is the file's: metres, +Y up, the avatar facing +Z with its left at +X, its feet near 0. The presets frame the avatar as it stands at rest, on the layer's shape; `full` fits its whole width too, so a prop held far out to one side moves the avatar off center.

When it opens a model, the plugin reports the model's terms of use as notices, one line each: who made it, its licence, and each term. A term that likely forbids what you are making is a `warning`: the avatar only for its author or for people the author licenses separately, no commercial use, or a credit required (the line says whom to credit where the video is published). A term the file leaves out counts as VRM 1.0's default, which is the strictest. The plugin draws the avatar either way: whether your use is allowed is for you to decide.

Meshes the file marks as first-person only (such as a body without a head, for the wearer's own view) are hidden, as UniVRM's third-person camera hides them. When the file marks one node more than once, its first mark counts, as in UniVRM, and each later one is a warning.

Other warnings point out parts of the file the plugin does not use as written: primitives it does not draw, textures a material is drawn without, and morph target binds it ignores. The plugin also skips and warns about unknown humanoid bone or expression preset names; required humanoid bones must still be present. Each kind of warning, including repeated first-person marks, is listed up to 20 times, then one line counts the rest (`and 12 more primitives that are not drawn`).

A material's emission is brightened by `KHR_materials_emissive_strength` when the material has it, and otherwise by `VRMC_materials_hdr_emissiveMultiplier`, as UniVRM reads them. A multiplier that is not a finite number refuses the model, and the message names the field.

When Celesta finds an MToon base color image but skips it (for example, because it exceeds the decode limit or has an unsupported MIME type), textures that share its UV transform still use it. If the plugin cannot resolve a base color image, as with a KTX2 texture with no core image source, there is no base transform.

Plain glTF PBR materials respond to the avatar's directional and ambient lighting. Metallic surfaces get colored reflections, and alpha-blended glass can show highlights while remaining transparent. This uses alpha blending, not refraction or glTF transmission.

Not supported yet: VRM 0.x files, which the plugin refuses with a message saying how to convert them to VRM 1.0 (with UniVRM or the VRM Add-on for Blender).

Avatars and animation clips may list supported VRM extensions in glTF's `extensionsRequired`. An unsupported required extension still prevents the file from opening.

The plugin refuses a file over 1 GiB, or one whose glTF JSON is over 64 MiB; a `.vrm`'s JSON is a few MB. `src` also opens a glTF JSON file (`.gltf`) whose buffers are embedded as `data:` URIs, but there the buffers are part of the JSON, so the whole file is capped at 64 MiB. A file whose buffers or images are in other files is refused.

The plugin writes the model's textures as image files to a cache, and Celesta reads them from there. The cache is `celesta-plugin-vrm` in your user cache folder (`%LOCALAPPDATA%` on Windows, `~/Library/Caches` on macOS, `$XDG_CACHE_HOME` or `~/.cache` elsewhere). To put it somewhere else, set `CELESTA_VRM_TEXTURE_CACHE` to an absolute path. The plugin refuses to open the model when the cache is a relative path, a symbolic link, not a folder, or (outside Windows) another user's, and the message names the variable. Outside Windows the cache and its images are private to you: a cache folder of yours that other users can read or write is changed to be yours alone (mode `700`) when a model opens, and if other users could write to it, the images in it are removed then, so name a folder of its own with `CELESTA_VRM_TEXTURE_CACHE`, not one you share. Each time a model opens, the plugin removes the images no model has used for 30 days, and then, while the images take more than 2 GiB, the least recently used ones. Images used in the last day stay, so a model open in another window or an export running alongside never loses its textures. The plugin removes only the image files it wrote, and the temporary files a crashed write left behind, so other files in a folder you name with `CELESTA_VRM_TEXTURE_CACHE` stay. To empty the default cache yourself, delete its `celesta-plugin-vrm` folder while Celesta is closed. In a folder of your own, delete only the files named with 64 hexadecimal characters and `.png`, `.jpg`, `.webp`, or `.tmp`.

In the desktop app's Add menu, **VRM avatar** asks for a `.vrm` file and draws its box at 16:9.

## Several models in one space

A `<Vrm>` on its own is a layer: it has a camera and lights of its own, and two of them only stack as pictures. To make models share one 3D space, put them inside `<Scene3D>` from `@celesta.studio/react`. The space is the layer, and each model inside it is a **member**, placed by coordinates and drawn through the space's camera under the space's lights, so that the members hide each other by where they stand.

```tsx
import { Composition, Scene3D } from '@celesta.studio/react';
import { Vrm } from '@celesta-plugin/celesta-studio.vrm';

export default function Root() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={180}>
      <Scene3D width={1920} height={1080} camera={{ position: [0, 1.2, 4.5], target: [0, 0.9, 0] }}>
        <Vrm src="./host.vrm" lookAt="camera" />
        <Vrm src="./guest.vrm" position={[1, 0, -0.5]} rotation={[0, -30, 0]} />
      </Scene3D>
    </Composition>
  );
}
```

`<Scene3D>` takes the common layer props (position, opacity, effects, and so on), which apply to the space as a whole, and:

| Prop | What it does |
| --- | --- |
| `width`, `height` | The layer's size in pixels. |
| `camera` | `{ position, target, up?, fov?, height?, near?, far? }` in the space: metres, +Y up. `fov` is the vertical field of view in degrees (30 by default); give `height` instead, in metres, for an orthographic camera. `near` and `far` default to 0.01 and 100. |
| `lights` | `{ directional: [{ direction, color?, intensity? }], ambient? }`, up to four lights, colors as `#rgb` or `#rrggbb`. |
| `shadows` | `true`, or `{ size?, projection? }`: the members shadow each other under the main light (the first directional light). `size` is the shadow map's side in texels (2048 by default, up to 4096). `projection` is a 4×4 matrix (16 numbers, column by column) from the space to the light's clip space, depth 0 at the side the light comes from, for when you want to choose what the map covers yourself; without it Celesta fits the map around what casts. Off by default. |
| `blendSpace` | `'linear'` or `'encoded'`: the values the space blends see-through parts and antialiased edges in. Without it, what all its members are made for (VRM: linear), or linear when they differ. Opaque colors are the same in both. |

Inside a space, `<Vrm>` takes a placement in place of the layer props:

| Prop | What it does |
| --- | --- |
| `position` | Where the member stands, `[x, y, z]` in metres. |
| `rotation` | Three angles in degrees about x, y, and z (applied about z first, then x, then y), or a quaternion `[x, y, z, w]`. `[0, 180, 0]` turns the avatar to face away. |
| `scale` | The member's size, one number above 0. |
| `visible` | `false` leaves the member out. |
| `drawOrder` | Among see-through parts, a member with a lower number is drawn before one with a higher, whatever their distance. An integer, 0 by default. |

- **The camera and the lights** are the space's `camera` and `lights` when it has them. Otherwise the space takes them from the first member that offers them: a `<Vrm>` offers its camera when you give it `camera`, and its lights when you give it `lights`. So `<Vrm camera="bust" />` inside a space frames that avatar's bust for everyone. A space with no camera from either is an error; a space with no lights gets one default light.
- **`lookAt="camera"`** looks at the space's camera.
- **What a member does not take:** `width`, `height`, and `aspect` (the space sets the canvas), and the layer props such as `x`, `opacity`, or effects. Put those on `<Scene3D>`.
- **Timing:** `<Sequence>`, `<Loop>`, and `<FreezeFrame>` may wrap a member to give it its own clock or range. Nothing else may stand between the space and its members.
- **Physics stays with the avatar:** spring bones run in the avatar's own coordinates. Animating `position` moves the avatar without swinging its hair; to make hair and clothes follow, move the avatar with a motion or with `tracks`.
- **Shadows:** with `shadows` on the space, every VRM material that is not blended casts into the shadow map (a blended one, such as a lens or a blush, casts nothing), and MToon materials receive it: where another member (or the avatar itself) stands between a surface and the main light, the surface shows its shade color. Celesta fits the map around what casts, so a large floor or backdrop that only receives does not blur the shadows. A cut-out material casts as its whole polygons, not only its visible part. Without `shadows`, and for a `<Vrm>` on its own, nothing is shadowed, as before.
- A space holds up to 16 members, and only 3D plugin content: other layers inside it are an error.

[`demo-space.tsx`](https://github.com/celesta-studio/celesta-plugin-vrm/blob/main/demo-space.tsx) is a demo of two avatars, one walking a circle around the other.

## Motion, constraints, and spring bones

Use `motion` to play a single clip. It is shorthand for `motions={[{ src: './wave.vrma' }]}`.

```tsx
<Vrm src="./avatar.vrm" motion="./wave.vrma" />
```

`motions` plays VRM animation clips (`.vrma`, `VRMC_vrm_animation` 1.0), retargeted onto the avatar as UniVRM retargets them: each bone turns from its rest as it does in the clip, and the hips travel as far as the clip's do, scaled by the avatar's hips height over the clip's. Motions run in `from` order, and each plays until the next one starts. Before the first, the avatar stands at rest. A motion with `loop` repeats; without it, its last pose holds. Expression weights in a clip apply too, but the ones you set in `expressions` win, and `mouth` or `lipSync` sets every vowel: with either, the clip's mouth never shows. Without them, the clip moves the mouth.

If a clip has a gaze track, it moves the eyes through the avatar's bone- or expression-based look-at settings. Gaze loops or holds with the clip, and fades to or from straight ahead when only one of the blending clips has a gaze track. Set `lookAt` to direct the eyes yourself, or leave it unset to play the clip's gaze.

Use `motions` instead to loop an idle clip, fade into a wave at frame 90, then fade back to idle at frame 180. Adjust the return frame to the length of your wave.

```tsx
<Vrm
  src="./avatar.vrm"
  motions={[
    { src: './idle.vrma', loop: true },
    { src: './wave.vrma', from: 90, fadeIn: 12 },
    { src: './idle.vrma', from: 180, loop: true, fadeIn: 12 },
  ]}
/>
```

A fade is linear unless you give it a `fadeInEasing`. The blend then follows that curve, and the motion before fades out along the same curve, so with `'ease-in-out'` the wave starts slowly, takes over through the middle of the 12 frames, and settles in at the end. An overshooting easing such as `'ease-out-back'` carries the pose briefly past the new motion's.

```tsx
{ src: './wave.vrma', from: 90, fadeIn: 12, fadeInEasing: 'ease-in-out' }
```

`tracks` adds keyframed turns after the motions, in the bone's own frame from rest: the angles turn as `lookAt`'s do (as in UniVRM): `yaw` turns it to the avatar's right, `pitch` lifts it to look up, and `roll` tilts its top toward the avatar's right. Negative values turn the other way: a negative `yaw` turns to the left, a negative `pitch` nods down. `x`, `y`, and `z` on `hips` move the whole avatar, in metres. A keyframe's `frame` is a frame of the enclosing sequence; a fractional one is rounded to the nearest frame. Eye tracks are rejected if the avatar's lookAt turns the eye bones, even when the `lookAt` prop is omitted. Tracks still work with expression-based lookAt. You can also use `tracks` on its own to make the avatar nod without a VRMA clip:

```tsx
<Vrm
  src="./avatar.vrm"
  camera="bust"
  tracks={{
    head: {
      pitch: [
        { frame: 0, value: 0 },
        { frame: 12, value: -15, easing: 'ease-in-out' },
        { frame: 24, value: 0, easing: 'ease-in-out' },
      ],
    },
  }}
/>
```

The avatar's node constraints (parts that follow other parts, such as a twisting sleeve) follow every frame, in UniVRM's order. Its spring bones (hair, skirts, and other swinging parts) are stepped on a fixed 60 Hz clock from the start of the layer, so any frame is the same however you reach it: scrubbed to, played in order, or exported at 30 or 60 fps. Keep `motion`, `motions`, and `tracks` the same across a layer's frames: the plugin keeps the springs' progress for each set of them, and data that changes every frame makes every frame step the springs again from the layer's start. Put values that change per frame in `expressions`, `mouth`, and `lookAt`, which the springs do not read.

Clips to try: `test.vrma` from [pixiv/three-vrm](https://github.com/pixiv/three-vrm) (`packages/three-vrm-animation/examples/models`, MIT), and VRoid Project's free VRMA motion pack on BOOTH (pixiv). The motion pack's terms allow commercial use but not redistributing the files, and ask for the credit "Animation credits to pixiv Inc.'s VRoid Project" (in Japanese, 「キャラクターアニメーション: ピクシブ株式会社 VRoidプロジェクト」) where the video is published. Check each clip's terms before you publish a video with it.

Limits you may meet:

- A layer opens at most 256 different clips, whose files take at most 1 GiB together, and whose animation keys take at most 1 GiB once read.
- A clip is refused at load if any key time, value, or `CUBICSPLINE` tangent component exceeds 1,000,000 in absolute value. The error names the sampler.
- A moving spring swings in the avatar's space if its centre has no usable inverse at rest in 32-bit floats, or if the product of the smallest absolute scale component of the centre and each of its ancestors is below 1e-6. The scale check is conservative: scales that cancel at rest may no longer cancel as the pose changes. The load warning names the spring and the centre node.
- The springs are stepped up to 4 hours into a layer; a later frame fails with an error saying so. An avatar whose springs are expensive to step (about ten thousand nodes, or a few thousand spring–collider checks, say) reaches less: the plugin warns of it when it opens the model, and a frame past its reach fails, naming the time it reaches.
- Not read: the angle limits of `VRMC_springBone_limit` (the plugin warns when the model has them, and those joints swing past their limits) and any glTF animation but a clip's first. The springs do not react to gaze or expressions.
- There is no foot IK: as in UniVRM, a clip whose rest pose stands a little higher or lower than its animation, or an avatar whose legs are long or short for its hips' height, can leave the feet a few centimetres into or above the floor.
