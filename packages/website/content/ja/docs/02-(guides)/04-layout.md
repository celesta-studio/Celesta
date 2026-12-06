レイヤーをキャンバスに配置し、グループにまとめて、シーンを構成します。ぼかし、色補正、ブレンドモードなどでレイヤーの見た目を変える方法は、[エフェクト](/ja/docs/effects/)で説明します。

## 座標とアンカー

キャンバスの原点は左上で、単位はピクセルです。レイヤーの `x` と `y` は**アンカー**を配置し、既定のアンカーは左上です。`anchorX` と `anchorY` を 0〜1 に設定して移動できます。`0.5` が中心、`1` が右端または下端です。回転（度）と拡縮もアンカーを中心に行います。

```tsx title="中央揃え・回転・拡縮"
<Rect x={960} y={540} anchorX={0.5} anchorY={0.5}
  width={400} height={400} cornerRadius={48}
  rotation={12} scale={0.8} opacity={0.9} fill="#a68bbf" />
```

`scaleX` と `scaleY` は各軸の `scale` を上書きします。`opacity` はグループを通じて乗算されます。`opacity` が 1 未満の `Group` は、CSS の `opacity` と同じく子をまとめて一枚のオフスクリーン画像として半透明にするため、重なった子どうしが透けて見えることはありません。

## スキューと 3D

すべてのレイヤーと `Group` は、CSS の transform と同じように、傾けたり奥行き方向に回転させたりできます。

| プロパティ | 意味 |
| --- | --- |
| `skewX`, `skewY` | 度単位のせん断で、CSS の `skew()` と同じです。`skewX` は縦の辺を、`skewY` は横の辺を斜めにします。 |
| `rotationX`, `rotationY` | 水平軸・垂直軸まわりの回転（度）で、CSS の `rotateX()`、`rotateY()` と同じです。`rotationY` が正だと右の辺が奥へ、`rotationX` が正だと上の辺が奥へ傾きます。 |
| `perspective` | そのレイヤー自身の 3D 回転に対する視点までの距離（ピクセル）で、CSS の `perspective()` と同じです。小さいほど遠近感が強くなります。指定しない場合（または正の値でない場合）は正射影になり、平行な辺は平行のままです。 |
| `originX`, `originY` | 拡縮・スキュー・各回転の中心点（`perspective` の消失点も兼ねます）。アンカー（`Group` では自身の原点）からの相対位置をピクセルで指定します。既定値は 0 です。レイヤー自体は移動しないため、変換がなければ `x` と `y` で指定した位置のままです。 |
| `backfaceVisibility` | `"visible"`（既定）または `"hidden"`。`"hidden"` は、背面が視点側を向いている間そのレイヤー（`Group` なら中身すべて）を描きません。 |

変換は、レイヤーに近い側から順に `scale`、スキュー、`rotation`、`rotationY`、`rotationX`、`perspective`、最後に `x` / `y` の順で適用されます。`rotation` や `scale` と同じく、すべてアンカーを中心に働きます。`Group` には大きさがないため、自身の原点を中心に回転します。`originX` と `originY` を指定すると、レイヤーを動かさずにこの中心を移せます。`perspective` の消失点もこの中心なので、レイヤーはキャンバスの中央ではなくこの点に向かって遠ざかります。

```tsx title="画面全体の Group をキャンバスの中央を軸に回す"
<Group originX={960} originY={540} rotationY={angle} perspective={2000}>
  {children}
</Group>
```

