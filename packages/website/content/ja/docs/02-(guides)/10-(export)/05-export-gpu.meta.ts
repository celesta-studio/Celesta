import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'export-gpu',
  title: '描画 API と GPU',
  description: '描画 API は Vulkan、Metal、DX12、OpenGL から自動で選ばれ、--driver で指定もできる。GPU がない Linux では、Mesa のソフトウェア Vulkan ドライバーを使えば CPU で描画できる。',
});
