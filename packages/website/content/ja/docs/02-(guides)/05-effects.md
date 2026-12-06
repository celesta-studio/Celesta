エフェクトはレイヤーやグループの見た目を変えます。ぼかし・影・光彩、色補正、スタイライズ、クロマキー、自作のシェーダー、ブレンドモードがあります。レイヤーの配置とグループ化は[図形とレイアウト](/ja/docs/layout/)で説明します。

## ぼかし・影・光彩

描画レイヤーや `Group` に `blur`、`shadow`、`glow` を指定できます。値はフレームごとに変更でき、ぼかしの半径（最大 64 ピクセル）と影のずれは出力画像のピクセル単位です。`Group` では、子要素をまとめた結果にエフェクトを適用します。

```tsx title="光彩と影の付いたタイトル"
<Group glow={{ color: "#FFCC6680", blur: 12 }}>
  <Text style={{ fontSize: 96 }}
    shadow={{ color: "#000000B0", blur: 6, offsetX: 4, offsetY: 6 }}>
    Celesta
  </Text>
</Group>
```

## 色補正

描画レイヤーや `Group` には色補正も指定できます。値はフレームごとに変更できます。`brightness`・`contrast`・`saturation`（1 で元の色）、`hue`（色相を回す角度）、`grayscale`・`invert`（0 から 1）、`tint`（ピクセルに色を乗せる。`{ color, amount }`）、`vignette`（0 から 1、または `{ amount, radius, softness }`。レイヤーの矩形の端に向かって暗くする）があります。どれも CSS の `filter` 関数と同じく、乗算済みでない sRGB の色にかかり、アルファは変えず、結果を 0 から 1 に収めます。`shader` の後に、ここに挙げた順で適用され、`blur`・`shadow`・`glow` より先にかかります。次に挙げるスタイライズエフェクトは、その前後にかかります。プレビュー、書き出し、ブラウザ版エディターのいずれでも動きます。

```tsx title="古い写真のように"
<Image src="street.jpg" grayscale={1} tint={{ color: "#704214", amount: 0.35 }}
  contrast={1.1} vignette={0.6} />
```

別の順番で適用したいときや、カスタムシェーダーの間に挟みたいときは、`@celesta.studio/shader` の同名の関数を `shader` の配列に入れます：`shader={[ripple({ time }), grayscale(), vignette(0.6)]}`。

## スタイライズ

描画レイヤーや `Group` には、組み込みのスタイライズエフェクトも指定できます。値はフレームごとに変更できます。大きさや距離は出力のピクセル、角度は度で指定し、格子や中心はレイヤーの矩形を基準にします。

- `pixelate`：正方形のセルごとに平均します。数値はセルの大きさです。
- `halftone`：セルごとにその色の点を描き、点の面積をセルの明るさに合わせます。点の間は透明になります。数値は格子の間隔で、`{ size, angle }` で格子を回せます（既定は 45 度）。
- `chromaticAberration`：赤と青を逆向きにずらします。数値はずらす量で、`{ offset, angle }` で向きを指定します。
- `wave`：ピクセルを正弦波に沿って揺らします。`{ amplitude, wavelength, phase, angle }` で指定し、`phase` を動かすと波が進みます。
- `noise`：粒子状のノイズを加えます。0 から 1、または `{ amount, seed, monochrome }` で指定します。`seed` を省くと、そのレイヤーの `useCurrentFrame()` に合わせて毎フレーム変わりますが、同じフレームは何度描いても同じになります。止めたいときは `seed` を指定します。
- `scanlines`：横縞を暗くします。0 から 1、または `{ amount, spacing, thickness, offset }` で指定します。
- `zoomBlur`：中心に向かってぼかし、高速なズームのように見せます。0 から 1、または `{ amount, centerX, centerY }` で指定します。

props は `chromaKey`、`pixelate`、`wave`、`zoomBlur`、`chromaticAberration`、色補正、`halftone`、`noise`、`scanlines` の順に、どれも `shader` の後、`blur`・`shadow`・`glow` の前にかかります。別の順番で適用したいときは、`@celesta.studio/shader` の同名の関数を `shader` の配列に入れます。プレビュー、書き出し、ブラウザ版エディターのいずれでも動きます。

```tsx title="すり切れたビデオテープ"
<Group chromaticAberration={3} noise={0.12} scanlines={{ amount: 0.4, offset: frame / 4 }}>
  …
</Group>
```

## クロマキー

`chromaKey` はキーの色に近い色を透明にします。グリーンバックで撮った `<Video>` や `<Image>`（ほかのレイヤーでも）を合成するのに使います。文字列はキーの色で、`{ color, tolerance, softness, spill }` で調整します。

