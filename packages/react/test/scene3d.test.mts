// <Scene3D>: a shared 3D space whose members are plugin layers, placed by
// coordinates and drawn together.

import assert from 'node:assert/strict';
import { test } from 'vitest';
import * as React from 'react';
import type { ReactElement, ReactNode } from 'react';

import {
  Composition,
  FreezeFrame,
  Group,
  Loop,
  PluginLayer,
  Scene3D,
  Sequence,
  Text,
  linearColor,
  useScene3D,
} from '../src/index.js';
import type { Scene3DCamera, Scene3DProps, Time } from '../src/index.js';
import { mount } from '../src/render.js';

import { contentOf } from './helpers.mjs';
import type { Content } from './helpers.mjs';

const h = React.createElement;
const at = (frame: number): Time => ({ value: frame, timescale: 30 });
const film = (body: ReactElement) => () => h(Composition, { width: 640, height: 360, fps: 30, durationInFrames: 90 }, body);

const camera: Scene3DCamera = { position: [0, 1, 5], target: [0, 1, 0] };

/** A space of `children`, with `camera` unless `props` says otherwise. */
const space = (children: ReactNode, props: Partial<Scene3DProps> = {}) =>
  h(Scene3D, { width: 640, height: 360, camera, ...props }, children);

/** The space `body` renders as at `frame`, and its layer. */
function rendered(body: ReactElement, frame = 0) {
  const { scene } = mount(film(body)).renderAt(at(frame), null);
  const layer = scene.layers[0];
  return { layer, content: contentOf(layer, 'space') };
}

const members = (body: ReactElement, frame = 0): Content<'space'>['members'] => rendered(body, frame).content.members;

function close(actual: readonly number[] | undefined, expected: readonly number[]): void {
  assert.ok(actual && actual.length === expected.length, `${actual} has ${expected.length} numbers`);
  actual.forEach((value, index) => assert.ok(Math.abs(value - expected[index]) < 1e-6, `${actual} is ${expected}`));
}

test('a space lists its members with their placement', () => {
  const { content } = rendered(
    space([
      h(PluginLayer, {
        key: 'p',
        plugin: 'p',
        time: 0,
        position: [1, 0, 0],
        rotation: [0, 90, 0],
        scale: 2,
        drawOrder: -1,
        offers: ['camera'],
      }),
      h(PluginLayer, { key: 'q', plugin: 'q', time: 0 }),
    ]),
  );
  assert.deepEqual(content.canvas, [640, 360]);
  assert.deepEqual(content.camera, {
    position: [0, 1, 5],
    target: [0, 1, 0],
    projection: { type: 'perspective', fov: 30, near: 0.01, far: 100 },
  });
  assert.equal(content.lights, undefined);
  const [first, second] = content.members;
  assert.deepEqual(first.content, { type: 'plugin', plugin: 'p', time: 0 });
  assert.deepEqual(first.position, [1, 0, 0]);
  close(first.rotation, [0, Math.SQRT1_2, 0, Math.SQRT1_2]);
  assert.equal(first.scale, 2);
  assert.equal(first.drawOrder, -1);
  assert.deepEqual(first.offers, ['camera']);
  // The defaults are left out.
  assert.deepEqual(Object.keys(second).sort(), ['content', 'id']);
  assert.notEqual(first.id, second.id);
});

test('a member carries its assets and data as a plugin layer does', () => {
  const [member] = members(space(h(PluginLayer, { plugin: 'flag', assets: { model: './a.vrm' }, data: { pose: 1 }, time: 2 })));
  assert.deepEqual(member.content, {
    type: 'plugin',
    plugin: 'flag',
    assets: { model: { id: './a.vrm', location: { type: 'file', path: './a.vrm' } } },
    time: 2,
    data: { pose: 1 },
  });
});