`perspective` を伴わないスキューや 3D 回転は、レイヤーの形を変えるだけなので、非一様な拡縮と同程度のコストで描けます。`perspective` と 3D 回転の両方を持つレイヤーは、専用のオフスクリーン画像に描いてから親へ投影します。描くのはキャンバスに映る部分だけで、画面上で最も拡大される部分に合わせた解像度で作るため、近くの文字やパスは鮮明なままで、遠い側は縮小時にフィルタリングされてちらつきません。このオフスクリーン画像の大きさは GPU の最大テクスチャサイズと、キャンバスの 4 倍のピクセル数（ブラウザ版エディターではさらに約 1,670 万ピクセル）までに制限されます。何画面分も縦に続くテキストのスクロールのように遠くまで続く平面は、単一の解像度では収まらないため、距離ごとの帯に分けて描かれ、各帯はその帯で最も手前の部分に合わせた解像度になります。手前の行は鮮明なまま、遠くの行には必要な分のピクセルだけが使われ、帯の継ぎ目は見えません。一枚のテクスチャに収まらない大きなテキストレイヤーは、映る部分だけが描かれます。ただし、非常に大きくてもほとんど奥行きのない平面や、中身が `shader` やスタイライズエフェクトを使う平面は、帯に分割されず単一の解像度で描かれるため、ぼやけることがあります。専用のオフスクリーン画像として描かれるため、この方法で描かれる `Group` は分離され、CSS と同じく、子の `blendMode` は子どうしの間でのみ混ざります。この描き方になるのは回転している間だけです。3D 回転がちょうど 0 のときは平面のままで分離されないため、`rotationY={frame * 4}` のように 0 から始まる回転では、2 フレーム目からブレンドする子の混ざり方が変わることがあります。最初から分離しておくには、`rotationY={1 + frame * 4}` のように小さな角度から始めてください。

子は CSS の `transform-style: flat` と同様に、親の平面に平坦化されます。回転した `Group` の子は奥行きで並べ替えられず、記述順に `Group` の平面上へ描かれます。表と裏のあるカードは、それぞれの面を別の `Group` にして、背面が向いている側を隠してください。レイヤーが裏を向いているかは、すべての親の回転を重ねて判断します。180 度回転した `Group` の中の面は、カードが裏返るまで隠れたままです。左右反転（`scaleX={-1}`）では裏向きになりません。ちょうど真横を向いたレイヤーは表向きとして扱われますが、何も描かれません。

```tsx title="裏返るカード"
<Group x={960} y={540} rotationY={frame * 4} perspective={1400}>
  <Group backfaceVisibility="hidden">
    <Rect x={-170} y={-235} width={340} height={470} cornerRadius={28} fill="#f4efe6" />
    <Text anchorX={0.5} anchorY={0.5}
      style={{ fontSize: 64, align: 'center', fill: { type: 'solid', color: '#1d3557' } }}>表</Text>
  </Group>
  <Group rotationY={180} backfaceVisibility="hidden">
    <Rect x={-170} y={-235} width={340} height={470} cornerRadius={28} fill="#1d3557" />
    <Text anchorX={0.5} anchorY={0.5}
      style={{ fontSize: 64, align: 'center', fill: { type: 'solid', color: '#ffffff' } }}>裏</Text>
  </Group>
</Group>
```

`perspective` と 3D 回転を持つレイヤー自身のエフェクト（`blur`、`shadow`、`glow`、色補正やスタイライズエフェクト）は、他の変換の後と同じく、投影のあとに出力ピクセル単位で適用されます。その内側のレイヤーのエフェクトの大きさも出力ピクセルで測るため、レイヤーが回転してもぼかしの大きさは変わりません。一方、内側のレイヤーのカスタム `shader` や組み込みフィルタは、そのレイヤー自身のオフスクリーン画像の上で動くため、ピクセルはそのオフスクリーン画像のピクセルとなり、遠い側では投影に合わせて縮みます。ぼかし・影・光彩の半径はどこでも 64 ピクセルが上限ですが、内側ではオフスクリーン画像のピクセルで数えるため、手前のようにオフスクリーン画像が出力より高精細な箇所では、大きなぼかしが他の場所より小さく見えます。ポインタの当たり判定は、投影後の形に従います。

CPU リファレンスレンダラはスキュー、`rotationX`、`rotationY` を描画せず、`rotation` と同じく、これらを使うシーンを拒否します。プレビュー、書き出し、ブラウザ版エディターでは描画されます。ブラウザ版エディターはそれぞれのオフスクリーン画像を Canvas 2D で小さな平面三角形に分割して描くため、キャンバスに広がる床のような大きな遠近レイヤーでも、1 フレームにかかるのは数十ミリ秒です。ただし、輪郭がプレビューや書き出しより最大で半ピクセルずれたり、遠い側がわずかにぼけたり鋭くなったりすることがあります。プレビューと書き出しでは GPU で投影します。カードの裏返し、傾いたカード、傾けたタイルの床は `examples/with-3d-transform.tsx` を参照してください。

