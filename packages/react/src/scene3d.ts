// `<Scene3D>`: a shared 3D space. Its members are plugin layers that return
// 3D scenes; Celesta draws them together on one canvas, each where it
// stands, through one camera and under the same lights, so that they hide
// each other by position. The space is one layer: its transform, opacity,
// blend mode, and effects come from the common props, and a member takes a
// placement instead.

import * as React from 'react';

import type { CommonProps } from './components';
import type { SpaceCamera } from './generated/SpaceCamera';
import type { SpaceLights } from './generated/SpaceLights';
import type { SpaceMember } from './generated/SpaceMember';
import type { SpaceOffer } from './generated/SpaceOffer';
import type { SpaceShadows } from './generated/SpaceShadows';
import { registerHostElement } from './host-elements';
import type { HostWalk } from './host-elements';
import type { HostNode } from './reconciler';
import type { LayerContent } from './scene';

/** Where a space is seen from: metres, +Y up, the camera looking at `target`. */
export interface Scene3DCamera {
  position: [number, number, number];
  /** The point it looks at; not `position`. */
  target: [number, number, number];
  /** Default `[0, 1, 0]`. */
  up?: [number, number, number];
  /** The vertical field of view in degrees, for a perspective camera. Default 30. */
  fov?: number;
  /** What the canvas's height shows, in metres: an orthographic camera. Not with `fov`. */
  height?: number;
  /** Default 0.01. */
  near?: number;
  /** Default 100. */
  far?: number;
}

/** What lights a space. */
export interface Scene3DLights {
  /** Up to four, the main light first. `direction` is where the light travels. */
  directional?: {
    direction: [number, number, number];
    /** `#rgb` or `#rrggbb` (sRGB). Default `#ffffff`. */
    color?: string;
    /** Default 1. */
    intensity?: number;
  }[];
  /** `#rgb` or `#rrggbb` (sRGB). Default black. */
  ambient?: string;
}

export interface Scene3DProps extends CommonProps {
  /** The layer's width in pixels. */
  width: number;
  /** The layer's height in pixels. */
  height: number;
  /**
   * The space's camera. Without one, the space takes the camera of the
   * first member that offers one.
   */
  camera?: Scene3DCamera;
  /**
   * The space's lights. Without them, the space takes the lights of the
   * first member that offers them, or else one default light.
   */
  lights?: Scene3DLights;
  /**
   * The values the space blends its members' colours in: `'linear'`, as
   * light adds up, or `'encoded'`, sRGB-encoded as a renderer that never
   * leaves gamma space blends (MMD does). Opaque colours are the same in
   * both; see-through parts and antialiased edges differ a little. Without
   * it, what all the members' models are made for, or linear when they
   * differ.
   */
  blendSpace?: 'linear' | 'encoded';
  /**
   * The main light's shadow map: `true`, or `{ size }` for its side in
   * texels (2048 by default, up to 4096). Members whose materials cast are
   * drawn into it and those that receive read it, so members shadow each
   * other. Celesta fits it around the members along the main light, unless
   * a member offers its own projection or `projection` gives one: a
   * column-major 4x4 matrix to the light's clip space.
   */
  shadows?: boolean | { size?: number; projection?: number[] };
  /** The members: plugin layers that return 3D scenes. */
  children?: React.ReactNode;
}

/** What a member of a space gives to place it, beside the plugin's own props. */
export interface Scene3DMemberProps {
  /** Where the member stands, in metres. Default the space's origin. */
  position?: [number, number, number];
  /**
   * How the member is turned: three angles in degrees about x, y, and z
   * (applied about z first, then x, then y), or a quaternion `[x, y, z, w]`.
   */
  rotation?: [number, number, number] | [number, number, number, number];
  /** The member's size, the same on every axis. Above 0; default 1. */
  scale?: number;
  /** `false` leaves the member out. */
  visible?: boolean;
  /**
   * Among see-through draws, a member with a lower order is drawn before
   * one with a higher, whatever their distance: a stage takes `-1` so that
   * what stands on it blends over it. An integer; default 0.
   */
  drawOrder?: number;
  /**
   * What the member's frames supply the space with when the space names
   * none of its own. A plugin's component sets it from its own props.
   */
  offers?: ('camera' | 'lights' | 'shadow')[];
}

/** The most members a space has. */
const MAX_MEMBERS = 16;
/** The most directional lights a space has. */
const MAX_DIRECTIONAL_LIGHTS = 4;