test('rotations are degrees about x, y, z, or a quaternion', () => {
  const turned = (rotation: number[]) =>
    members(space(h(PluginLayer, { plugin: 'p', rotation: rotation as [number, number, number] })))[0].rotation;
  const half = Math.SQRT1_2;
  close(turned([90, 0, 0]), [half, 0, 0, half]);
  close(turned([0, 0, 90]), [0, 0, half, half]);
  // Yaw, then pitch, then roll: q = qY · qX · qZ.
  close(turned([90, 90, 0]), [0.5, 0.5, -0.5, 0.5]);
  close(turned([0, 90, 90]), [0.5, 0.5, 0.5, 0.5]);
  // A quaternion is normalised.
  close(turned([0, 2, 0, 0]), [0, 1, 0, 0]);
  // No turn is left out.
  assert.equal(turned([0, 0, 0]), undefined);
  assert.equal(turned([0, 0, 0, 1]), undefined);
});

test('a sequence between the space and a member gives the member its clock and range', () => {
  const body = space(h(Sequence, { from: 30 }, h(PluginLayer, { plugin: 'p' })));
  assert.deepEqual(members(body, 15), []);
  const [member] = members(body, 45);
  assert.equal(member.content.time, 0.5);
});

test('a loop and a freeze frame between the space and a member set its time', () => {
  const looped = space(h(Loop, { durationInFrames: 30 }, h(PluginLayer, { plugin: 'p' })));
  assert.equal(members(looped, 45)[0].content.time, 0.5);
  const frozen = space(h(FreezeFrame, { frame: 15 }, h(PluginLayer, { plugin: 'p' })));
  assert.equal(members(frozen, 45)[0].content.time, 0.5);
});

test('a member takes an id and it is its layer id', () => {
  const [dancer, other] = members(
    space([h(PluginLayer, { key: 'a', plugin: 'p', id: 'dancer' }), h(PluginLayer, { key: 'b', plugin: 'p' })]),
  );
  assert.equal(dancer.id, 'dancer');
  assert.ok(other.id.length > 0 && other.id !== 'dancer');
});

test('an invisible member is left out', () => {
  const body = space([
    h(PluginLayer, { key: 'a', plugin: 'p', visible: false }),
    h(PluginLayer, { key: 'b', plugin: 'q', visible: true }),
  ]);
  assert.deepEqual(
    members(body).map((member) => member.content.plugin),
    ['q'],
  );
});

test('the space takes the common layer props and lights', () => {
  const { layer, content } = rendered(
    space(h(PluginLayer, { plugin: 'p' }), {
      opacity: 0.5,
      x: 10,
      lights: {
        directional: [{ direction: [0, -1, 0], color: '#ff8000', intensity: 2 }, { direction: [1, 0, 0] }],
        ambient: '#808080',
      },
    }),
  );
  assert.equal(layer.opacity, 0.5);
  const lights = content.lights;
  assert.ok(lights?.directional && lights.ambient);
  assert.deepEqual(lights.directional[0].direction, [0, -1, 0]);
  close(lights.directional[0].color, [1, 0.2158605, 0]);
  assert.equal(lights.directional[0].intensity, 2);
  assert.deepEqual(lights.directional[1], { direction: [1, 0, 0], color: [1, 1, 1], intensity: 1 });
  close(lights.ambient, [0.2158605, 0.2158605, 0.2158605]);
});

test('a camera is perspective by its fov or orthographic by its height', () => {
  const lens = (given: Partial<Scene3DCamera>) =>
    rendered(space(h(PluginLayer, { plugin: 'p' }), { camera: { ...camera, ...given } })).content.camera;
  assert.deepEqual(lens({ fov: 45, near: 0.5, far: 50 })?.projection, { type: 'perspective', fov: 45, near: 0.5, far: 50 });
  assert.deepEqual(lens({ height: 2 })?.projection, { type: 'orthographic', height: 2, near: 0.01, far: 100 });
  assert.deepEqual(lens({ up: [0, 0, 1] })?.up, [0, 0, 1]);
  // A space may leave the camera to a member.
  assert.equal(rendered(space(h(PluginLayer, { plugin: 'p' }), { camera: undefined })).content.camera, undefined);
});

