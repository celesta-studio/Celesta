import { definePageMetadata } from '@natsuneko-laboratory/makit/metadata';

export default definePageMetadata({
  id: 'export-checks',
  title: '公開前の確認',
  description: '動画を書き出すたびにラウドネスを測定する。--loudness で配信向けの -14 LUFS や放送向けの -23 LUFS に合わせられる。1 秒未満のシーン、単色の矩形しかない最初のフレーム、背景と見分けにくい文字も警告する。',
});
