# 3D VRM avatars (`@celesta-plugin/vrm`)

Renders VRM 1.0 avatars (`.vrm`) as MToon-shaded 3D layers with `.vrma` animations, procedural bone tracks, lip sync, blinking, and deterministic 60 Hz spring-bone physics. Declare with `celesta plugin add vrm` (in a Celesta source checkout, build with `node scripts/plugins/build.mts plugins/vrm` and pass `--plugin-dir plugins/dist`).

## Contents

- [Basic Vrm component and framing](#basic-vrm-component-and-framing)
- [Expressions, lip sync, blinking, lookAt, and lights](#expressions-lip-sync-blinking-lookat-and-lights)
- [VRMA motions and procedural humanoid bone tracks](#vrma-motions-and-procedural-humanoid-bone-tracks)
- [Spring bones, caching, notices, and limits](#spring-bones-caching-notices-and-limits)

## Basic Vrm component and framing

```tsx
import { Vrm } from '@celesta-plugin/vrm';

<Vrm src="./avatar.vrm" width={1920} height={1080} camera="bust" lookAt="camera"
  expressions={{ happy: 0.4 }} lipSync={voiceTrack} />
```

- **Resolution:** `width`, `height`, `aspect` (`1`–`16384` px per side; default `1920×1080`, `aspect` `16/9`). `<Vrm>` rasterizes the 3D scene directly at the layer's pixel dimensions.
- **`camera`**: `'full'` (default), `'bust'`, `'face'`, or custom `VrmCamera` `{ position: [x, y, z], target: [x, y, z], fov?: 30, near?: 0.01, far?: 100 }` in avatar space (meters, `+Y` up, avatar facing `+Z`, avatar's left at `+X`).

## Expressions, lip sync, blinking, lookAt, and lights

- **`expressions`**: `Record<string, number>` (`0`–`1` weights for VRM 1.0 presets like `happy`, `angry`, `sad`, `relaxed`, `surprised`, `blink`, `aa`, or custom blendshapes). Overrides automatic `blink` and `mouth`/`lipSync` on matching keys.
- **`mouth` / `lipSync`**: `mouth` accepts `'a' | 'i' | 'u' | 'e' | 'o' | 'closed'` or `Partial<Record<'aa' | 'ih' | 'ou' | 'ee' | 'oh', number>>`. When `mouth` is omitted, `lipSync` (`LipSyncTrack`) drives all five vowels smoothed over `mouthSmoothing` frames (default `2`; `0` snaps). Setting either overrides any vowel weights inside `.vrma` motions.
- **`blink`**: `BlinkTiming` (`{ interval?, duration?, seed? }`, default `{}`). Set `false` to disable automatic blinks without overriding a clip's blinks.
- **`lookAt`**: `'camera'`, `[x, y, z]` target in avatar meters, or `{ yaw, pitch }` in degrees (`yaw > 0` turns toward avatar's right, `pitch > 0` looks up). Overrides the clip's gaze; omit to play it. Without either, the eyes look straight ahead.
- **`lights`**: `{ directional?: [{ direction: [x, y, z], color?: '#ffffff', intensity?: 1 }], ambient?: '#000000' }` (at most 4 directional lights; values must fit finite `f32`).

## VRMA motions and procedural humanoid bone tracks

Keep `motion`, `motions`, and `tracks` **constant across frames** (spring-bone simulation caches state per static motion/track definition; computing them per frame forces re-simulation from `t = 0` on every frame!).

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
  tracks={{
    head: {
      yaw: [
        { frame: 120, value: 0 },
        { frame: 135, value: -35, easing: 'ease-in-out' },
        { frame: 165, value: -35 },
        { frame: 180, value: 0, easing: 'ease-in-out' },
      ],
    },
  }}
/>
```

- **`motion`:** One `.vrma` asset. Plays once from local frame 0 and holds the last pose. Equivalent to `motions={[{ src: './wave.vrma' }]}`; providing both props throws.
- **`motions` (`VrmMotion[]`):** `{ src: './clip.vrma', from?: 0, loop?: false, fadeIn?: 0, fadeInEasing?: 'linear' }` (`VRMC_vrm_animation` 1.0, `from` and `fadeIn` in sequence frames). `fadeInEasing` is any keyframe easing name and shapes the blend; the previous motion fades out along the same curve. A non-easing name throws. Retargets bone rotations and scales hip translation by avatar hip height. Gaze follows the clip's timing and the same fade curve, using straight ahead for a missing gaze track.
- **`tracks` (`Partial<Record<VrmHumanBone, VrmTrack>>`):** Additive keyframed bone rotations (`pitch`, `yaw`, `roll` in degrees) and `hips`-only translations (`x`, `y`, `z` in meters). Valid `VrmHumanBone` names: `hips`, `spine`, `chest`, `upperChest`, `neck`, `head`, `leftEye`, `rightEye`, `jaw`, `{left,right}{Shoulder,UpperArm,LowerArm,Hand,UpperLeg,LowerLeg,Foot,Toes}`, and finger bones `{left,right}{ThumbMetacarpal,ThumbProximal,ThumbDistal,{Index,Middle,Ring,Little}{Proximal,Intermediate,Distal}}` (note: `leftEye`/`rightEye` tracks throw if the avatar uses bone-driven `lookAt`).

## Spring bones, caching, notices, and limits

- **Deterministic physics:** Spring bones step on a fixed 60 Hz simulation clock from sequence frame 0 (up to 4 hours, or shorter on heavy rigs), producing identical poses when scrubbing or exporting at any fps.
- **Spring centre fallback:** A moving spring swings in model space if multiplying the centre's and each ancestor's minimum absolute scale gives less than `1e-6` (a conservative bound across poses), or if its rest matrix cannot be inverted in f32. The load warning names the spring and centre node.
- **Clip key bounds:** Clips with key times, values, or `CUBICSPLINE` tangent components outside ±1e6 fail at load with a sampler-specific error.
- **License notices:** Opening a `.vrm` emits the model's VRM 1.0 usage permissions as `note:` / `warning:` messages—always relay restrictive license warnings (commercial use, credit, redistribution) to the user.
- **Limits & cache:** VRM 0.x is refused (convert to VRM 1.0 first). Max `.vrm` size `1 GiB`, glTF JSON `64 MiB`, max `256` distinct `.vrma` clips per layer. Extracted textures cache in the user cache dir (override with absolute, user-owned `CELESTA_VRM_TEXTURE_CACHE`; outside Windows the plugin makes that folder private, mode `700`, and removes the cached images in it if others could write there, so point it at a dedicated folder).
- **MToon UV transforms:** The shared base color transform still applies when a resolved base image is skipped (e.g. over the decode limit or with an unsupported MIME type). A KTX2 base texture with no core image source does not supply a transform.
