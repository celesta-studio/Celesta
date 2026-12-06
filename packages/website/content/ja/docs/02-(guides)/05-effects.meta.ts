import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'effects',
  title: 'エフェクト',
  description: 'レイヤーやグループに、ぼかし、影、色のフィルターをかける。グリーンバックの映像をクロマキーで合成し、ブレンドモードで重ね方を変える。そのほかの効果は WGSL のシェーダーで書ける。',
});
