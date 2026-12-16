`@celesta-plugin/score` は、動画の効果音とシンプルな音楽をデータで記述するプラグインです。tick・pop・whoosh などの効果音、いくつかの旋律用の音色、ドラム、拍のグリッドを使えます。スコアは映像と同じフレーム・秒・拍に対して記録され、`prepare()` で WAV ファイルに書き出されて `<Audio>` で再生されます。そのためプレビューと書き出しは同じファイルを再生し、そのファイルは何度実行しても、どのシステムでもバイト単位で同じになります。音声ファイルは不要です。

> [!NOTE]
> **プラグインを追加する**
> `@celesta-plugin/score` は Celesta の[プラグインレジストリ](/ja/docs/plugin-registry/)にある公式プラグインです。`celesta` コマンドでプロジェクトに追加すると、`celesta.config.json` に宣言し、`celesta.lock` にバージョンを固定してダウンロードします。
>
> ```sh
> celesta plugin add score
> ```
>
> プラグインのバージョンは Celesta 本体に連動しています。プレリリース版の Celesta を使う場合は、`celesta plugin add score@0.10.0-alpha.4` のようにプレリリースバージョンを明示してください。レジストリには Celesta 0.11.0 から登録されています。まだリリースされていない変更を試すときは、リポジトリのチェックアウト先で `node scripts/plugins/build.mts plugins/score` を実行してビルドし、`Celesta-export` に `--plugin-dir plugins/dist` を渡すか、そのフォルダを `CELESTA_PLUGIN_PATH` に追加してください。

スコアは Node のファイルシステムを使って書き出すため、動作するのはデスクトップアプリと `Celesta-export` です。ブラウザのプレイグラウンド（`@celesta.studio/web`）では動作しません。

## スコアを書く

`defineScore()` はモジュールの読み込み時にビルダーを 1 回だけ実行し、記録するたびに名前と値を確かめます。`prepare()` で書き出し、`<ScoreAudio>` をコンポジションの最上位に置きます。

```tsx
import { Composition, defineScenes } from '@celesta.studio/react';
import { typewriterFrames } from '@celesta.studio/text';
import { ScoreAudio, defineScore } from '@celesta-plugin/score';

const scenes = defineScenes([
  { id: 'intro', durationInFrames: 120 },
  { id: 'main', durationInFrames: 240 },
]);
const grid = { bpm: 120 }; // useBeat(grid) にも渡せる
const typing = { from: 12, framesPerChar: 3 };

export const score = defineScore({ fps: 30, durationInFrames: scenes.durationInFrames }, s => {
  s.tempo(grid);
  s.master({ gain: 0.8, fadeOut: 1.5 });
  s.ticks(typewriterFrames('npm run build', typing)); // 1 文字に 1 tick
  s.fx('whoosh', { frame: scenes.scenes[1].from, reverse: true }); // カットに向かって膨らむ
  s.program('lead', 'marimba', { pan: -0.2, bright: 0.7 });
  s.run('lead', ['C5', 'D5', 'E5', 'G5'], { beat: 8, step: 0.5, cresc: 0.2 });
  s.drums({ kick: 'x...x...', hat: '.x.x.x.X' }, { beat: 8, repeat: 4 });
});

export async function prepare() {
  await score.prepare();
}

export default function Film() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={scenes.durationInFrames}>
      {/* … */}
      <ScoreAudio score={score} />
    </Composition>
  );
}
```

リポジトリの `examples/score` は、この方法で作った 12 秒の作品です。

## タイミング

どの呼び出しも、時刻を次のどれか 1 つで受け取ります。

| キー | 意味 |
| --- | --- |
| 数値、または `frame` | コンポジションのフレームです。小数も使えます（128 BPM の拍はフレームの間に来ます）。 |
| `t` | 先頭からの秒数です。 |
| `beat` | `s.tempo()` で設定したグリッド上の拍です。`0` から数えます。 |

長さは `frames`・`dur`（秒）・`beats` のどれか 1 つまで指定できます。長さを省略した音符は、`beat` で始まるときは 1 拍、それ以外は 0.5 秒発音します。

`s.tempo({ bpm, beatsPerBar, offset })` は `useBeat()`・`beatAt()` と同じオプションを受け取るため、同じオブジェクトを両方に渡せば映像と音が 1 つのグリッドに乗ります。`offset` は 0 拍目のフレームです。もう一度呼ぶと、それ以降の呼び出しのグリッドが変わります。`s.beatFrame(n)` は拍が来るフレームを返します。`defineScenes()` や `computeSeries()` のシーン開始、`useCue()` のリストのフレーム、`typewriterFrames()` はいずれもフレームなので、そのまま渡せます。

## 呼び出し

