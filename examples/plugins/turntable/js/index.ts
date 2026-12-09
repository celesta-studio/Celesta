// The turntable plugin's component, imported by entries as
// `@celesta-plugin/turntable`. `<Turntable>` puts one layer in the scene:
// plugin content for plugin `turntable`, which the plugin's process
// (src/main.rs) turns into a 3D scene. The layer is 640x360.
//
// Like everything in a composition, the layer depends only on the frame: its
// `time` is the enclosing sequence's, and the cube's turn is a function of it.
//
// Inside a `<Scene3D>` the turntable is a member of that space instead of a
// layer: it takes a placement, and is drawn through the space's camera under
// the space's lights, with the space's other members. It offers the space
// its own camera or light only when `camera` or `lights` is set.

import * as React from 'react';

import { PluginLayer, useScene3D } from '@celesta.studio/react';
import type { PluginLayerProps } from '@celesta.studio/react';

/**
 * The layer's props, or, inside a `<Scene3D>`, the member's placement
 * (`position`, `rotation`, `scale`, `visible`, `drawOrder`).
 */
export interface TurntableProps extends Omit<PluginLayerProps, 'plugin' | 'assets' | 'time' | 'data' | 'offers'> {
  /** Turns of the cube each second; negative turns it the other way. Default 0.5. */
  speed?: number;
  /** Inside a `<Scene3D>`: offer the space the turntable's own camera. */
  camera?: boolean;
  /** Inside a `<Scene3D>`: offer the space the turntable's own light. */
  lights?: boolean;
}

/** The layer the plugin draws: no assets, the speed as data. */
export function Turntable({ speed, camera, lights, ...rest }: TurntableProps): React.ReactElement {
  const member = useScene3D() !== null;
  if (!member && (camera !== undefined || lights !== undefined)) {
    throw new Error('<Turntable> camera and lights apply inside <Scene3D>; alone, the turntable always uses its own');
  }
  // What the component declares to the space, the plugin is told in `data`,
  // so that its answer has exactly what was offered.
  const offers = [...(camera ? (['camera'] as const) : []), ...(lights ? (['lights'] as const) : [])];
  const data = {
    ...(speed !== undefined ? { speed } : {}),
    ...(camera ? { camera: true } : {}),
    ...(lights ? { lights: true } : {}),
  };
  return React.createElement(PluginLayer, {
    ...rest,
    plugin: 'turntable',
    ...(Object.keys(data).length ? { data } : {}),
    ...(offers.length ? { offers } : {}),
  });
}