## 図形

`Rect` は矩形を描き、任意の `cornerRadius`、`fill`、内側の `stroke` と `strokeWidth` を指定できます。色は `#RRGGBB` や `#RRGGBBAA` のような、アルファを付けられる 16 進文字列です。正方形の角丸を辺の半分にすると円になります。

## グループ化と配置

`Group` 自体はサイズを持ちません。子は `x` / `y` を基準に配置され、回転・拡縮・不透明度が全体に適用されます。レイアウトのヘルパーもこれを基礎にしています。

**レイアウトのヘルパー**

| API | 用途 |
| --- | --- |
| `Center` | 原点をキャンバスまたは親 `SafeArea` の中心に移動します。 |
| `SafeArea` | `padding`（数値、`{ top, right, bottom, left }`、またはプリセット `'vertical-social'`）で余白を取り、内側のヘルパーが見る領域を縮めます。 |
| `Stack` | 子を `spacing` ピクセル間隔で並べます。既定は `vertical`、`horizontal` も選べます。 |
| `Grid` | `columns` 列、`columnWidth` × `rowHeight` のセルに子を配置します。間隔も指定できます。 |
| `Fit` | `sourceWidth` × `sourceHeight` で設計した内容を、現在の領域に `contain` または `cover` で合わせます。 |
| `LayoutBounds` | 内側のヘルパーが見る領域を `width` × `height` にします。子を動かさず、何も描きません。 |

```tsx title="セーフマージン内の中央揃えリスト"
<SafeArea padding={96}>
  <Center>
    <Stack spacing={96} y={-96}>
      {['Write', 'Preview', 'Export'].map((step) => (
        <Text key={step} anchorX={0.5} anchorY={0.5}
          style={{ fontSize: 64, fill: { type: 'solid', color: '#332f3b' } }}>
          {step}
        </Text>
      ))}
    </Stack>
  </Center>
</SafeArea>
```

ヘルパーは子の原点を配置し、描画サイズは計測しません。配置点を中心にするには、子のアンカーを `0.5` にします。

## パネル

`@celesta.studio/components` の `Panel` は、`width` × `height` の枠に背景（`fill`）、枠線（`stroke`・`strokeWidth`。枠の内側に描きます）、角丸（`cornerRadius`）、背景が落とす影（`shadow`）をまとめて描きます。子は `padding`（数値または `{ top, right, bottom, left }`）の内側から配置され、内側の `Center`・`Fit`・`useLayoutBounds()` は余白を除いた領域を参照します。描く順序は影、背景、子、枠線で、内容が枠線を覆うことはありません。`clip` を付けると子を角丸の枠で切り取ります。`anchorX`・`anchorY` は `x`・`y` に置く点で、`rotation` と `scale` もこの点を中心にします。寸法・余白・角丸・枠線の太さは 0 以上の有限の数値でなければなりません。

```tsx title="説明カード"
<Panel x={120} y={600} width={720} height={320} padding={32}
  fill="#182030" stroke="#2C3A50" cornerRadius={20} clip
  shadow={{ color: "#00000099", blur: 32, offsetX: 0, offsetY: 16 }}>
  <Text maxWidth={656} style={{ fontSize: 40 }}>説明文</Text>
</Panel>
```

`@celesta.studio/components` の `Badge` は、文字を実際に計測した寸法の `Panel` に載せたラベルです。日本語・英数字・プロポーショナルフォントのどれでも背景が文字に合い、文字が変わればその場で背景も変わります。文字の `style`（または `fontFamily`・`fontSize`・`fontWeight`・`color` の省略形）、`Panel` の `fill`・`stroke`・`shadow`・アンカー、`padding`（既定は上下 8・左右 16）、`cornerRadius`（既定は 8。`"pill"` で両端が半円になります。チップ用の別コンポーネントはありません）を受け取ります。`leading` は文字の前に描く装飾（ドットなど）で、幅 `leadingWidth`・1 行分の高さの領域に配置され、文字との間は `gap` です。`maxWidth` を指定すると長い文字は折り返し、バッジは縦に伸びます。

