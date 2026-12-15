import { Easings, Scene3D, Sequence, interpolate, sceneAt, useCurrentFrame } from '@celesta.studio/react';
import { Vrm } from '@celesta-plugin/vrm';
import { useLayout } from './layout';
import type { Layout } from './layout';
import { SCENE_FIELDS, colorsOf } from './theme';
import { BAR, BEAT, DURATION, FPS, OPEN, OPEN_LENGTH, OUTRO_AT, OUTRO_LENGTH, SCENE_LIST, chapterAt } from './timeline';

// The film's one 3D space (<Scene3D>, new in 0.12.0), drawn between each
// scene's back (the ground and its name) and its front (the page), so the
// avatar stands in front of the type and behind the interface. One space
// runs the whole film: a camera placed for every scene, a white key light
// and a light of the scene's hue from behind, and the avatar, moved by one
// set of keyframed bone tracks. In the outro two more members stand beside
// her, and the three shadow each other.
//
// The avatar is RadDoll V3 by まおー (@三丁目の魔界), converted to VRM 1.0
// with ../vrm0-to-vrm1.py. It is not in the repository: see assets/README.md.
export const AVATAR = './v0.12.0/assets/RadDollV3.vrm';

/** The height of her head's middle, in metres: what a shot places. */
const HEAD = 1.05;
const FOV = 30;
const RAD = Math.PI / 180;

/**
 * A shot: `s` is the scale at her distance in pixels a metre, `head` where
 * her head sits on the canvas, `yaw` and `pitch` where the camera stands
 * around her (degrees), `orbit` and `push` how it drifts (degrees and log
 * scale a second).
 */
interface Shot { s: number; head: readonly [number, number]; yaw: number; pitch: number; orbit?: number; push?: number }
interface View { position: [number, number, number]; target: [number, number, number]; dx: number }

function view(shot: Shot, layout: Layout, seconds: number): View {
  const s = shot.s * Math.exp((shot.push ?? 0) * seconds);
  const distance = layout.height / (2 * Math.tan((FOV / 2) * RAD) * s);
  const yaw = (shot.yaw + (shot.orbit ?? 0) * seconds) * RAD;
  const pitch = shot.pitch * RAD;
  const y = HEAD - (layout.height / 2 - shot.head[1]) / s;
  return {
    position: [distance * Math.sin(yaw) * Math.cos(pitch), y + distance * Math.sin(pitch), distance * Math.cos(yaw) * Math.cos(pitch)],
    target: [0, y, 0],
    dx: shot.head[0] - layout.width / 2,
  };
}

const mix = (a: View, b: View, p: number): View => ({
  position: [0, 1, 2].map((i) => a.position[i] + (b.position[i] - a.position[i]) * p) as View['position'],
  target: [0, 1, 2].map((i) => a.target[i] + (b.target[i] - a.target[i]) * p) as View['target'],
  dx: a.dx + (b.dx - a.dx) * p,
});

/** Each feature's angle on her; MORE's and the outro's follow. */
const ANGLES: readonly (readonly [yaw: number, pitch: number, orbit: number, scale: number])[] = [
  [-16, 5, 2.2, 1], [18, 3, -2, 1.04], [-8, 8, 1.6, 0.96], [24, 2, -2.4, 1.08], [-24, 6, 2, 1],
  [10, 0, -1.8, 1.1], [-14, 9, 2.4, 0.94], [20, 4, -2, 1.04], [-20, 2, 2.6, 1.1], [12, 7, -2.2, 1],
];

function shots(layout: Layout) {
  const p = layout.portrait;
  const page = (i: number): Shot => {
    const [yaw, pitch, orbit, scale] = ANGLES[i % ANGLES.length];
    return { s: (p ? 900 : 900) * scale, head: p ? [780, 540] : [338, 300], yaw, pitch, orbit, push: 0.012 };
  };
  return {
    far: { s: layout.height / (2 * Math.tan((FOV / 2) * RAD) * 30), head: p ? [540, 820] : [960, 452], yaw: 0, pitch: 2 } as Shot,
    title: { s: p ? 720 : 548, head: p ? [540, 820] : [960, 452], yaw: 0, pitch: 2, orbit: 3, push: 0.016 } as Shot,
    page,
    more: { s: p ? 900 : 880, head: p ? [780, 440] : [330, 310], yaw: 14, pitch: 4, orbit: -2, push: 0.012 } as Shot,
    outro: { s: p ? 500 : 470, head: p ? [540, 640] : [960, 540], yaw: -6, pitch: 3, orbit: 1.5, push: 0.01 } as Shot,
  };
}

/** The scene a frame is in; past the end, the last. */
const sceneOf = (frame: number) => sceneAt(SCENE_LIST, Math.max(0, frame)) ?? SCENE_LIST.scenes[SCENE_LIST.scenes.length - 1];