/** The host element `<Scene3D>` renders. */
const ELEMENT = 'scene-3d';
/** The host element `<PluginLayer>` renders. */
const MEMBER = 'plugin-layer';

/** The props a member takes: the plugin's, its placement, and an id. */
const MEMBER_PROPS = new Set([
  'plugin',
  'assets',
  'time',
  'data',
  'position',
  'rotation',
  'scale',
  'visible',
  'drawOrder',
  'offers',
  'id',
  'children',
]);

/**
 * The props of the elements that may stand between a space and a member:
 * timing alone, and an `id`, which changes nothing that is drawn.
 */
const TIMING_PROPS: Record<string, Set<string>> = {
  sequence: new Set(['id', 'from', 'durationInFrames', 'name', 'lang', 'fontFallback', 'children']),
  'freeze-frame': new Set(['id', 'frame', 'children']),
};

/**
 * A member's props that apply only inside a space. `scale` is not among
 * them: outside a space it is the layer's own, as `rotation` is when it is
 * a number.
 */
export const PLACEMENT_PROPS = ['position', 'rotation', 'visible', 'drawOrder', 'offers'] as const;

const Scene3DContext = React.createContext<{ width: number; height: number } | null>(null);

/** The canvas of the `<Scene3D>` this component is a member of, or `null` outside one. */
export function useScene3D(): { width: number; height: number } | null {
  return React.useContext(Scene3DContext);
}

export function Scene3D(props: Scene3DProps): React.ReactElement {
  const { width, height } = props;
  if (!(Number.isFinite(width) && Number.isFinite(height) && width >= 1 && height >= 1)) {
    throw new Error('<Scene3D> width and height are finite numbers of at least 1');
  }
  const canvas = React.useMemo(() => ({ width, height }), [width, height]);
  return React.createElement(Scene3DContext.Provider, { value: canvas }, React.createElement(ELEMENT, props));
}

