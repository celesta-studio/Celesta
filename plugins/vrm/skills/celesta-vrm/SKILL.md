---
name: celesta-vrm
description: Draw VRM 1.0 avatars (.vrm) as a 3D layer in a Celesta video with MToon shading, expressions, lip sync, look-at, cameras, lights, VRMA motions, bone tracks and spring bones. Use when a project imports `@celesta-plugin/vrm` (Vrm) or uses a .vrm or .vrma file.
---

# VRM avatars for Celesta (`@celesta-plugin/vrm`)

The `vrm` plugin draws VRM 1.0 avatars (`.vrm`) as a 3D layer,
MToon-shaded as UniVRM draws them. It is in the registry (`celesta plugin
add vrm`, with Celesta's version on a pre-release; the desktop app reads the
`celesta.lock` of a trusted project and runs the locked versions, offering
to download them on opening a project whose locked plugins are missing). From a checkout of the Celesta repository, build `plugins/vrm` with
`node scripts/plugins/build.mts plugins/vrm` (after `pnpm install && pnpm
run build:runtime` at the repository root); it writes `plugins/dist/vrm`,
which the user copies into a plugin folder, or name `plugins/dist` with
`--plugin-dir`. To export video from a source checkout, build the media
plugin with it (`node scripts/plugins/build.mts plugins/vrm plugins/ffmpeg`),
so `--plugin-dir plugins/dist` names both.

If generating tangents for an MToon normal map exceeds the loading limits,
the avatar still opens with default tangents on the affected mesh primitive.
The load warning names that primitive; its normal-map shading may differ.

MToon keeps its shared base color UV transform when a resolved base image is
skipped (for example, over the decode limit or with an unsupported MIME
type). A KTX2 base texture with no core image source does not supply a
transform.

```tsx
import { Vrm } from '@celesta-plugin/vrm';

<Vrm src="./avatar.vrm" camera="bust" lookAt="camera" expressions={{ happy: 0.4 }} mouth="a" />
```

- `width`, `height`, `aspect`: the layer's size in pixels (both, or one
  and `aspect`, default 16:9; `aspect` alone keeps 1920 wide; none is
  1920×1080). Each side, given or computed, is 1 to 16384, or `<Vrm>`
  throws. It is drawn at that resolution, not scaled.
- `expressions`: weights 0..1 by VRM preset (`happy`, `aa`, `blink`, …) or
  the model's custom names; they win over `blink` and the mouth. `mouth`:
  `'a'`…`'o'`, `'closed'`, or vowel weights (`aa ih ou ee oh`).
  `lipSync` (a `LipSyncTrack`) with `mouthSmoothing` (frames, default 2)
  when `mouth` is absent. Either sets all five vowels (the rest 0), so a
  motion's vowels never leak through a closed or silent mouth; with
  neither, a motion's vowels play. `blink`: automatic blink timing. Set
  `false` to disable automatic blinks without overriding a clip's blinks.
