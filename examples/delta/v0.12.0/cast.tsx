import { Easings, Scene3D, Sequence, interpolate, sceneAt, useCurrentFrame } from '@celesta.studio/react';
import { Vrm } from '@celesta-plugin/vrm';
import { useLayout } from './layout';
import type { Layout } from './layout';
import { SCENE_FIELDS, colorsOf } from './theme';
import { BAR, BEAT, DURATION, FPS, OPEN, OPEN_LENGTH, OUTRO_AT, OUTRO_LENGTH, SCENE_LIST, chapterAt, frames } from './timeline';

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
    const dolly = interpolate(local, [OPEN.dolly, OPEN.title - frames(4)], [0, 1], { easing: Easings.easeOutExpo, extrapolateRight: 'clamp' });
    const s = all.far.s * Math.exp(Math.log(all.title.s / all.far.s) * dolly);
    const held = view({ ...all.title, s }, layout, Math.max(0, local - OPEN.title) / FPS);
    const push = interpolate(local, [OPEN.push, OPEN_LENGTH - 1], [0, 1], { easing: Easings.easeInOutCubic, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
    return push > 0 ? mix(held, view(all.page(0), layout, 0), push) : held;
  }
  const shot = scene.id === 'more' ? all.more : scene.id === 'outro' ? all.outro : all.page(scene.index - 1);
  return view(shot, layout, local / FPS);
}

// The choreography. A pose is a set of bone angles (degrees; a missing bone
// rests) and a stance: where her weight is, how far her knees are bent,
// which leg is free. The film names a pose at a frame. Between poses the
// values ease, and on top of them she moves to the beat: her knees give on
// every beat and her weight goes from one leg to the other every two. Her
// feet stay where they are on the floor: each leg's angles are solved from
// where the hips are and where that ankle is (two-bone inverse kinematics).
// The result is sampled into bone tracks once; the tracks are the same on
// every frame, so the plugin simulates her hair, ears, tail and sleeves in
// one pass from frame 0.
type Pose = Readonly<Record<string, number>>;

const ARMS_DOWN = { 'leftUpperArm.roll': -66, 'rightUpperArm.roll': 66, 'leftLowerArm.yaw': 16, 'rightLowerArm.yaw': -16 } as const;
// Stance keys: `shift` is the hips' way to her left (metres), `crouch` their
// way down, `freeL` and `freeR` (0 to 1) take the weight off a leg: its heel
// lifts and its knee comes forward. `tiptoe` (0 to 1) lifts both heels.
const POSES = {
  rest: { ...ARMS_DOWN, 'stance.crouch': 0.008 },
  /** Her left hand, on the right of the frame, held out to the page. */
  present: { ...ARMS_DOWN, 'leftUpperArm.roll': -40, 'leftUpperArm.yaw': 30, 'leftLowerArm.yaw': 48, 'leftHand.roll': 12, 'spine.yaw': -8, 'head.roll': -6,
    'stance.shift': -0.034, 'stance.crouch': 0.012, 'stance.freeL': 0.8 },
  cheer: { 'leftUpperArm.roll': 50, 'rightUpperArm.roll': -50, 'leftLowerArm.roll': 26, 'rightLowerArm.roll': -26, 'spine.pitch': 5, 'stance.tiptoe': 1 },
  waveOut: { ...ARMS_DOWN, 'rightUpperArm.roll': -30, 'rightLowerArm.roll': -40, 'head.roll': 8, 'spine.roll': 3, 'stance.shift': 0.034, 'stance.crouch': 0.012, 'stance.freeR': 0.7 },
  waveIn: { ...ARMS_DOWN, 'rightUpperArm.roll': -30, 'rightLowerArm.roll': -86, 'head.roll': 8, 'spine.roll': 3, 'stance.shift': 0.034, 'stance.crouch': 0.012, 'stance.freeR': 0.7 },
  think: { ...ARMS_DOWN, 'leftLowerArm.yaw': 62, 'rightLowerArm.yaw': -62, 'head.roll': 10, 'head.yaw': 9, 'spine.yaw': 9, 'stance.shift': 0.038, 'stance.crouch': 0.014, 'stance.freeR': 0.9 },
  lean: { ...ARMS_DOWN, 'leftUpperArm.roll': -48, 'rightUpperArm.roll': 48, 'spine.pitch': -9, 'chest.pitch': -5, 'head.roll': -7, 'spine.yaw': -10,
    'stance.shift': -0.02, 'stance.crouch': 0.045 },
} satisfies Record<string, Pose>;
type PoseName = keyof typeof POSES;
type Cue = readonly [frame: number, pose: PoseName, half?: number];

interface TrackKey { frame: number; value: number }
type Tracks = Record<string, Record<string, TrackKey[]>>;

