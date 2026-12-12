`@celesta-plugin/code` はコンポジション内に構文ハイライト付きのソースコードを描画します。[twinkleplop](https://twinkleplop.pngwn.at) でトークン化し、各行を色区間を持つ Celesta の `Text` レイヤー 1 つで、行ハイライトを `Rect` で描画するため、ほかのレイヤーと同様に拡大縮小・フェード・ぼかし・書き出しができます。任意のパッケージであり、`@celesta.studio/react` はこれに依存しません。

> [!NOTE]
> **プラグインについて**
> `@celesta-plugin/code` は Celesta の[プラグインレジストリ](/ja/docs/plugin-registry/)にある公式プラグインです。Celesta はこのプラグインを同梱しているため、`@celesta-plugin/code` をインポートするコンポジションは何も追加せずに動作します。プロジェクトで使うバージョンを固定したい場合は、`celesta` コマンドで追加すると、`celesta.config.json` に宣言し、`celesta.lock` にバージョンを固定してダウンロードします。追加したプラグインは同梱版より優先されます。
>
> ```sh
> celesta plugin add code
> ```
>
> プラグインのバージョンは Celesta 本体に連動しています。プレリリース版の Celesta を使う場合は、`celesta plugin add code@0.10.0-alpha.4` のようにプレリリースバージョンを明示してください（プレリリースを指定しない要件には一致しません）。デスクトップアプリは、信頼済みとして保存されたプロジェクト（`celesta.config.json` を持つプロジェクト）の `celesta.lock` を読み込み、固定されたバージョンを実行します。そのようなプロジェクトを開いたとき、ロックされたプラグインがまだダウンロードされていなければダウンロードの確認が表示されます。
>
> `@celesta.studio/code` をインポートするコンポジションも引き続き動作します。Celesta は同梱版を使い、移行先のインポートが `@celesta-plugin/code` であることを警告で案内します。

## 最初のコードブロック

```tsx title="code-block.tsx"
import { Assets, Composition, Font, Rect } from '@celesta.studio/react';
import { Code, codeThemes } from '@celesta-plugin/code';

const source = `const message: string = 'Hello, Celesta.';
console.log(message);`;

const style = { fontFamily: 'IBM Plex Mono', fontSize: 40, lineHeight: 60 };

export default function Root() {
  return (
    <Composition width={1280} height={480} fps={30} durationInFrames={90}>
      <Assets>
        <Font src="./fonts/IBMPlexMono-Regular.ttf" />
      </Assets>
      <Rect width={1280} height={480} fill="#161418" />
      <Code x={64} y={64} language="ts" style={style} theme={codeThemes.dark}>
        {source}
      </Code>
    </Composition>
  );
}
```

`Code` は唯一の子としてソースの文字列を取ります。インデントと末尾の改行も描画の一部なので、文字列内に残してください。

## フォント

**等幅**フォントを使います。`Code` の既定値は JetBrains Mono、24 px、行高は文字サイズの 1.5 倍です。上のように `<Font src="…" />` で読み込むか、描画するマシンにインストールします。フォントが見つからない場合は、ほかのテキストと同様にフォールバックします。

## Props

**Code の props**

| API | 用途 |
| --- | --- |
| `children` | ソースコードの文字列です。 |
| `language` | `tsx`、`ts`、`json`、`bash`、または `text`（既定値、色付けなし）を指定します。 |
| `style` | Celesta の `TextStyle` です。`fontFamily`、`fontSize`、`lineHeight` などを指定します。左揃えで折り返さず、文字色はテーマが設定します。左揃え以外の `align` はエラーになります。合字を持つフォントで `===` や `->` を記述どおりに表示するには、`fontFeatures: { liga: false, calt: false }` を指定します。 |
| `theme` | トークンの色、既定の文字色、行ハイライトの色を設定します。既定値は `codeThemes.dark` です。 |
| `tabSize` | タブ幅を文字数で指定します。既定値は `2` です。 |
| `highlightLines` | 帯で強調する行番号を 1 始まりで指定します。 |
| `highlightWidth` | 帯の幅をピクセルで指定します。既定値はソースの幅です。周囲のパネルの端まで伸ばせます。 |
| `visibleCharacters` | 入力効果で表示するソースの文字数です。[code：入力・キャレット・トークン](/ja/docs/code-typing/)を参照してください。 |
| `x`, `y`, `scale`, `rotation`, `anchorX`/`anchorY`, `opacity`, `blendMode`, `blur`, `shadow`, `glow` | 通常のレイヤー props はブロック全体に適用されます。 |

## 行ハイライト

`highlightLines` は指定した行の背後に、幅と行高いっぱいの帯を描画します。コードの入力アニメーション中でも表示されます。

```tsx title="1 行を強調"
<Code x={64} y={64} language="ts" style={style} highlightLines={[2]} highlightWidth={1152}>
  {source}
</Code>
```

フレームに応じてリストを変えると強調も動きます。各帯は軽量なので、拍やキューごとに行を変えられます。

## テーマ

`codeThemes.dark` と `codeThemes.light` をそのまま使えます。テーマは背景を描かないので、デザインに合う `Rect` を背後に置きます。組み込みテーマを展開し、必要な値を上書きするとカスタマイズできます。

```tsx title="カスタムテーマ"
const theme = {
  ...codeThemes.dark,
  highlightLine: '#a68bbf30',
  tokens: { ...codeThemes.dark.tokens, keyword: '#e0b7ff' },
};
```

トークン名は twinkleplop の `keyword`、`string`、`comment`、`number`、`function`、`type`、`tag_name`、`attr_name`、`punctuation`、`operator` などです。JSON のキーは `property`、文字列値は `string` と `string_escape` です。bash では語の途中のハイフン、ドット、スラッシュもその語の `identifier` に含まれる（`Celesta-export`、`scripts/migrate-packages.mjs`）ので、`keyword` と `builtin` は語全体にだけ付き、`--bit-depth` のようなフラグは 1 つの `parameter` です。テーマにない名前は `foreground` を使います。

続けて[入力効果・キャレット・トークン](/ja/docs/code-typing/)を参照してください。
