## 描画前にデータを読み込む

各フレームは同期的に描画されるため、コンポーネント内でファイルの読み込みやネットワーク通信を待機することはできません。代わりに `async prepare()` をエクスポートしてその中で処理を行います。`prepare()` は各ランタイムの最初のフレームの前に一度だけ実行されます。GPU での動画の書き出しでは[複数のランタイム](/ja/docs/export/)を使うことがあるため、それぞれ独立して同じデータを準備できるようにしてください。取得した結果をモジュールレベルの変数に保存し、描画中に参照します。

```tsx title="一度取得して全フレームで使う"
let headlines: string[] = ['Hello from Celesta'];

export async function prepare() {
  try {
    const response = await fetch('https://example.com/headlines.json');
    headlines = (await response.json()) as string[];
  } catch (error) {
    console.error('Using the fallback headline', error);
  }
}
```

オフラインでも描画できるようフォールバック値を用意しておきます。同じ理由から、`loadLipSync()`、`loadPsdPreset()`、`preloadMedia()` も `prepare()` 内で実行します。

## データと props でコンポーネントを再利用する

設定は通常のオブジェクトやインポートした JSON データに置き、React コンポーネントの props として渡します。データ用の JSON ファイルは、`.celesta.json` のタイムラインプロジェクトとは別のものです。props に型を付けておくと、各使用箇所の誤りをエディタがチェックしてくれます。

```tsx file=examples/data.tsx title="data.tsx"
```

> [!NOTE]
> **既存の JSON プロジェクトとの連携**
> `ProjectProvider`、`useProjectProperty()`、`defineProjectProperties()`、`registerComponent()` は既存の JSON プロジェクトとの連携を引き続きサポートしています。新しい React コンポジションでは必須ではありません。既存ファイルの保守には[旧形式のタイムラインの説明](/ja/docs/timelines/)を参照してください。

## コードを変えずにパレットを切り替える

パレットは、映像で使う色を 4 つの役割に分けます。`ground` は最も後ろに敷く地の色、`main` は主役の色、`second` は文字の色、`accent` はアクセントとして随所に差す色です。`ground` より少し明るいカードや半透明の線のように、これらの役割から導く色は `derived` に一度だけ名前を定義しておけば、パレットごとにそれぞれの色から自動生成されます。役割名と派生色名だけで描画しておけば、パレットを切り替えるだけで映像全体の配色が切り替わります。

```tsx title="2 つのパレットを Properties パネルで選ぶ"
import {
  Composition, Rect, Text, Theme, alpha, defineProjectProperties, definePalettes, getProjectProperty, mix,
} from '@celesta.studio/react';

const palettes = definePalettes({
  harbor: { ground: '#0F2A3D', main: '#5FD3B5', second: '#EAF4F2', accent: '#F2B544' },
  paper:  { ground: '#F4F1EA', main: '#1F4E79', second: '#111111', accent: '#D93A12' },
}, {
  derived: {
    card: mix('ground', 'main', 0.14), // ground 86%、main 14%
    veil: alpha('second', 0.2),        // second を不透明度 20% で
  },
});

defineProjectProperties({ palette: palettes.property({ label: 'Palette' }) });

export default function Film() {
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={90}>
      <Theme palette={palettes.get(getProjectProperty('palette'))}>
        <Rect width={1920} height={1080} fill="ground" />
        <Rect x={160} y={160} width={1600} height={760} fill="card" stroke="veil" strokeWidth={2} />
        <Text x={240} y={240} fontSize={96} fontWeight={700} color="second">Harbor report</Text>
        <Rect x={240} y={380} width={320} height={12} fill="accent" />
      </Theme>
    </Composition>
  );
}
```

- `<Theme palette>` を指定すると、役割名と派生色名が `<Theme>` の色名として使えるようになります。`<Text color>`、図形の `fill` や `stroke`、`@celesta-plugin/components` の色に関する props など、`<Theme>` の色名が使えるすべての場所で利用できます。同時に渡した `colors` はパレットの色より優先され、入れ子にした `<Theme>` は従来どおり色名を追加します。現在適用されているパレットは `useTheme().palette` で取得できます。
- `mix(a, b, amount)` は `a` から `b` へ `amount` の割合だけ混合した色を返し、CSS の `color-mix(in srgb, …)` と同じ動作をします。`alpha(color, amount)` は色を保ったまま不透明度を `amount` 倍にします。色を指定する各引数（`a`、`b`、`color`）には、役割名、それより上で定義した派生色名、または 16 進カラーコードを指定できます。
- `palettes.property()` はパレット名を選択肢とするメニュープロパティです。**Properties** パネル、エントリと同じフォルダの `props.json`、エクスポーターの `--props '{"palette":"paper"}'` や `--props-file` からパレットを選択できます。定義されていないパレット名は、最初のフレームを描画する前に拒否されます。
- 各役割には `#RRGGBB` または `#RRGGBBAA` 形式の色を指定する必要があります。それ以外の形式では `definePalettes()` が例外を送出します。`ground` に対する `second` のコントラスト比が文字に十分な 4.5:1 未満の場合、パレット名と比率を含む警告が出力されます。同じ検証結果は `palettes.check()` でも取得できます。