test('linearColor reads #rgb and #rrggbb as linear RGB', () => {
  close(linearColor('#fff'), [1, 1, 1]);
  close(linearColor('#000000'), [0, 0, 0]);
  close(linearColor('#808080'), [0.2158605, 0.2158605, 0.2158605]);
  assert.throws(() => linearColor('red'), /#rgb or #rrggbb/);
});

const seventeen = Array.from({ length: 17 }, (_, index) => h(PluginLayer, { key: index, plugin: 'p' }));
const refused: [string, ReactElement, RegExp][] = [
  ['a <Text> child', space(h(Text, null, 'hello')), /<Scene3D> holds 3D plugin layers only; found <text>/],
  ['a <Group> child', space(h(Group, null, h(PluginLayer, { plugin: 'p' }))), /found <group>/],
  ['a member with opacity', space(h(PluginLayer, { plugin: 'p', opacity: 0.5 })), /a <Scene3D> member does not take "opacity"/],
  ['a member with x', space(h(PluginLayer, { plugin: 'p', x: 10 })), /member does not take "x"/],
  [
    'a sequence with a layer prop',
    space(h(Sequence, { from: 0, x: 10 }, h(PluginLayer, { plugin: 'p' }))),
    /a <sequence> inside <Scene3D> only sets timing; it does not take "x"/,
  ],
  ['scale 0', space(h(PluginLayer, { plugin: 'p', scale: 0 })), /scale is a finite number above 0/],
  ['scale NaN', space(h(PluginLayer, { plugin: 'p', scale: Number.NaN })), /scale is a finite number above 0/],
  ['a negative scale', space(h(PluginLayer, { plugin: 'p', scale: -1 })), /scale is a finite number above 0/],
  ['an infinite position', space(h(PluginLayer, { plugin: 'p', position: [0, Infinity, 0] })), /position is three finite numbers/],
  ['a rotation of two numbers', space(h(PluginLayer, { plugin: 'p', rotation: [0, 1] as never })), /rotation is three angles/],
  ['a zero quaternion', space(h(PluginLayer, { plugin: 'p', rotation: [0, 0, 0, 0] })), /rotation is three angles/],
  ['a fractional drawOrder', space(h(PluginLayer, { plugin: 'p', drawOrder: 0.5 })), /drawOrder is an integer/],
  ['an unknown offer', space(h(PluginLayer, { plugin: 'p', offers: ['sound' as never] })), /offers are "camera", "lights", or "shadow"/],
  ['17 members', space(seventeen), /at most 16 members/],
  ['two members with one id', space([h(PluginLayer, { key: 'a', plugin: 'p', id: 'twin' }), h(PluginLayer, { key: 'b', plugin: 'p', id: 'twin' })]), /two members have the id "twin"/],
  ['a camera with fov and height', space(null, { camera: { ...camera, fov: 30, height: 2 } }), /camera takes fov or height, not both/],
  ['a camera at its target', space(null, { camera: { position: [1, 1, 1], target: [1, 1, 1] } }), /camera target is where it looks, not its position/],
  ['a camera with a bad fov', space(null, { camera: { ...camera, fov: 180 } }), /camera fov is degrees between 0 and 180/],
  ['a camera with a bad range', space(null, { camera: { ...camera, near: 2, far: 1 } }), /camera near and far are finite, with 0 < near < far/],
  [
    '5 directional lights',
    space(null, { lights: { directional: Array.from({ length: 5 }, () => ({ direction: [0, -1, 0] as [number, number, number] })) } }),
    /at most 4 directional lights/,
  ],
  ['a colour by name', space(null, { lights: { ambient: 'red' } }), /#rgb or #rrggbb/],
  ['a canvas of no size', h(Scene3D, { width: 0, height: 360 }), /<Scene3D> width and height are finite numbers of at least 1/],
];

for (const [what, body, message] of refused) {
  test(`refuses ${what}`, () => {
    assert.throws(() => mount(film(body)).renderAt(at(0), null), message);
  });
}

test('placement props outside a space throw', () => {
  for (const props of [{ position: [0, 0, 0] }, { rotation: [0, 0, 0] }, { visible: true }, { drawOrder: 0 }, { offers: [] }]) {
    const [name] = Object.keys(props);
    assert.throws(
      () => mount(film(h(PluginLayer, { plugin: 'p', ...props } as never))).renderAt(at(0), null),
      new RegExp(`<PluginLayer> ${name} applies inside <Scene3D>`),
    );
  }
  // A layer's own scale and rotation stay what they were.
  const { scene } = mount(film(h(PluginLayer, { plugin: 'p', scale: 2, rotation: 45 }))).renderAt(at(0), null);
  assert.equal(scene.layers[0].transform.rotation, 45);
});

test('useScene3D is null outside and the canvas inside', () => {
  const seen: unknown[] = [];
  function Probe(): null {
    seen.push(useScene3D());
    return null;
  }
  mount(film(h(Group, null, h(Probe), space(h(Probe))))).renderAt(at(0), null);
  assert.deepEqual(seen.slice(-2), [null, { width: 640, height: 360 }]);
});

test('a component that renders nothing is no member', () => {
  // As a plugin waiting for approval does: its stand-in returns null.
  const Waiting = (): null => null;
  assert.deepEqual(members(space([h(Waiting, { key: 'w' }), h(PluginLayer, { key: 'p', plugin: 'p' })])).length, 1);
});

test('a refused member is named', () => {
  const members = [
    h(PluginLayer, { key: 'a', id: 'dancer', plugin: 'p' }),
    h(PluginLayer, { key: 'b', id: 'stage', plugin: 'p', scale: 0 }),
  ];
  assert.throws(() => mount(film(space(members))).renderAt(at(0), null), /scale is a finite number above 0 \(member "stage"\)/);
  const unnamed = [h(PluginLayer, { key: 'a', plugin: 'p' }), h(PluginLayer, { key: 'b', plugin: 'p', opacity: 0.5 })];
  assert.throws(() => mount(film(space(unnamed))).renderAt(at(0), null), /does not take "opacity".* \(member ".+"\)/);
});

test('a member inside a <FreezeFrame> gets its id prefixed as outside a space', () => {
  const dancer = (key: string) => h(PluginLayer, { key, id: 'dancer', plugin: 'p' });
  const ids = members(space([dancer('live'), h(FreezeFrame, { key: 'f', id: 'still', frame: 0 }, dancer('frozen'))])).map(
    (member) => member.id,
  );
  assert.deepEqual(ids, ['dancer', 'still/dancer']);
  // A freeze without an id prefixes with its path, as its layer would be named.
  const [, unnamed] = members(space([dancer('live'), h(FreezeFrame, { key: 'f', frame: 0 }, dancer('frozen'))]));
  assert.match(unnamed.id, /\/dancer$/);
  assert.notEqual(unnamed.id, 'dancer');
});

test('timing elements inside a space may have an id', () => {
  const body = space(
    h(Sequence, { id: 'intro', from: 0 }, h(FreezeFrame, { id: 'still', frame: 0 }, h(PluginLayer, { plugin: 'p' }))),
  );
  assert.equal(members(body).length, 1);
});

test('a space names the values it blends in', () => {
  const body = (blendSpace?: 'linear' | 'encoded') => space(h(PluginLayer, { plugin: 'p' }), { blendSpace });
  assert.equal(rendered(body()).content.blendSpace, undefined);
  assert.equal(rendered(body('encoded')).content.blendSpace, 'encoded');
  assert.equal(rendered(body('linear')).content.blendSpace, 'linear');
  assert.throws(
    () => rendered(space(null, { blendSpace: 'gamma' as never })),
    /<Scene3D> blendSpace is "linear" or "encoded"/,
  );
});

test('a space turns its shadow map on, and a member may offer its projection', () => {
  const body = (shadows?: Scene3DProps['shadows']) => space(h(PluginLayer, { plugin: 'p', offers: ['shadow'] }), { shadows });
  assert.equal(rendered(body()).content.shadows, undefined);
  assert.equal(rendered(body(false)).content.shadows, undefined);
  assert.deepEqual(rendered(body(true)).content.shadows, {});
  assert.deepEqual(rendered(body({ size: 1024 })).content.shadows, { size: 1024 });
  const projection = Array.from({ length: 16 }, (_, index) => (index % 5 === 0 ? 1 : 0));
  assert.deepEqual(rendered(body({ projection })).content.shadows, { projection });
  assert.deepEqual(rendered(body(true)).content.members[0].offers, ['shadow']);
  for (const size of [0, 1.5, 4097, Number.NaN]) {
    assert.throws(() => rendered(body({ size })), /<Scene3D> shadows size is a whole number from 1 to 4096/);
  }
  assert.throws(() => rendered(body({ projection: [1, 2, 3] })), /<Scene3D> shadows projection is a 4x4 matrix of 16 finite numbers/);
});