// Her legs, measured from the avatar's rest pose (metres): hip joint to
// knee, knee to ankle, and how far the hip joint is above the ankle.
const THIGH = 0.252;
const SHIN = 0.35;
const LEG = 0.602;
const DEG = 180 / Math.PI;
const smooth = (t: number) => { const x = Math.max(0, Math.min(1, t)); return x * x * (3 - 2 * x); };

/** One leg's angles: the hip joint moved by `hip` from rest, the ankle by `ankle` (x to her left, y up, z forward). */
function leg(hip: readonly [number, number, number], ankle: readonly [number, number, number], toe: number) {
  const x = ankle[0] - hip[0];
  const y = -LEG + ankle[1] - hip[1];
  const z = ankle[2] - hip[2];
  // A leg is never quite straight: a locked knee snaps as it unlocks.
  const d = Math.min(Math.hypot(x, y, z), THIGH + SHIN - 0.0015);
  const flex = Math.PI - Math.acos((THIGH * THIGH + SHIN * SHIN - d * d) / (2 * THIGH * SHIN));
  const lift = Math.acos((THIGH * THIGH + d * d - SHIN * SHIN) / (2 * THIGH * d));
  const forward = Math.atan2(z, -y) + lift;
  const side = Math.atan2(x, -y);
  return {
    upperPitch: forward * DEG, upperRoll: side * DEG, lowerPitch: -flex * DEG,
    // The foot undoes the leg's lean, so the sole stays on the floor; `toe` points it down.
    footPitch: (flex - forward) * DEG - toe, footRoll: -side * DEG,
  };
}

/** A key every tenth of a second. */
const SAMPLE = frames(3);

/** `groove` is the span she moves to the beat in, and `side` which leg takes the first beat (1: her left). */
function tracksOf(cues: readonly Cue[], groove: { from: number; to: number; side?: number } | null): Tracks {
  const last = Math.max(cues[cues.length - 1][0] + frames(30), groove ? groove.to + BAR : 0);
  const channels = new Set<string>();
  for (const [, pose] of cues) for (const channel of Object.keys(POSES[pose])) channels.add(channel);
  /** A pose channel at a frame: the cue before, eased into the cue after around its frame. */
  const at = (channel: string, frame: number) => {
    let value = (POSES[cues[0][1]] as Pose)[channel] ?? 0;
    for (let i = 1; i < cues.length; i++) {
      const [cue, pose, half = frames(6)] = cues[i];
      if (frame <= cue - half) break;
      const to = (POSES[pose] as Pose)[channel] ?? 0;
      value += (to - value) * smooth((frame - (cue - half)) / (2 * half));
    }
    return value;
  };
  const sampled: Record<string, TrackKey[]> = {};
  // Rounded (a hundredth of a degree, a tenth of a millimetre): the tracks go to the plugin as JSON on every frame.
  const put = (channel: string, frame: number, value: number) => {
    const unit = channel.split('.')[1].length === 1 ? 1e4 : 1e2;
    (sampled[channel] ??= []).push({ frame, value: Math.round(value * unit) / unit });
  };

  for (let frame = 0; frame <= last; frame += SAMPLE) {
    // How much she moves to the beat here: in over a bar, out over a bar.
    const amount = groove ? smooth((frame - groove.from) / BAR + 0.5) * smooth((groove.to - frame) / BAR) : 0;
    const beats = groove ? (frame - groove.from) / BEAT : 0;
    // The knees give on the beat and come back before the next; the weight is over one leg on a beat, the other on the next.
    const dip = amount * 0.02 * Math.pow(0.5 + 0.5 * Math.cos(2 * Math.PI * beats), 1.6);
    const sway = amount * (groove?.side ?? 1) * 0.02 * Math.cos(Math.PI * beats);
    const breath = Math.sin((frame / FPS) * 1.9);
    const tiptoe = at('stance.tiptoe', frame);
    const free = { left: at('stance.freeL', frame), right: at('stance.freeR', frame) };
    const hips: [number, number, number] = [
      at('stance.shift', frame) + sway,
      -(at('stance.crouch', frame) + dip) + 0.034 * tiptoe + 0.002 * breath,
      -0.006 * dip / 0.02,
    ];
    put('hips.x', frame, hips[0]);
    put('hips.y', frame, hips[1]);
    put('hips.z', frame, hips[2]);
    for (const name of ['left', 'right'] as const) {
      const off = free[name];
      // A free leg: the heel up, the ankle a little forward and in; on tiptoe, both heels up.
      const heel = 22 * off + 30 * tiptoe;
      const ankle: [number, number, number] = [(name === 'left' ? -1 : 1) * 0.012 * off, 0.024 * off + 0.034 * tiptoe, 0.05 * off];
      const angles = leg(hips, ankle, heel);
      const Name = name === 'left' ? 'left' : 'right';
      put(`${Name}UpperLeg.pitch`, frame, angles.upperPitch);
      put(`${Name}UpperLeg.roll`, frame, angles.upperRoll);
      put(`${Name}LowerLeg.pitch`, frame, angles.lowerPitch);
      put(`${Name}Foot.pitch`, frame, angles.footPitch);
      put(`${Name}Foot.roll`, frame, angles.footRoll);
    }
    // Above the hips: the spine leans back over the standing leg, the head stays level, the arms swing a little.
    const lean = (hips[0] / 0.02) * 1.6;
    const extra: Record<string, number> = {
      'spine.roll': -lean, 'chest.roll': -lean * 0.6, 'head.roll': lean * 0.9,
      'spine.pitch': -dip * 90, 'chest.pitch': 0.8 * breath, 'head.pitch': -dip * 150,
      'leftUpperArm.roll': -dip * 160 - 0.6 * breath, 'rightUpperArm.roll': dip * 160 + 0.6 * breath,
    };
    for (const channel of new Set([...channels, ...Object.keys(extra)])) {
      if (channel.startsWith('stance.')) continue;
      put(channel, frame, at(channel, frame) + (extra[channel] ?? 0));
    }
  }

  const tracks: Tracks = {};
  for (const [channel, keys] of Object.entries(sampled)) {
    const [bone, axis] = channel.split('.');
    (tracks[bone] ??= {})[axis] = thin(keys, axis.length === 1 ? 0.0008 : 0.3);
  }
  return tracks;
}

