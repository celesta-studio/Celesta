import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'plugin-dependencies',
  title: 'Plugins that need other plugins',
  description: 'Add the plugin you want, and Celesta locks and downloads the plugins it needs. A plugin whose dependency cannot run is skipped, with the reason and what to do.',
});
