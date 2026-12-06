import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'editor-scenes',
  title: '1 つのシーンだけを変えるか、すべてのシーンを変えるか',
  navigation: { title: '編集の範囲を選ぶ' },
  description: '複数のシーンで使うコンポーネントは、同じ要素をそれぞれのシーンに描く。編集で今のシーンだけを変えるか、すべてのシーンが共有する値を変えるかを選べる。',
});