- `lookAt`: `'camera'`, `[x, y, z]` in the avatar's space (metres, +Y up,
  facing +Z, its left at +X), or `{ yaw, pitch }` in degrees (yaw
  positive to the avatar's right, pitch positive up). Overrides the
  clip's gaze; omit to play it. Without either, the eyes look straight ahead.
- `camera`: `'full'` (default), `'bust'`, `'face'`, or
  `{ position, target, fov?, near?, far? }`. Presets frame the avatar at
  rest on the layer's shape; `full` also fits a prop held out sideways,
  which moves the avatar off centre.
- `lights`: `{ directional: [{ direction, color, intensity }], ambient }`,
  at most 4 (a fifth throws), colours `#rgb`/`#rrggbb`; without
  `ambient`, the ambient is black. Default, the plugin's reference light
  (Unity's default light and ambient). `intensity`, and colour times
  `intensity`, must stay finite in f32, or the frame fails naming
  `lights.directional[i].intensity`.
- On open it reports the model's terms of use as notices; a term that
  likely forbids the video (author only, separately licensed people only,
  no commercial use, credit required) is a `warning`, and a term the file
  omits counts as VRM 1.0's strict default. It still draws: relay the
  terms, the user decides. Plain glTF PBR materials draw as flat base
  colour, with a note.
- First-person-only meshes are hidden (UniVRM's third-person view); a node
  annotated twice keeps its first annotation, as UniVRM, and each later
  one warns. Unknown humanoid bone and expression preset names in avatars
  are ignored with warnings; required humanoid bones must still be present.
  Repeated warnings of one kind list 20, then `and N more …`.
- Emission: `KHR_materials_emissive_strength`, else
  `VRMC_materials_hdr_emissiveMultiplier` (as UniVRM); a multiplier that is
  not a finite number refuses the model.
- Files: over 1 GiB, or glTF JSON over 64 MiB, refused. `src` may be a
  `.gltf` with `data:` URI buffers, but those are JSON too, so the whole
  `.gltf` is capped at 64 MiB. Buffers or images in other files: refused.
  Avatars and animation clips can declare supported VRM extensions in
  `extensionsRequired`; unsupported required extensions still refuse the file.
- Textures are written as image files to a cache: `celesta-plugin-vrm` in
  the user's cache folder, or `CELESTA_VRM_TEXTURE_CACHE`, which must be
  an absolute path to a real, dedicated folder of the user's own. Outside
  Windows the plugin makes the folder private (mode `700`) and removes
  its cached images if others could write there. Each open removes images
  unused for 30 days, then the least recently used past 2 GiB, and
  temporary files a crashed write left;
  images used within a day stay, and files the plugin did not write are
  never touched.
- Not yet: VRM 0.x (refused, with how to convert it to 1.0).

## Several avatars in one 3D space

A `<Vrm>` alone is a flat layer with its own camera; two of them only stack. To make models occlude each other by position, wrap them in `<Scene3D>` from `@celesta.studio/react`. The space is the layer; each `<Vrm>` inside is a member.

```tsx
import { Scene3D } from '@celesta.studio/react';
import { Vrm } from '@celesta-plugin/vrm';

<Scene3D width={1920} height={1080} camera={{ position: [0, 1.2, 4.5], target: [0, 0.9, 0] }}>
  <Vrm src="./host.vrm" lookAt="camera" />
  <Vrm src="./guest.vrm" position={[1, 0, -0.5]} rotation={[0, -30, 0]} scale={0.9} />
</Scene3D>
```

- **`<Scene3D>` props:** `width`, `height` (required), `camera` `{ position, target, up?, fov?: 30, height?, near?: 0.01, far?: 100 }` (`height` in meters makes it orthographic; not with `fov`), `lights` `{ directional: [{ direction, color?: '#ffffff', intensity?: 1 }], ambient?: '#000000' }` (max 4), `shadows` (`true` or `{ size?: 2048, projection? }`, size max 4096; off by default), `blendSpace` (`'linear'` | `'encoded'`; VRM-only spaces blend linear), plus the common layer props, which apply to the whole space.
- **Member props on `<Vrm>`:** `position` `[x, y, z]` meters, `rotation` `[x, y, z]` degrees (applied z, then x, then y) or quaternion `[x, y, z, w]`, `scale` (one number > 0), `visible`, `drawOrder` (integer; lower draws first among see-through parts), `id`.
- **Not allowed on a member:** `width`/`height`/`aspect` and layer props (`x`, `y`, `opacity`, effects, `blendMode`, …) throw. Put them on `<Scene3D>`.
- **Camera and lights:** the space's own win. Without them the space takes those of the first member given a `camera` / `lights` prop (`<Vrm camera="bust" />` frames the whole space on that avatar). No camera anywhere throws; no lights gives one default light. `lookAt="camera"` looks at the space's camera.
- **Timing:** only `<Sequence>`, `<Loop>`, `<FreezeFrame>` may wrap a member (timing props only). Any other element inside `<Scene3D>` throws. Max 16 members.
- **Physics:** spring bones run in the avatar's own coordinates. Animating `position` does not swing hair; move the avatar with a motion or `tracks` for that.
- **Shadows:** with `shadows` on the space, every VRM material that is not blended casts (cut-out ones as whole polygons) and MToon materials receive (a shadowed surface shows its shade color) under the main light, the first directional light. The map is fitted around what casts; `shadows.projection` (a 4×4 matrix to the light's clip space) overrides the fit. A `<Vrm>` alone is never shadowed.

## Motion, constraints, and spring bones

```tsx
<Vrm src="./avatar.vrm" motion="./wave.vrma" />
```

```tsx
<Vrm
  src="./avatar.vrm"
  motions={[
    { src: './walk.vrma', loop: true },
    { src: './idle.vrma', from: 90, loop: true, fadeIn: 15, fadeInEasing: 'ease-in-out' },
  ]}
  // Look over the avatar's left shoulder and back.
  tracks={{
    head: {
      yaw: [
        { frame: 120, value: 0 },
        { frame: 135, value: -40, easing: 'ease-in-out' },
        { frame: 165, value: -40 },
        { frame: 180, value: 0, easing: 'ease-in-out' },
      ],
    },
  }}
/>
```

- `motion`: one `.vrma` asset, played once from local frame 0. It is
  shorthand for `motions={[{ src: './wave.vrma' }]}` and holds the ending
  pose. Giving both props throws. Set `blink={false}` to let a clip's blink
  track play instead of the automatic blink.
- `motions`: `[{ src, from?, loop?, fadeIn?, fadeInEasing? }]`, `src` a `.vrma`
  (`VRMC_vrm_animation` 1.0); `from` and `fadeIn` in frames of the
  enclosing sequence (default 0). Retargeted as UniVRM does: each bone's
  turn from rest, and the hips' travel scaled by the avatar's hips height
  over the clip's. Motions run in `from` order, each until the next
  starts; before the first the avatar rests; `loop` repeats, otherwise the
  last pose holds; `fadeIn` blends from the motion before, along
  `fadeInEasing` (any keyframe `easing`, default `'linear'`; the motion
  before fades out along the same curve). A clip's
  expression weights apply, but `expressions` wins key by key, and
  `mouth` or `lipSync` sets every vowel over the clip's. A
  non-finite `from`, a negative or non-finite `fadeIn`, or a
  `fadeInEasing` that is not an easing name, throws.
  The clip's gaze follows its playback and the same fade curve, using
  straight ahead for a missing gaze track.
- `tracks`: `{ bone: { pitch?, yaw?, roll?, x?, y?, z? } }`, each a list
  of `{ frame, value, easing? }` (a fractional frame is rounded to the
  nearest), on top of the motions in the bone's frame from rest: degrees,
  turning as `lookAt`'s angles do: `yaw` to the avatar's right, `pitch`
  up, `roll` top to the avatar's right (negative `yaw` turns left,
  negative `pitch` nods down). `x`, `y`, `z`: metres, `hips` only (moves the avatar).
  An unknown bone or axis, `x`/`y`/`z` off the hips, an empty axis, or a
  non-finite frame or value throws. Eye tracks are rejected if the
  avatar's lookAt turns the eye bones, even when the `lookAt` prop is
  omitted. Expression-based lookAt does not block eye tracks.
- Node constraints follow every frame, in UniVRM's order. Spring bones
  (hair, skirts) step on a fixed 60 Hz clock from the layer's start, so
  any frame is the same however it is reached: scrubbed, played, or
  exported at 30 or 60 fps.
- Keep `motion`, `motions`, and `tracks` constant across a layer's frames. The
  plugin keeps the springs' progress per set of them; data computed from
  the frame makes every frame step the springs from 0 s again. Per-frame
  values go in `expressions`, `mouth`, `lookAt` (the springs read none).
- Limits: 256 distinct clips a layer, 1 GiB of clip files and 1 GiB of
  their keys together; springs step up to 4 h into a layer (a later frame
  fails); an avatar whose springs are costly to step (about ten thousand
  nodes, or a few thousand spring–collider checks) reaches less, warns
  when it opens, and fails past its reach, naming the time.
- Clips with key times, values, or `CUBICSPLINE` tangent components
  outside ±1e6 fail at load; the error names the sampler.
- A moving spring's centre is dropped if the product of its and each
  ancestor's smallest absolute scale is below `1e-6` (a conservative bound
  across poses), or if its rest matrix cannot be inverted in f32. The
  spring swings in model space and the load warning names the spring and
  the centre node.
- Not read: `VRMC_springBone_limit` (warned; those joints swing past their
  limits), glTF animations after a clip's
  first. Springs ignore gaze and expressions. No foot IK: as in
  UniVRM, a clip's rest hips offset or the avatar's leg proportions can
  leave the feet a few cm into or above the floor.
- Clips: `test.vrma` from pixiv/three-vrm (MIT); VRoid Project's free VRMA
  motion pack on BOOTH (pixiv): commercial use allowed, the files may not
  be redistributed, and the credit
  「キャラクターアニメーション: ピクシブ株式会社 VRoidプロジェクト」 (in
  English, "Animation credits to pixiv Inc.'s VRoid Project") is required
  where the video is published. Relay each clip's terms to the user.
