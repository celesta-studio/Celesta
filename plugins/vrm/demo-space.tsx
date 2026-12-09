// The VRM plugin's shared-space demo: two avatars in one `<Scene3D>`, placed
// by coordinates and seen through the space's camera. One walks a circle
// around the other, passing in front of it and behind it, which two layers
// could not show: they would only stack.
//
// It needs `Seed-san.vrm` in plugins/vrm/assets/ (see README.md). Build the
// plugin first, then export a frame or, with the codec plugin, a video:
//
//   node scripts/plugins/build.mts plugins/vrm
//   cargo run -p celesta-exporter -- --react plugins/vrm/demo-space.tsx space.png --frame 45 --plugin-dir plugins/dist
import { Composition, Rect, Scene3D, useCurrentFrame, useVideoConfig } from '@celesta.studio/react';
import { Vrm } from '@celesta-plugin/vrm';

const AVATAR = './assets/Seed-san.vrm';

function Stage() {
  const frame = useCurrentFrame();
  const { durationInFrames } = useVideoConfig();
  // Once around in the film's length, a metre out, always facing along the
  // circle.
  const turn = (frame / durationInFrames) * 360;
  const angle = (turn * Math.PI) / 180;
  return (
    <Scene3D
      width={1920}
      height={1080}
      camera={{ position: [0, 1.2, 4.5], target: [0, 0.9, 0], fov: 30 }}
      lights={{ directional: [{ direction: [-0.4, -0.8, -0.5], color: '#fff4d6' }], ambient: '#3a3f4a' }}
      // The avatars shadow each other under the main light.
      shadows
    >
      <Vrm src={AVATAR} expressions={{ happy: 0.4 }} lookAt="camera" />
      <Vrm
        src={AVATAR}
        position={[Math.sin(angle), 0, Math.cos(angle)]}
        rotation={[0, turn + 90, 0]}
        scale={0.8}
        expressions={{ relaxed: 0.5 }}
      />
    </Scene3D>
  );
}

export default function Root() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={180}>
      <Rect width={1920} height={1080} fill="#26364a" />
      <Stage />
    </Composition>
  );
}
