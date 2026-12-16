import type { SubtitleCue } from '@celesta.studio/react';
import { CHAPTERS } from './chapters';
import { COMMITS, FEATURES, PULLS, SCENE_LIST } from './timeline';

// The film's subtitles, one cue a scene, in Japanese and English.
// --subtitles 'delta-0.12.0.{lang}.srt' writes one file per language.
export const CAPTION_LANGUAGES = ['ja', 'en'] as const;
export type CaptionLanguage = (typeof CAPTION_LANGUAGES)[number];

const d = (i: number) => `Δ${String(i + 1).padStart(2, '0')} ${FEATURES[i].name}`;

const TEXTS: Record<CaptionLanguage, readonly string[]> = {
  ja: [
    `Celesta v0.11.0 → v0.12.0。マージされた ${PULLS} 本のプルリクエストと ${COMMITS} コミットを、1 つの 3D 空間の中で。`,
    `${d(0)} — Scene3D の中では、3D プラグインのレイヤーが 1 つの空間のメンバーになる。カメラとライトは 1 組で、それぞれを座標で置く`,
    `${d(1)} — shadows を付けると、メインのライトから深度マップが描かれ、メンバーどうしが影を落とし合う`,
    `${d(2)} — プラグインのシーンマテリアルは、頂点ごとのストリームを 6 本まで受け取り、UV とストリームをモーフし、独自のデフォーマーでスキニングし、頂点からフラグメントへ値を渡せる`,
    `${d(3)} — インスペクターがプロパティのキーを一覧する。再生ヘッドの位置に追加し、フレーム・値・イージングを変えると、TSX が書き換わる`,
    `${d(4)} — プロパティパネルで、ぼかし・ブレンドモード・すべてのトランスフォーム、線と矢印の形とストローク、アニメーション画像のタイミングを編集できる`,
    `${d(5)} — 出力の名前を .m4a、.wav、.mp3 にすると、音だけを書き出す。フレームは 1 枚も描かない`,
    `${d(6)} — プラグインは必要なプラグインを宣言し、エントリーのバンドルにフックし、Agent Skill を同梱できる。Celesta がそれをプロジェクトにコピーする`,
    `${d(7)} — CLI だけのリリースがあり、Homebrew で入る。ベータチャンネルも。パッケージは同じバージョンで npm に`,
    `${d(8)} — 不透明な図形に隠れるフラグメントを省き、コンテンツの種類ごとにパイプラインを分け、連続する矩形を詰めて送る`,
    `${d(9)} — FFmpeg プラグインに Linux の NVENC と VA-API。AVFoundation のエンコーダーにはハードウェアを切る設定`,
    'MORE — VRM の motion、アップデート通知、新しいアイコン、Remotion からの移行ガイド、はじめての動画ガイド、音声の再読み込み、隔離の通知、ARM64 の CI',
    'Celesta 0.12.0 — Every update is a diff.',
  ],
  en: [
    `Celesta v0.11.0 → v0.12.0: ${PULLS} merged pull requests and ${COMMITS} commits, inside one 3D space.`,
    ...CHAPTERS.map((chapter, i) => `${d(i)} — ${chapter.caption}`),
    'MORE — VRM motion, an update notice, a new icon, a guide from Remotion, a first video guide, audio reload, a quarantine notice, and ARM64 CI.',
    'Celesta 0.12.0 — Every update is a diff.',
  ],
};

const cues = (texts: readonly string[]): readonly SubtitleCue[] =>
  SCENE_LIST.scenes.map((scene, i) => ({ from: scene.from, durationInFrames: scene.durationInFrames, text: texts[i] }));

export const CAPTIONS: Record<CaptionLanguage, readonly SubtitleCue[]> = { ja: cues(TEXTS.ja), en: cues(TEXTS.en) };
