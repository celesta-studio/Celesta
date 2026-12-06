import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'export-gpu',
  title: 'Graphics API and GPU',
  description: 'Celesta picks Vulkan, Metal, DX12, or OpenGL automatically, and --driver chooses one. On Linux without a GPU, Mesa\'s software Vulkan driver renders on the CPU.',
});