| 呼び出し | 記録するもの |
| --- | --- |
| `s.program(track, patch, { gain, pan, reverb, bright })` | トラックに音色を割り当てます。音符は記録した時点のトラックの設定を使います。 |
| `s.note(track, pitch, { …time, …length, vel })` | 音符を 1 つ記録します。音高は MIDI 番号（60 が C4）か、`'C4'`・`'F#3'`・`'Bb2'` のような音名です。 |
| `s.chord(track, pitches, { …time, …length, vel })` | 複数の音符を同時に発音する和音を記録します。 |
| `s.run(track, pitches, { …time, step, cresc, vel })` | 等間隔に並ぶ音符を記録します。`step` の単位は開始時刻と同じで、`frame` ならフレーム、`t` なら秒、`beat` なら拍です。`cresc` は最初の音符から最後の音符にかけて徐々に `vel` に加算されます。 |
| `s.pattern(track, 'x.X.o.xx', { …time, step, repeat, pitch, beats, vel })` | 1 文字を `step` 拍（既定値は半拍）としてパターンを記録します。`x` は音符、`X` はアクセント、`o` はゴースト、`.` と `-` は休符で、スペースと `\|` は無視されます。`pitch` にリストを渡すと順に使います。 |
| `s.drums({ kick: 'x...', hat: '.x.x' }, { …time, step, repeat, vel })` | 同じ文字記法でドラムパターンを記録します。各パートはそれぞれの長さで独立して繰り返されます。 |
| `s.drum(name, time or { …time, vel, pitch, pan, gain, reverb })` | ドラムを 1 打記録します。第 2 引数には時刻の数値または時刻キーを含むオブジェクトを渡します。 |
| `s.fx(name, time or { …time, dur, vel, pitch, pan, gain, reverb, reverse })` | 効果音を 1 つ記録します。`pitch` は半音単位で高さを変えます。`dur` は `sparkle`・`whoosh`・`revswell`・`roll` の全体の長さを指定し（既定値は 0.6・0.6・1.2・1 秒）、音はその長さの中で終わります。 |
| `s.ticks(times, { sound, vary, vel, pitch, pan, gain, reverb })` | 各時刻に効果音（既定値は `tick`）を 1 つずつ記録します。`vary` を渡すと、各 tick の音高がその半音数の範囲で揺れます（揺れ方は毎回同じです）。 |
| `s.master({ gain, fadeIn, fadeOut, reverb })` | ミックス全体の音量、秒単位のフェード、残響の量を設定します。 |

`vel` は 0〜1 で、既定値は 0.8 です。`pan` は -1（左）〜1（右）、`reverb` は残響に送る割合で 0〜1 です。

| 種類 | 名前 |
| --- | --- |
| 音色 | `marimba` `vibes` `glock` `ep` `keys` `pluck` `bass` `pad` |
| ドラム | `kick` `snare` `clap` `sidestick` `hat` `openhat` `shaker` `tamb` `woodblock` `cowbell` `tom` `crash` `ride` |
| 効果音 | `tick` `click` `doubleclick` `pop` `ding` `chime` `sparkle` `whoosh` `revswell` `roll` `boing` `thud` |

音はその時刻から再生が始まります。ただし `reverse: true` の `whoosh` と `revswell` は、その時刻に向かって膨らんでそこで止まるため、カットやヒットに合わせられます。これらの開始位置は 0 より前になってもかまいませんが、0 より前の部分は含まれません。

## エラーと警告

- 未定義の音色・ドラム・効果音の名前、パターンに使えない文字、`s.tempo()` より前の `beat`、`s.program()` していないトラックの音符、範囲外の値はエラーになります。メッセージには呼び出し名と、綴りを間違えた名前なら近い候補が表示されます（`s.fx('wosh'): unknown effect "wosh"; did you mean 'whoosh'?`）。
- 0 より前のイベントはエラーになります。
- コンポジションの終わりと同時かそれ以降に始まる音は破棄され、`repeat` が末尾を越えたときなどには呼び出しごとに 1 つの警告が `score.warnings` と標準エラー出力に出力されます。逆向きの `whoosh` と `revswell` は指定した時刻の `dur` 前から始まるため、終わりちょうど、または少し後に合わせても、終わりより前の部分は再生されます。`defineScore()` に `strict: true` を渡すと警告ではなくエラーになります。終わりの時点でまだ響いている音はそこで切れます。

## ファイル

- `prepare()` は、コンポジションとちょうど同じ長さの 48 kHz・16 bit・ステレオの WAV を、エントリと同じフォルダ内の `.celesta/score/<sha256>.wav` に書き出します（保存先を変えるときは `prepare({ cacheDir })` を指定します）。ファイル名は解決済みのイベント、マスターの設定、シード、シンセサイザーのバージョンのハッシュなので、変更のないスコアは書き直されず、変更後のスコアが古いファイルを再生することもありません。
- シンセサイザーは IEEE 754 で丸めが 1 つに決まる演算とシード付きのノイズだけを使うため、バイト列はシステムにも Node.js のバージョンにも依存しません。`defineScore(…, { seed })` でノイズが変わります。
- `score.events` は、すべての音を秒とフレームに解決して並べたものです。音に合わせて何かを描くときに使えます。`score.toWav()` はファイルに書かずにバイト列を返します。
- `<ScoreAudio>` は `volume`・`duckGroup`・`duck` など、`<Audio>` のほかの props をすべて受け取ります。
