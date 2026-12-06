import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'export-checks',
  title: 'Check before you publish',
  description: 'Every video export measures loudness, and --loudness brings the mix to -14 LUFS for streaming or -23 for broadcast. Exports also warn about scenes under a second, a first frame of solid rectangles only, and low-contrast text.',
});
