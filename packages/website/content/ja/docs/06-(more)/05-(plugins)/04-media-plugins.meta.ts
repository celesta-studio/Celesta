import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'media-plugins',
  title: 'メディアプラグインとコーデック',
  description: 'Celesta は動画と音声をメディアプラグインで読み書きする。アプリには標準の FFmpeg が同梱されている。Linux で H.264 の MP4 を書き出すには、別途 ffmpeg-x264 のダウンロードが必要。',
});
