import type { SubtitleCue } from '@celesta.studio/react';
import { CHAPTERS } from './chapters';
import { COMMITS, FEATURES, PULLS, SCENE_LIST } from './timeline';

// The film's subtitles, one cue a scene, in Japanese and English.
// --subtitles 'delta-0.11.0.{lang}.srt' writes one file per language.
export const CAPTION_LANGUAGES = ['ja', 'en'] as const;
export type CaptionLanguage = (typeof CAPTION_LANGUAGES)[number];

const d = (i: number) => `Δ${String(i + 1).padStart(2, '0')} ${FEATURES[i].name}`;

const TEXTS: Record<CaptionLanguage, readonly string[]> = {
  ja: [
    `Celesta v0.10.0 → v0.11.0。マージされた ${PULLS} 本のプルリクエストと ${COMMITS} コミットを、ラフカットから仕上げまでの順に。`,
    `${d(0)} — celesta init がウィンドウなしでテンプレートからプロジェクトを作り、celesta export が書き出す`,
    `${d(1)} — rough のシーンは名前・説明・長さのカードとして再生され、status を外すとシーンそのものになる`,
    `${d(2)} — keyframes() はキーごとのイージングでフレームの値を返す。ホールド中のドリフトと、次のキーへ跳ぶ whip`,
    `${d(3)} — Easings に 4 つのファクトリー。CSS の cubic-bezier、steps、行き過ぎ量と周期を決められる back と elastic`,
    `${d(4)} — TextReveal は単語・文節・1 文字ごとに現れ、タイプライターは選んだ文字のあとで待てる`,
    `${d(5)} — definePalettes は 4 つのロールとそのブレンドに名前を付け、パレットを替えると映像全体の色が替わる。この映像も 1 つのパレットから`,
    `${d(6)} — score プラグインは効果音・ドラム・シンプルな音楽を、映像と同じ拍に対する呼び出しから作る。この BGM もそれ`,
    `${d(7)} — レビューコメントはシーンの id に付くので、カットが変わってもついていく。エージェントは MCP で一覧・返信・解決する`,
    `${d(8)} — 点滅、低いコントラスト、短いシーン、何もない最初のフレームを報告し、フレームの時計と乱数はその時刻で決まる`,
    `${d(9)} — 組み込みのエンコーダーで GIF を書き出し、YouTube や Shorts の公式プリセットを選び、速度と残り時間を見る`,
    'MORE — doctor、GPU での YUV 変換、先読みデコード、シーンのエラー境界、ドラッグ＆ドロップ、メッシュのブレンド、Linux、--json',
    'Celesta 0.11.0 — Every update is a diff.',
  ],
  en: [
    `Celesta v0.10.0 → v0.11.0: ${PULLS} merged pull requests and ${COMMITS} commits, from a rough cut to final.`,
    ...CHAPTERS.map((chapter, i) => `${d(i)} — ${chapter.caption}`),
    'MORE — doctor, YUV on the GPU, decode prefetch, scene error boundaries, drag and drop, mesh blends, Linux, and --json.',
    'Celesta 0.11.0 — Every update is a diff.',
  ],
};

const cues = (texts: readonly string[]): readonly SubtitleCue[] =>
  SCENE_LIST.scenes.map((scene, i) => ({ from: scene.from, durationInFrames: scene.durationInFrames, text: texts[i] }));

export const CAPTIONS: Record<CaptionLanguage, readonly SubtitleCue[]> = { ja: cues(TEXTS.ja), en: cues(TEXTS.en) };
