import type { ComponentType } from 'react';
import type { DemoProps } from './demos/common';
import { Scene3DDemo } from './demos/Scene3DDemo';
import { ShadowsDemo } from './demos/ShadowsDemo';
import { MaterialsDemo } from './demos/MaterialsDemo';
import { KeyframesDemo } from './demos/KeyframesDemo';
import { PropertiesDemo } from './demos/PropertiesDemo';
import { SoundDemo } from './demos/SoundDemo';
import { PluginsDemo } from './demos/PluginsDemo';
import { InstallDemo } from './demos/InstallDemo';
import { FasterDemo } from './demos/FasterDemo';
import { HardwareDemo } from './demos/HardwareDemo';
import { FEATURES } from './timeline';

// The ten features from v0.11.0 to v0.12.0: the shared 3D space and what
// draws in it, the editor, the ways out, plugins, getting Celesta, and
// speed. Each one's id, name and sentence are the scene list's
// (timeline.ts); here is what its page says and shows.

export interface Chapter {
  /** What the feature is, in a few words, beside its number. */
  key: string;
  /** One line on the film, two on the short. */
  headline: string;
  /** The sentence beside the avatar, lit word by word. */
  caption: string;
  merged: readonly (readonly [number, string])[];
  Demo: ComponentType<DemoProps>;
}

export const CHAPTERS: readonly Chapter[] = [
  {
    key: 'one space, one camera',
    headline: '3D layers that share a space.',
    caption: 'Inside Scene3D, 3D plugin layers are members of one space: one camera, one set of lights, each placed by coordinates.',
    merged: [[991, 'space types'], [992, 'draw spaces'], [993, 'Scene3D'], [994, 'Vrm as a member']],
    Demo: Scene3DDemo,
  },
  {
    key: 'one light, one map',
    headline: 'Members shadow each other.',
    caption: 'With shadows on, casters are drawn into a depth map from the main light, and materials that receive read it.',
    merged: [[995, 'shadows, blend space']],
    Demo: ShadowsDemo,
  },
  {
    key: 'for plugins that draw',
    headline: 'More for a scene material to read.',
    caption: 'A plugin sends up to six vertex streams, morphs UVs and streams, skins with its own deformer, and passes values from vertex to fragment.',
    merged: [[997, 'attributes'], [998, 'morphs'], [999, 'deformers'], [1002, 'varyings']],
    Demo: MaterialsDemo,
  },
  {
    key: 'keys in the inspector',
    headline: 'Edit keyframes without the code.',
    caption: "The inspector lists a property's keys. Add one at the playhead, change its frame, value or easing, and the TSX is rewritten.",
    merged: [[976, 'keyframe editing'], [983, 'keys through props']],
    Demo: KeyframesDemo,
  },
  {
    key: 'more in the panel',
    headline: 'Blur, blend, lines and arrows.',
    caption: 'The Properties panel edits blur, blend mode and the full transform, the shape and stroke of lines and arrows, and animated image timing.',
    merged: [[975, 'effects, transforms'], [977, 'Line, Arrow'], [978, 'image timing']],
    Demo: PropertiesDemo,
  },
  {
    key: 'no video track',
    headline: 'Export the mix alone.',
    caption: 'Name the output .m4a, .wav or .mp3 and Celesta writes only the sound. No frame is rendered.',
    merged: [[965, '.m4a, .wav'], [967, '.mp3']],
    Demo: SoundDemo,
  },
  {
    key: 'plugins that build on plugins',
    headline: 'Dependencies, hooks and skills.',
    caption: "A plugin names the plugins it needs, hooks the entry's bundle, and ships Agent Skills that Celesta copies into the project.",
    merged: [[963, 'dependencies'], [984, 'hooks'], [970, 'Agent Skills']],
    Demo: PluginsDemo,
  },
  {
    key: 'brew and npm',
    headline: 'Install just the CLI.',
    caption: 'The CLI is released alone and installs with Homebrew, with a beta channel. The packages are on npm at the same version.',
    merged: [[1064, 'CLI, Homebrew'], [1065, 'beta channel'], [1052, 'npm packages']],
    Demo: InstallDemo,
  },
  {
    key: 'less for the GPU to shade',
    headline: 'Heavy scenes render faster.',
    caption: 'Fragments hidden by opaque shapes are skipped, each kind of content has its own pipeline, and runs of rectangles are packed.',
    merged: [[1016, 'occlusion'], [1009, 'pipelines'], [1013, 'packing'], [1011, 'instances']],
    Demo: FasterDemo,
  },
  {
    key: 'encoders on the GPU',
    headline: 'Hardware H.264 on Linux and macOS.',
    caption: 'The FFmpeg plugin gains NVENC and VA-API on Linux, and the AVFoundation encoders a setting to turn the hardware off.',
    merged: [[1017, 'NVENC, VA-API'], [951, 'hardware setting']],
    Demo: HardwareDemo,
  },
];

if (CHAPTERS.length !== FEATURES.length) throw new Error('v0.12.0/chapters.tsx does not match timeline.ts');