/** `#rgb` or `#rrggbb` (sRGB) as linear RGB, as scene lights are given. */
export function linearColor(color: string): [number, number, number] {
  const match = typeof color === 'string' ? /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(color) : null;
  if (!match) throw new Error('a light color is #rgb or #rrggbb');
  const hex = match[1].length === 3 ? [...match[1]].map((digit) => digit + digit).join('') : match[1];
  const channel = (index: number) => {
    const value = parseInt(hex.slice(index * 2, index * 2 + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  return [channel(0), channel(1), channel(2)];
}

function finiteTriple(value: unknown): value is [number, number, number] {
  return Array.isArray(value) && value.length === 3 && value.every((item) => typeof item === 'number' && Number.isFinite(item));
}

function spaceCamera(camera: Scene3DCamera): SpaceCamera {
  const { position, target, up, fov, height } = camera;
  if (!finiteTriple(position) || !finiteTriple(target) || (up !== undefined && !finiteTriple(up))) {
    throw new Error('<Scene3D> camera position, target, and up are three finite numbers each');
  }
  if (position.every((value, axis) => value === target[axis])) {
    throw new Error('<Scene3D> camera target is where it looks, not its position');
  }
  if (fov !== undefined && height !== undefined) {
    throw new Error('<Scene3D> camera takes fov or height, not both');
  }
  const near = camera.near ?? 0.01;
  const far = camera.far ?? 100;
  if (!(near > 0 && near < far && Number.isFinite(far))) {
    throw new Error('<Scene3D> camera near and far are finite, with 0 < near < far');
  }
  let projection: SpaceCamera['projection'];
  if (height !== undefined) {
    if (!(height > 0 && Number.isFinite(height))) {
      throw new Error('<Scene3D> camera height is metres above 0');
    }
    projection = { type: 'orthographic', height, near, far };
  } else {
    const degrees = fov ?? 30;
    if (!(degrees > 0 && degrees < 180)) {
      throw new Error('<Scene3D> camera fov is degrees between 0 and 180');
    }
    projection = { type: 'perspective', fov: degrees, near, far };
  }
  return { position, target, ...(up !== undefined ? { up } : {}), projection };
}

function spaceLights(lights: Scene3DLights): SpaceLights {
  const directional = lights.directional ?? [];
  if (directional.length > MAX_DIRECTIONAL_LIGHTS) {
    throw new Error(`<Scene3D> lights take at most ${MAX_DIRECTIONAL_LIGHTS} directional lights (got ${directional.length})`);
  }
  return {
    directional: directional.map((light) => {
      const intensity = light.intensity ?? 1;
      if (!finiteTriple(light.direction) || !Number.isFinite(intensity)) {
        throw new Error('<Scene3D> a light direction is three finite numbers and its intensity one');
      }
      return { direction: light.direction, color: linearColor(light.color ?? '#ffffff'), intensity };
    }),
    ...(lights.ambient !== undefined ? { ambient: linearColor(lights.ambient) } : {}),
  };
}

/** The largest shadow map, a side in texels. */
const MAX_SHADOW_MAP_SIZE = 4096;

function spaceShadows(shadows: true | { size?: number; projection?: number[] }): SpaceShadows {
  if (shadows === true) return {};
  const { size, projection } = shadows;
  if (size !== undefined && !(Number.isInteger(size) && size >= 1 && size <= MAX_SHADOW_MAP_SIZE)) {
    throw new Error(`<Scene3D> shadows size is a whole number from 1 to ${MAX_SHADOW_MAP_SIZE}`);
  }
  if (
    projection !== undefined &&
    !(Array.isArray(projection) && projection.length === 16 && projection.every((value) => Number.isFinite(value)))
  ) {
    throw new Error('<Scene3D> shadows projection is a 4x4 matrix of 16 finite numbers');
  }
  return {
    ...(size !== undefined ? { size } : {}),
    ...(projection !== undefined ? { projection: projection as SpaceShadows['projection'] } : {}),
  };
}

const NO_TURN = [0, 0, 0, 1] as const;

/** `a × b`, quaternions as `[x, y, z, w]`. */
function multiply(a: readonly number[], b: readonly number[]): [number, number, number, number] {
  const [ax, ay, az, aw] = a;
  const [bx, by, bz, bw] = b;
  return [
    aw * bx + ax * bw + ay * bz - az * by,
    aw * by - ax * bz + ay * bw + az * bx,
    aw * bz + ax * by - ay * bx + az * bw,
    aw * bw - ax * bx - ay * by - az * bz,
  ];
}

/** A turn of `degrees` about axis 0 (x), 1 (y), or 2 (z). */
function about(axis: number, degrees: number): number[] {
  const half = (degrees * Math.PI) / 360;
  const turn = [0, 0, 0, Math.cos(half)];
  turn[axis] = Math.sin(half);
  return turn;
}

/**
 * A member's `rotation` as a unit quaternion: three numbers are degrees
 * about x, y, and z, composed as yaw × pitch × roll (`qY · qX · qZ`); four
 * are a quaternion, normalised. `undefined` for no turn.
 */
function memberRotation(rotation: unknown): [number, number, number, number] | undefined {
  const numbers = Array.isArray(rotation) && rotation.every((item) => typeof item === 'number' && Number.isFinite(item));
  let turn: readonly number[] | undefined;
  if (numbers && rotation.length === 3) {
    const [x, y, z] = rotation as number[];
    turn = multiply(multiply(about(1, y), about(0, x)), about(2, z));
  } else if (numbers && rotation.length === 4) {
    const length = Math.hypot(...(rotation as number[]));
    if (length > 0) turn = (rotation as number[]).map((value) => value / length);
  }
  if (!turn) {
    throw new Error('a <Scene3D> member rotation is three angles in degrees, or a quaternion that is not zero');
  }
  // −0 is 0, so that no turn compares equal however it was written.
  const [x, y, z, w] = turn.map((value) => value + 0);
  return x === NO_TURN[0] && y === NO_TURN[1] && z === NO_TURN[2] && Math.abs(w) === 1 ? undefined : [x, y, z, w];
}

function member(node: HostNode, path: string, walk: HostWalk, idPrefix: string | undefined): SpaceMember | null {
  const props = node.props as Record<string, unknown>;
  for (const name of Object.keys(props)) {
    if (!MEMBER_PROPS.has(name) && props[name] !== undefined) {
      throw new Error(`a <Scene3D> member does not take "${name}"; the space is the layer, and a member takes a placement`);
    }
  }
  const { plugin, assets, time, data, position, rotation, scale, visible, drawOrder, offers } = props;
  if (position !== undefined && !finiteTriple(position)) {
    throw new Error('a <Scene3D> member position is three finite numbers, in metres');
  }
  const turn = rotation === undefined ? undefined : memberRotation(rotation);
  if (scale !== undefined && !(typeof scale === 'number' && Number.isFinite(scale) && scale > 0)) {
    throw new Error('a <Scene3D> member scale is a finite number above 0');
  }
  if (drawOrder !== undefined && !Number.isInteger(drawOrder)) {
    throw new Error('a <Scene3D> member drawOrder is an integer');
  }
  if (offers !== undefined && !(Array.isArray(offers) && offers.every((offer) => offer === 'camera' || offer === 'lights' || offer === 'shadow'))) {
    throw new Error('a <Scene3D> member offers are "camera", "lights", or "shadow"');
  }
  if (visible === false) return null;
  const resolved = Object.entries((assets ?? {}) as Record<string, unknown>).map(([name, src]) => [name, walk.resolveAsset(src)]);
  return {
    id: walk.memberId(node, path, idPrefix),
    content: {
      type: 'plugin',
      plugin: plugin as string,
      ...(resolved.length ? { assets: Object.fromEntries(resolved) } : {}),
      time: time as number,
      ...(data !== undefined ? { data: data as never } : {}),
    },
    ...(position !== undefined && position.some((value) => value !== 0) ? { position } : {}),
    ...(turn ? { rotation: turn } : {}),
    ...(scale !== undefined && scale !== 1 ? { scale } : {}),
    ...(drawOrder !== undefined && drawOrder !== 0 ? { drawOrder: drawOrder as number } : {}),
    ...(Array.isArray(offers) && offers.length ? { offers: [...new Set(offers)] as SpaceOffer[] } : {}),
  };
}

/**
 * The members under `nodes`, in tree order, through the timing elements
 * between. Inside a `<FreezeFrame>`, `idPrefix` is the freeze's layer id
 * and `/`, which outside a space prefixes the authored ids of its layers.
 */
function collect(
  nodes: readonly HostNode[],
  path: string,
  walk: HostWalk,
  members: SpaceMember[],
  idPrefix?: string,
): void {
  nodes.forEach((node, index) => {
    const childPath = `${path}.${index}`;
    if (node.type === MEMBER) {
      let placed: SpaceMember | null;
      try {
        placed = member(node, childPath, walk, idPrefix);
      } catch (error) {
        // Which of the space's members was refused.
        const message = error instanceof Error ? error.message : String(error);
        throw new Error(`${message} (member "${walk.memberId(node, childPath, idPrefix, false)}")`);
      }
      if (placed) members.push(placed);
      return;
    }
    const timing = TIMING_PROPS[node.type];
    if (!timing) {
      throw new Error(`<Scene3D> holds 3D plugin layers only; found <${node.type}>`);
    }
    for (const name of Object.keys(node.props)) {
      if (!timing.has(name) && node.props[name] !== undefined) {
        throw new Error(`a <${node.type}> inside <Scene3D> only sets timing; it does not take "${name}"`);
      }
    }
    // As the walk names a freeze's layers outside a space.
    const inner = node.type === 'freeze-frame' ? `${walk.memberId(node, childPath, idPrefix, false)}/` : idPrefix;
    collect(node.children, childPath, walk, members, inner);
  });
}

function scene3dContent(node: HostNode, walk: HostWalk): LayerContent {
  const { width, height, camera, lights, blendSpace, shadows } = node.props as unknown as Scene3DProps;
  if (blendSpace !== undefined && blendSpace !== 'linear' && blendSpace !== 'encoded') {
    throw new Error('<Scene3D> blendSpace is "linear" or "encoded"');
  }
  const members: SpaceMember[] = [];
  collect(node.children, walk.id, walk, members);
  if (members.length > MAX_MEMBERS) {
    throw new Error(`<Scene3D> has at most ${MAX_MEMBERS} members (got ${members.length})`);
  }
  const ids = new Set<string>();
  for (const { id } of members) {
    if (ids.has(id)) throw new Error(`<Scene3D>: two members have the id "${id}"`);
    ids.add(id);
  }
  return {
    type: 'space',
    canvas: [width, height],
    ...(camera !== undefined ? { camera: spaceCamera(camera) } : {}),
    ...(lights !== undefined ? { lights: spaceLights(lights) } : {}),
    ...(blendSpace !== undefined ? { blendSpace } : {}),
    ...(shadows !== undefined && shadows !== false ? { shadows: spaceShadows(shadows) } : {}),
    members,
  };
}

registerHostElement(ELEMENT, { content: scene3dContent });