/** The camera at a frame of the film. */
function cameraAt(frame: number, layout: Layout): View {
  const all = shots(layout);
  const scene = sceneOf(frame);
  const local = frame - scene.from;
  if (scene.index === 0) {
    // Thirty metres out, in to the title, and from the last bar on to the first feature's angle.
    const dolly = interpolate(local, [OPEN.dolly, OPEN.title - 4], [0, 1], { easing: Easings.easeOutExpo, extrapolateRight: 'clamp' });
    const s = all.far.s * Math.exp(Math.log(all.title.s / all.far.s) * dolly);
    const held = view({ ...all.title, s }, layout, Math.max(0, local - OPEN.title) / FPS);
    const push = interpolate(local, [OPEN.push, OPEN_LENGTH - 1], [0, 1], { easing: Easings.easeInOutCubic, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
    return push > 0 ? mix(held, view(all.page(0), layout, 0), push) : held;
  }
  const shot = scene.id === 'more' ? all.more : scene.id === 'outro' ? all.outro : all.page(scene.index - 1);
  return view(shot, layout, local / FPS);
}

// The choreography: a pose is a set of bone angles (degrees; a missing bone
// rests), and the film names a pose at a frame. The tracks are built once
// and stay the same on every frame, so the plugin simulates her hair, ears
// and tail in one pass from frame 0.
type Channel = `${string}.${'yaw' | 'pitch' | 'roll' | 'x' | 'y' | 'z'}`;
type Pose = Readonly<Record<Channel, number>>;

const ARMS_DOWN = { 'leftUpperArm.roll': -66, 'rightUpperArm.roll': 66, 'leftLowerArm.yaw': 16, 'rightLowerArm.yaw': -16 } as const;
const POSES = {
  rest: { ...ARMS_DOWN },
  /** Her left hand, on the right of the frame, held out to the page. */
  present: { ...ARMS_DOWN, 'leftUpperArm.roll': -40, 'leftUpperArm.yaw': 30, 'leftLowerArm.yaw': 48, 'leftHand.roll': 12, 'spine.yaw': -8, 'head.roll': -6 },
  cheer: { 'leftUpperArm.roll': 50, 'rightUpperArm.roll': -50, 'leftLowerArm.roll': 26, 'rightLowerArm.roll': -26, 'spine.pitch': 5 },
  waveOut: { ...ARMS_DOWN, 'rightUpperArm.roll': -30, 'rightLowerArm.roll': -40, 'head.roll': 8, 'spine.roll': 3 },
  waveIn: { ...ARMS_DOWN, 'rightUpperArm.roll': -30, 'rightLowerArm.roll': -86, 'head.roll': 8, 'spine.roll': 3 },
  think: { ...ARMS_DOWN, 'leftLowerArm.yaw': 62, 'rightLowerArm.yaw': -62, 'head.roll': 10, 'head.yaw': 9, 'spine.yaw': 9 },
  lean: { ...ARMS_DOWN, 'leftUpperArm.roll': -48, 'rightUpperArm.roll': 48, 'spine.pitch': -9, 'chest.pitch': -5, 'head.roll': -7, 'spine.yaw': -10 },
} satisfies Record<string, Pose>;
type PoseName = keyof typeof POSES;
type Cue = readonly [frame: number, pose: PoseName, half?: number];

interface TrackKey { frame: number; value: number; easing?: 'ease-in-out' }
type Tracks = Record<string, Record<string, TrackKey[]>>;

function tracksOf(cues: readonly Cue[], bob: { from: number; to: number } | null): Tracks {
  const channels = new Set<Channel>();
  for (const [, pose] of cues) for (const channel of Object.keys(POSES[pose]) as Channel[]) channels.add(channel);
  const tracks: Tracks = {};
  const put = (channel: string, keys: TrackKey[]) => {
    const [bone, axis] = channel.split('.');
    // Keys in order, one a frame: a later key on the same frame wins.
    const sorted = keys.slice().sort((a, b) => a.frame - b.frame).filter((key, i, all) => i === all.length - 1 || all[i + 1].frame > key.frame);
    (tracks[bone] ??= {})[axis] = sorted;
  };
  for (const channel of channels) {
    const value = (pose: PoseName) => (POSES[pose] as Pose)[channel] ?? 0;
    const keys: TrackKey[] = [{ frame: 0, value: value(cues[0][1]) }];
    for (let i = 1; i < cues.length; i++) {
      const [frame, pose, half = 5] = cues[i];
      keys.push({ frame: frame - half, value: value(cues[i - 1][1]) }, { frame: frame + half, value: value(pose), easing: 'ease-in-out' });
    }
    put(channel, keys);
  }
  if (bob) {
    // On every beat her head dips and her hips drop a little, and come back before the next.
    const nod: TrackKey[] = [{ frame: 0, value: 0 }];
    const drop: TrackKey[] = [{ frame: 0, value: 0 }];
    for (let frame = bob.from; frame < bob.to; frame += BEAT) {
      nod.push({ frame: frame - 3, value: 0 }, { frame, value: -4.5, easing: 'ease-in-out' }, { frame: frame + 8, value: 0, easing: 'ease-in-out' });
      drop.push({ frame: frame - 3, value: 0 }, { frame, value: -0.014, easing: 'ease-in-out' }, { frame: frame + 8, value: 0, easing: 'ease-in-out' });
    }
    put('head.pitch', nod);
    put('hips.y', drop);
  }
  return tracks;
}

/** A wave: the forearm out and in, four times a bar, from `from` for `bars`. */
const wave = (from: number, bars: number): Cue[] =>
  Array.from({ length: bars * 8 }, (_, i) => [from + Math.round(i * BEAT / 2), i % 2 ? 'waveIn' : 'waveOut', i === 0 ? 5 : 3] as const);

/** Her pose in each feature, in order. */
const FEATURE_POSES: readonly PoseName[] = ['present', 'think', 'lean', 'present', 'think', 'cheer', 'present', 'lean', 'cheer', 'present'];

const LEAD_CUES: readonly Cue[] = [
  [0, 'rest'],
  [OPEN.title, 'cheer', 4],
  [OPEN.title + BAR - 8, 'rest'],
  [OPEN.push + 20, 'present'],
  ...FEATURE_POSES.slice(1).map((pose, i) => [chapterAt(i + 1), pose] as const),
  // KEYFRAMES ends on a wave.
  ...wave(chapterAt(3) + BAR, 1),
  [chapterAt(10), 'think'],
  [OUTRO_AT, 'rest', 4],
  ...wave(OUTRO_AT + BAR, 2),
  [OUTRO_AT + 3 * BAR, 'rest'],
];
const LEAD_TRACKS = tracksOf(LEAD_CUES.slice().sort((a, b) => a[0] - b[0]), { from: OPEN.title, to: DURATION - BAR });

// The outro's two, on their own clocks from its first frame.
const LEFT_TRACKS = tracksOf([[0, 'rest'], [BAR - 10, 'cheer'], [2 * BAR, 'think'], [3 * BAR, 'rest']], { from: 0, to: OUTRO_LENGTH - BAR });
const RIGHT_TRACKS = tracksOf([[0, 'rest'], [BEAT, 'present'], [2 * BAR, 'cheer'], [3 * BAR, 'rest']], { from: 0, to: OUTRO_LENGTH - BAR });

/** Her face in each scene: the open, the ten features, MORE, the outro. */
const FACES: readonly Record<string, number>[] = [
  { relaxed: 0.3 },
  { happy: 0.5 }, { relaxed: 0.6 }, { surprised: 0.35 }, { happy: 0.7 }, { relaxed: 0.5 },
  { happy: 0.9 }, { happy: 0.4 }, { relaxed: 0.7 }, { happy: 0.9 }, { happy: 0.5 },
  { relaxed: 0.5 }, { happy: 0.8 },
];

export function Cast() {
  const frame = useCurrentFrame();
  const layout = useLayout();
  const scene = sceneOf(frame);
  const camera = cameraAt(frame, layout);
  const hue = colorsOf(SCENE_FIELDS[scene.index]).main;
  const outro = frame - OUTRO_AT;
  // The two beside her step out from behind her as the outro starts.
  const out = interpolate(outro, [2, 16], [0, 1], { easing: Easings.easeOutCubic, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
  const side = layout.portrait ? 0.4 : 0.6;
  return (
    <Scene3D x={camera.dx} width={layout.width} height={layout.height}
      camera={{ position: camera.position, target: camera.target, fov: FOV, far: 200 }}
      lights={{
        directional: [
          { direction: [-0.38, -0.62, -0.7], color: '#ffffff' },
          { direction: [0.62, -0.1, 0.78], color: hue, intensity: 1.5 },
        ],
        ambient: '#3c3f4a',
      }}
      shadows>
      <Vrm src={AVATAR} tracks={LEAD_TRACKS} lookAt="camera" expressions={FACES[scene.index]} />
      <Sequence from={OUTRO_AT}>
        <Vrm src={AVATAR} position={[-side * out, 0, -0.3 * out]} rotation={[0, 16, 0]} scale={0.92} tracks={LEFT_TRACKS} lookAt="camera" expressions={{ happy: 0.7 }} />
        <Vrm src={AVATAR} position={[side * out, 0, -0.3 * out]} rotation={[0, -16, 0]} scale={0.92} tracks={RIGHT_TRACKS} lookAt="camera" expressions={{ relaxed: 0.6 }} />
      </Sequence>
    </Scene3D>
  );
}
