import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'plugin-dependencies',
  title: 'ほかのプラグインを必要とするプラグイン',
  description: '使いたいプラグインを追加すると、それが必要とするプラグインも Celesta がロックしてダウンロードする。必要なプラグインが動かないときは、そのプラグインを読み込まず、理由と対処を表示する。',
});