```tsx title="チャプターラベルとドット付きのチップ"
<Badge x={120} y={80} fill="#204060" fontSize={28} color="#FFFFFF">第1章</Badge>
<Badge x={120} y={160} fill="#10121A" cornerRadius="pill" fontSize={22} color="#5BC0FF"
  leading={<Center><Rect anchorX={0.5} anchorY={0.5} width={8} height={8} cornerRadius={4} fill="#3D5BFF" /></Center>}
  leadingWidth={8} gap={12}>
  {"<Composition fps={30}>"}
</Badge>
```

## Shorts・TikTok・Reels 向けの縦型動画

キャンバスは 1080×1920 にします。プレーヤーは動画の上に自分の UI を重ねます。キャプション、チャンネル名、再生バーが下の約 20% を覆い、いいね・コメント・共有のボタンが右端に並びます。見出し、字幕、ロゴ、CTA（行動喚起）など読ませるものは `<SafeArea>` の内側に置き、背景、映像、装飾は端まで使います。プリセット `'vertical-social'` は、キャンバスの上 10%、右 18.5%、下 20%、左 1/15 を避けます（1080×1920 では上 192、右 200、下 384、左 72 px）。目安であり、各プラットフォームの仕様ではなく、UI の変更にも追従しません。より正確な値が分かるときは `{ top, right, bottom, left }` で指定します。

```tsx title="文字はプラットフォームのセーフエリア内、背景は端まで"
<Composition width={1080} height={1920} fps={30} durationInFrames={300}>
  <Image src="./bg.jpg" width={1080} height={1920} />
  <SafeArea padding="vertical-social">
    <Center>
      <Text anchorX={0.5} anchorY={0.5} maxWidth={760}
        style={{ fontSize: 96, align: 'center' }}>
        Readable copy
      </Text>
    </Center>
  </SafeArea>
  <DebugOverlay safeArea="vertical-social" />
</Composition>
```

確かめるには、`<DebugOverlay>` に同じセーフエリアを渡し、`--debug-guides` を付けて PNG フレームかコンタクトシートを書き出します（[書き出し](/ja/docs/export/)を参照）。UI が重なる範囲が網掛けされるので、文字が動いている間も含めて、すべて枠の内側に収まっているかを見ます。

## グループを切り抜く

`Group` に `clip` を指定すると、グループの座標系にある矩形 `{ x, y, width, height, cornerRadius }` の内側にだけ子を描きます。マスクによる表示、ワイプ、パネル内のスクロールに使えます。クリップはグループとともに移動・拡縮・回転し、境界はアンチエイリアスされます。入れ子のクリップは共通部分だけを表示します。

```tsx title="境界の裏からテキストをスライド"
<Group x={120} y={200} clip={{ width: 720, height: 96 }}>
  <Text y={96 * (1 - reveal)}
    style={{ fontSize: 88, fill: { type: 'solid', color: '#332f3b' } }}>
    Layer it.
  </Text>
</Group>
```

## グループをマスクする

`Group` に `mask` を指定すると、別に描いたもの（テキスト、パス、画像、サブツリー全体）がある場所にだけ子を表示します。マスクはグループの座標系に置かれ、それ自体は表示されません。`<Mask mode="luminance" invert>` で包むと、アルファの代わりに輝度（明るさ）で表示したり、マスクのない場所に表示したりできます。マスクしたグループは分離されるため、子のブレンドモードは子どうしでだけ混ざり、ぼかし・影・光彩は切り抜いた形に付きます。マスクはプレビュー、書き出し、ブラウザ版エディターで同じように描かれます。

```tsx title="文字の中のストライプ"
<Group mask={
  <Text x={960} y={540} anchorX={0.5} anchorY={0.5}
    style={{ fontSize: 360, fontWeight: 900 }}>
    CELESTA
  </Text>
}>
  <Stripes />
</Group>
```
