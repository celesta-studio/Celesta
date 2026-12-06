import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'plugin-registry',
  title: 'レジストリのプラグイン',
  description: 'celesta plugin add でレジストリからプラグインを追加すると、正確なバージョンが celesta.lock に記録され、ダウンロードされる。別のコンピューターでも同じバージョンのプラグインが使われる。',
});