/** Drops the keys a straight line between their neighbours already gives, within `tolerance`. */
function thin(keys: TrackKey[], tolerance: number): TrackKey[] {
  const kept = [keys[0]];
  let from = 0;
  for (let i = 2; i < keys.length; i++) {
    const a = keys[from];
    const b = keys[i];
    let fits = true;
    for (let j = from + 1; j < i && fits; j++) {
      const line = a.value + (b.value - a.value) * (keys[j].frame - a.frame) / (b.frame - a.frame);
      fits = Math.abs(line - keys[j].value) <= tolerance;
    }
    if (!fits) { kept.push(keys[i - 1]); from = i - 1; }
  }
  kept.push(keys[keys.length - 1]);
  return kept;
}

/** A wave: the forearm out and in, four times a bar, from `from` for `bars`. */
const wave = (from: number, bars: number): Cue[] =>
  Array.from({ length: bars * 8 }, (_, i) => [from + Math.round(i * BEAT / 2), i % 2 ? 'waveIn' : 'waveOut', frames(i === 0 ? 6 : 3)] as const);

/** Her pose in each feature, in order. */
const FEATURE_POSES: readonly PoseName[] = ['present', 'think', 'lean', 'present', 'think', 'cheer', 'present', 'lean', 'cheer', 'present'];

const LEAD_CUES: readonly Cue[] = [
  [0, 'rest'],
  [OPEN.title, 'cheer', frames(5)],
  [OPEN.title + BAR - frames(8), 'rest', frames(8)],
  [OPEN.push + frames(20), 'present', frames(10)],
  // She is in the next pose before the cut's band crosses: her sleeves moving under the band would flash.
  ...FEATURE_POSES.slice(1).map((pose, i) => [chapterAt(i + 1) - BEAT, pose, frames(8)] as const),
  // KEYFRAMES ends on a wave.
  ...wave(chapterAt(3) + BAR, 1),
  [chapterAt(10) - BEAT, 'think', frames(8)],
  [OUTRO_AT, 'rest', frames(5)],
  ...wave(OUTRO_AT + BAR, 2),
  [OUTRO_AT + 3 * BAR, 'rest', frames(10)],
];
const LEAD_TRACKS = tracksOf(LEAD_CUES.slice().sort((a, b) => a[0] - b[0]), { from: OPEN.title, to: DURATION - BAR });

// The outro's two, on their own clocks from its first frame; the one on the right starts on the other leg.
const LEFT_TRACKS = tracksOf([[0, 'rest'], [BAR - frames(10), 'cheer'], [2 * BAR, 'think', frames(8)], [3 * BAR, 'rest', frames(10)]], { from: 0, to: OUTRO_LENGTH - BAR });
const RIGHT_TRACKS = tracksOf([[0, 'rest'], [BEAT, 'present', frames(8)], [2 * BAR, 'cheer'], [3 * BAR, 'rest', frames(10)]], { from: 0, to: OUTRO_LENGTH - BAR, side: -1 });

/** For the demos' members: standing, arms down, moving to the beat from their own frame 0. */
export const IDLE_TRACKS = tracksOf([[0, 'rest']], { from: -BAR, to: 4 * BAR });
export const IDLE_TRACKS_OTHER = tracksOf([[0, 'rest']], { from: -BAR, to: 4 * BAR, side: -1 });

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
  const out = interpolate(outro, [frames(2), frames(16)], [0, 1], { easing: Easings.easeOutCubic, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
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
