`@celesta.studio/math` は動きの数値を扱う、外部依存のない小さなツールキットです。シード付き乱数、滑らかなノイズ、数値の整形、波、角度、2D 座標を提供します。ランタイムに同梱されており、直接インポートできます。

```tsx title="インポート"
import { random, randomRange, noise } from '@celesta.studio/math';
```

**File → Set Up TypeScript** でエディタの型を設定します（[最初の React コンポジション](/ja/docs/react-compositions/)を参照してください）。[Web エディター](/ja/#playground)でも `@celesta.studio/react`、`@celesta.studio/math`、`react` を使えます。このパッケージは npm にもあります。プラグインのモジュールなど、Celesta の外に置くコードの型とテストに使うためのもので、コンポジションでは入れません。

この章では乱数を扱います。[ノイズと fbm](/ja/docs/math-noise/) では滑らかな揺れ、[整形・波・幾何](/ja/docs/math-shaping/) では日常的なヘルパーを説明します。

## Math.random() を使わない理由

コンポジションはフレームの関数です。プレビューは逆方向にも移動し、書き出しは順番に進みますが、同じフレームでは同じ描画結果になる必要があります。`Math.random()` は呼ぶたびに値が変わるため、スクラブするたびに星の位置が飛び回ります。`@celesta.studio/math` の関数はすべて入力だけで決まる純粋関数で、同じシードならプレビューでも書き出しでも、どのマシンでも同じ値を返します。

## シード

`Seed` は数値または文字列です。`random(seed)` は `[0, 1)` の値を返し、同じシードなら同じ値になります。ランダム化する各対象にシードを与え、インデックスやプロパティごとに変えます。

```tsx title="プロパティごとのシード"
const x = randomRange(`star-${i}-x`, 0, 1920);
const y = randomRange(`star-${i}-y`, 0, 1080);
const size = randomRange(`star-${i}-size`, 2, 6);
```

- シードを再利用すると値も再利用されます。`random('a')` は 2 回呼んでも同じ値なので、`x` と `y` に別のシードを使わないと星が対角線に並びます。
- 小数もそれ自体が独立したシードとして扱われます。`0.5` は `0` や `1` と衝突しません。一方、`0.5` と `'0.5'` のように数値とその文字列表現は同じシードになります。
- シードは文字列または有限の数値にしてください。`NaN` と `Infinity` は関数名を含むエラーを投げます。
- 時間で値を変えるにはシードに時間を入れます。`random(Math.floor(frame / 4))` は 4 フレームごとに変わり、ちらつきやグリッチに向きます。滑らかに変えるには [`noise`](/ja/docs/math-noise/) を使います。

## 乱数の関数

**乱数**

| API | 用途 |
| --- | --- |
| `random(seed)` | `[0, 1)` の数値を返します。 |
| `randomRange(seed, min, max)` | `[min, max)` の数値を返します。 |
| `randomInt(seed, min, max)` | `min`〜`max` の整数（**両端を含む**）を返します。間に整数が存在しない場合はエラーになります。 |
| `randomBool(seed, probability?)` | 指定した確率で `true` を返します（既定値は `0.5`）。 |
| `randomSign(seed)` | `-1` と `1` を半々の確率で返します。方向や回転の反転に便利です。 |
| `randomPick(seed, items)` | `items` から要素を 1 つ返します。空リストの場合はエラーになります。 |
| `shuffle(seed, items)` | `items` を並べ替えた**コピー**を返します。元のリストは変更しません。 |
| `randomGaussian(seed, mean?, stdDev?)` | 正規分布に従う値を返します。多くは `mean` の周囲 `stdDev` 内に収まり（既定値は `0` と `1`）、一部は大きく離れます。 |
| `randomInCircle(seed, radius?, center?)` | 円盤の面積に均等に散らばる点 `{ x, y }` を返します。既定値は原点中心、半径 `1` です。 |

## シード付きの星空

シードが固定なので、星の配置は全フレームで同じです。[`noise`](/ja/docs/math-noise/) による移動だけが変わります。

```tsx title="ゆっくり動く星空"
import { noise, randomRange } from '@celesta.studio/math';

function Stars() {
  const frame = useCurrentFrame();
  return <>
    {Array.from({ length: 80 }, (_, i) => (
      <Rect key={i} width={4} height={4} cornerRadius={2} fill="#ffffff"
        x={randomRange(`star-${i}-x`, 0, 1920) + noise(i, frame / 40) * 30}
        y={randomRange(`star-${i}-y`, 0, 1080)}
        opacity={randomRange(`star-${i}-o`, 0.2, 0.8)} />
    ))}
  </>;
}
```

## 選択と並べ替え

`randomPick` と `shuffle` はパレットやキャプションなどの既存リストから選びます。インデックスなど安定した値をシードにします。

```tsx title="パレットとランダムな順序"
const palette = ['#a68bbf', '#7cf29c', '#f2c97c', '#7cc4f2'];

const color = randomPick(`bar-${i}-color`, palette);
const order = shuffle('slides', ['intro', 'demo', 'pricing', 'outro']);
const mirrored = randomBool(`bar-${i}-flip`, 0.3); // 約 30% の確率で反転
const spin = 45 * randomSign(`bar-${i}-spin`);     // 時計回りまたは反時計回り
```

## 自然な散らばり

一様乱数はすべての値が同じ確率で出るため、人工的に見えることがあります。`randomGaussian` は中心付近に値を集め、`randomInCircle` は円盤の中央に偏らず面積あたり均等に点を散らします。そのため粒子の広がりが中心に密集せず、丸く均一になります。

```tsx title="粒子の広がり"
import { randomGaussian, randomInCircle } from '@celesta.studio/math';

const particles = Array.from({ length: 120 }, (_, i) => {
  const p = randomInCircle(`spark-${i}`, 260, { x: 960, y: 540 });
  const size = Math.max(2, randomGaussian(`spark-${i}-size`, 8, 3));
  return <Rect key={i} x={p.x} y={p.y} anchorX={0.5} anchorY={0.5}
    width={size} height={size} cornerRadius={size / 2} fill="#f2c97c" />;
});
```

> [!NOTE]
> **シードを変えて見た目を調整**
> ランダム配置があと少ししっくりこないときは、シードの接頭辞を `star-` から `sky-` に変えると全体の配置が入れ替わります。値は再現可能なので、プレビューで気に入った見た目がそのまま書き出されます。
