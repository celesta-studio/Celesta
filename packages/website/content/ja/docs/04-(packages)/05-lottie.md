`@celesta-plugin/lottie` は、After Effects から Bodymovin で書き出した Lottie の JSON を、コンポジションのフレームに合わせて描画します。各フレームはその時刻だけから決まるパス・グループ・マスクとして描画されるため、プレビュー、書き出し、`@celesta.studio/web` のどれでも同じ描画結果になり、どのフレームへスクラブしても再生したときと同じ結果になります。

> [!NOTE]
> **プラグインを追加する**
> `@celesta-plugin/lottie` は Celesta の[プラグインレジストリ](/ja/docs/plugins/#レジストリのプラグイン)にある公式プラグインです。`celesta` コマンドでプロジェクトに追加すると、`celesta.config.json` に宣言し、`celesta.lock` にバージョンを固定してダウンロードします。
>
> ```sh
> celesta plugin add lottie
> ```
>
> プラグインのバージョンは Celesta 本体に連動しています。プレリリース版の Celesta を使う場合は、`celesta plugin add lottie@0.10.0-alpha.4` のようにプレリリースバージョンを明示してください（プレリリースを指定しない要件には一致しません）。デスクトップアプリは、信頼済みとして保存されたプロジェクト（`celesta.config.json` を持つプロジェクト）の `celesta.lock` を読み込み、固定されたバージョンを実行します。そのようなプロジェクトを開いたとき、ロックされたプラグインがまだダウンロードされていなければダウンロードの確認が表示されます。
>
> `@celesta.studio/lottie` をインポートするコンポジションも引き続き動作します。Celesta はそのパッケージを同梱したまま、移行先のインポートと実行すべき `celesta plugin add` コマンドを警告で案内します。

ブラウザのプレイグラウンド（`@celesta.studio/web`）には `@celesta-plugin/lottie` が組み込まれているため、プラグインの追加は不要です。

## アニメーションを配置する

JSON ファイルをインポートし、その内容を `data` に渡します。

```tsx
import { Composition, Sequence } from '@celesta.studio/react';
import { Lottie } from '@celesta-plugin/lottie';

import confetti from './confetti.json';

export default function Root() {
  return (
    <Composition width={1920} height={1080} fps={60} durationInFrames={300}>
      <Lottie data={confetti} x={960} y={540} anchorX={0.5} anchorY={0.5} width={800} />
      <Sequence from={120}>
        <Lottie data={confetti} endFrame={30} playbackRate={2} loop={false} />
      </Sequence>
    </Composition>
  );
}
```

| Props | 用途 |
| --- | --- |
| `data` | Lottie の JSON の内容です。 |
| `width` / `height` | 描画するサイズです。既定値はファイルの `w` × `h` で、片方だけ指定すると縦横比を保ちます。この枠の外は描画されません。 |
| `playbackRate` | 再生速度です。既定値は `1` で、負の値で逆再生します。 |
| `loop` | 既定値は `true` です。`false` の場合は `endFrame` の 1 フレーム前で停止します。 |
| `startFrame` / `endFrame` | 再生する範囲を、ファイル自身のフレームで指定します。既定値はファイルの `ip` / `op` です。 |
| `assetsPath` | 画像レイヤーのファイルがあるフォルダです。`<Image>` の `src` と同じくエントリからの相対パスで指定します。既定値は各画像アセットの `u` です。 |
| `onWarning` | 描画できない機能ごとにメッセージを受け取ります。既定値は `console.warn` で、同じファイルについて重複せず 1 回だけ通知されます。 |

`x`、`y`、`anchorX`、`anchorY`、`rotation`、`opacity` などの共通の props も使えます。再生は親の `Sequence` のフレーム 0 から始まります。ファイルのフレーム間は補間されるため、30 fps のファイルも 60 fps の動画で滑らかに動きます。

## 対応している機能

- レイヤー：シェイプ、プリコンポジション（タイムリマップと伸縮を含む）、平面、画像、ヌル。親子関係、ブレンドモード。
- マスク：加算、減算、交差、反転、不透明度。トラックマット：アルファ、ルミナンス、それぞれの反転。
- シェイプ：グループ、パス、長方形（角丸を含む）、楕円、スター、多角形、塗り、線（破線、線端、角）、線形・円形グラデーション、パスのトリミング。

テキストレイヤー、エクスプレッション、エフェクトとレイヤースタイル、3D レイヤー、自動方向、パスの結合、リピーター、角を丸くする、偶奇の塗りルール、円形グラデーションのハイライト、マスクの拡張、埋め込まれた（base64 の）画像は描画されず、警告が出力されます。画像は別ファイルとして書き出してください。`inspectLottie(data)` は、描画せずに同じメッセージの配列を返します。