- `tolerance`（既定 0.2）：色の色度（BT.709 の CbCr）がキーの色にどれだけ近ければ透明にするか。明るさは見ないので、スクリーンの影の部分も同じように抜けます。
- `softness`（既定 0.1）：`tolerance` からどれだけ離れるまでに不透明へ戻すか。境界がなめらかになります。
- `spill`（既定 0.5、0 から 1）：残った部分から、キーの色かぶりをどれだけ取り除くか。明るさは保ちます。

無彩色はキーの色の色度と同じだけキーから離れています（`#00b140` なら 0.36、`#00ff00` なら 0.60）。`tolerance + softness` をそれより小さくしないと、灰色や黒も半透明になります。値はフレームごとに変更できます。`examples/greenscreen` に、Celesta 自身で描いた素材を抜く作例があります。

```tsx title="グリーンバックを抜く"
<Video src="presenter.mp4" chromaKey={{ color: "#00b140", spill: 0.8 }} />
```

## カスタムシェーダー

`@celesta.studio/shader` の `defineShader` で、WGSL のフィルタを定義できます。`fn effect(input: EffectInput) -> vec4f` を書き、出力の各ピクセルを乗算済みアルファの RGBA で返します。レイヤーのピクセルは `source_at(position)`（シーンのピクセル座標、補間あり）か `source_load(pixel)` で読みます。レイヤーの矩形の外を `source_at` で読むと透明になります。画面全体を歪ませるシェーダーで端に暗い帯が出るときは、矩形の端で折り返して読む `source_at_mirrored(position)` か、端のピクセルで止める `source_at_clamped(position)` を使います。`input.uv` はレイヤーの矩形の中での位置（0,0 から 1,1）で、`celesta` にはシーンの大きさとその矩形が入っています。パラメータは `params` で宣言し、使うたびに値を渡します。時間もパラメータとして渡すので、シーケンスや `FreezeFrame` の中でも正しく動きます。結果はどのレイヤーの `shader` にも渡せます。`shader={[ripple({ time }), rgbSplit({ amount: 6 })]}` のように配列を渡すと、複数のシェーダーを順に適用し、それぞれが前のシェーダーの結果にかかります。どのシェーダーも同じレイヤーの矩形を見ており、パディングは足し合わされます。シェーダーは色補正の props、`blur`・`shadow`・`glow` より先に適用され、レイヤーの矩形と `padding` の範囲にだけ書き込みます。ソースは `.wgsl` ファイルとしてインポートでき、エディタのハイライトが効くうえ、保存するとプレビューが再読み込みされます。WGSL では、独自のリソースをバインドすることや、エントリポイント、ワークグループ変数（`var<workgroup>`。コンピュートシェーダー専用です）、`celesta` で始まる名前（大文字・小文字を問いません。`Celesta_x` なども含み、`alias` や `override`、パラメータ名も対象です）を宣言することはできません。これらの検査を通ったシェーダーを GPU のシェーダーコンパイラが受け付けなかったときは、クラッシュせず、シェーダーの名前を示すエラーでそのフレームが失敗します。そのシェーダーはソースが変わるまで再びコンパイルされません。シェーダーはプレビューと書き出しで動き、ブラウザ版エディターでは使えません。

```tsx title="波打つタイトル"
import { defineShader } from '@celesta.studio/shader';

const ripple = defineShader({
  name: 'ripple',
  wgsl: `fn effect(input: EffectInput) -> vec4f {
    let center = mix(celesta.content.xy, celesta.content.zw, vec2f(0.5));
    let offset = input.position - center;
    let wave = sin(length(offset) * 0.06 - params.time * 6.0) * params.amplitude;
    let direction = offset / max(length(offset), 1e-4);
    return source_at(input.position - direction * wave);
  }`,
  params: { time: 'f32', amplitude: { type: 'f32', default: 6 } },
  padding: 8,
});

<Text style={{ fontSize: 120 }} shader={ripple({ time: frame / fps })}>
  Celesta
</Text>
```

## ブレンドモード

各レイヤーの `blendMode` で、CSS の `mix-blend-mode` と同様に下の描画との混ぜ方を変えます。`normal`（既定）、`multiply`、`screen`、`overlay`、`add`、`difference`、`darken`、`lighten`、`colorDodge`、`colorBurn`、`hardLight`、`softLight`、`exclusion`、`hue`、`saturation`、`color`、`luminosity` が使えます。計算は W3C Compositing and Blending の式どおりで、2 語の名前はキャメルケースで記述します（CSS の `color-dodge` ではなく `colorDodge`）。`Group` で `normal` 以外を選ぶと、先に子をまとめて描き、その結果を 1 レイヤーとして混ぜます。

```tsx title="明るい背景でも暗い背景でも読める HUD"
<Group blendMode="difference" opacity={0.8}>
  <Text x={48} y={48} style={{ fill: { type: 'solid', color: '#ffffff' } }}>
    REC 00:00:12
  </Text>
</Group>
```
