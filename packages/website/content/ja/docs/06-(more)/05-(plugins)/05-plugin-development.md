この章では、プラグインを自分で作るときの出発点になるサンプル、マニフェストの書き方、依存関係の宣言を説明します。プラグインのインストールと使い方は、[コンテンツプラグイン](/ja/docs/plugins/)をご覧ください。

## サンプル

リポジトリの `examples/plugins` に、出発点になるプラグインが 3 つあります。

| プラグイン | 内容 |
| --- | --- |
| `flag` | プラグインのプログラムが描くレイヤー。画像を旗のようになびかせ、Celesta がテクスチャ付きメッシュとして描きます。 |
| `turntable` | プラグインのプログラムが 3D で描くレイヤー。ターンテーブル上で回転する市松模様の立方体に、ライトとプラグイン独自の WGSL マテリアルによるトゥーン調の陰影とアウトラインを付け、半透明の板や切り抜いた葉とともに Celesta が奥行きのあるシーンとして描きます。 |
| `beep-voice` | コンポーネントだけのプラグイン。音声合成エンジンの代わりにゲーム風のビープ音で `planDialogue()` の台詞を読み上げ、口パクも付ける音声チャンネルです。 |

```sh
pnpm install && pnpm run build:runtime       # 最初に一度、リポジトリのルートで
node scripts/plugins/build.mts examples/plugins/flag examples/plugins/turntable examples/plugins/beep-voice
node scripts/plugins/build.mts plugins/ffmpeg plugins/ffmpeg-x264   # MP4 を書き出すメディアプラグイン
cargo run -p celesta-exporter -- --react examples/plugins/flag/demo.tsx flag.mp4 --plugin-dir examples/plugins/dist --plugin-dir plugins/dist
cargo run -p celesta-exporter -- --react examples/plugins/turntable/demo.tsx turntable.mp4 --plugin-dir examples/plugins/dist --plugin-dir plugins/dist
```

2 つ目の `--plugin-dir` で、エクスポーターにメディアプラグインを渡します。メディアプラグインのビルドには FFmpeg の開発ライブラリが必要です（[ソースからのビルド](/ja/docs/build-from-source/)をご覧ください）。

プラグインは、独自のリポジトリに置くこともできます。プログラムは、ビルド対象の Celesta と同じバージョンの、crates.io の `celesta-plugin` クレートに依存します（Celesta 0.12 なら `celesta-plugin = "0.12"`）。このクレートは Celesta 本体を何もリンクしません。ビルドには npm パッケージ `@celesta.studio/plugin-build` を使い、Celesta のリポジトリのクローンはいりません。モジュールがインポートする `@celesta.studio/*` パッケージも npm にあります。[Celesta のリポジトリの外でプラグインをビルドする](#celesta-のリポジトリの外でプラグインをビルドする)を参照してください。

## プラグインの構成とマニフェスト

プラグインは最大 2 つの部分から構成されます（プログラム部分は言語を問いません）。これに[フック](#フック)を加えることもできます。

- **コンポーネント**（マニフェストの `module` と `types`）：ES モジュールとその型定義です。Celesta はモジュールをエントリにバンドルし、その中の `react` と `@celesta.studio/*` のインポートはアプリ自身のものを使います。プログラムが描くレイヤーは、`@celesta.studio/react` の `<PluginLayer>` で置きます。`plugin` はプラグインの `id`、`assets` はプログラムが名前で読むファイル、`data` はフレームとともに渡す JSON、`time` は描く時刻（省略時は親シーケンスの時刻）です。ほかの props は、ほかのレイヤーと同じくレイヤーを配置します。音声合成チャンネルはこれだけで作れます。`@celesta-plugin/voicevox` と同じく `prepare()` の中で動き、`audio` と `lipSync` を付けた台詞を返します。
- **プログラム**（`executable`、プラットフォームごと）：標準入力でリクエストを読み、標準出力で答えます。レイヤーについては、指定された時刻の 2D のテクスチャ付き三角形メッシュとその色・マスク・合成方法か、3D のシーンを返し、Celesta が描きます。メッシュは、下のキャンバスと 20 種類の描画モード（レイヤーの `blendMode` と同じもの、加えて add glow・linear burn・linear light）で混ぜられ、それぞれ下にあるものの上に重ねる（over）、下にあるところだけに描く（atop）、下から抜く（out）、conjoint・disjoint で重ねる、のいずれかで描けます。メッシュはグループ（8 段まで入れ子にできます）にまとめられ、グループは専用のキャンバスに描かれてから、グループ自身の不透明度・色・マスク・描画モードでひとまとまりとして合成されます。テクスチャは、端のテクセルを繰り返す代わりに、端より外を透明として読ませることもできます。マスクはメッシュを順に並べたもので、それぞれがマスクに足すか、マスクから抜きます。そのアルファがしきい値を超えるところだけを使うこともできます。これらを使うプラグインは、それを導入した Celesta のリリースから始まる `celesta` の範囲を宣言してください（ビルドスクリプトは、ビルドに使った Celesta から範囲を書き込みます）。古い Celesta はエラーを出さずにメッシュを誤って描いてしまいます。シーンは、スキニングとモーフィングをする三角形のジオメトリーにマテリアルを付けたもので、プログラムが置いたカメラから見て描かれます。Celesta はシーンを奥行きとアンチエイリアス付きで描き、不透明・切り抜き・半透明のマテリアルを扱います。マテリアルは Celesta のライティングなし（unlit）のマテリアルか、プログラムが持ち込むマテリアルです。持ち込むマテリアルは Celesta のマテリアルインターフェースに沿って WGSL で書き、プログラムが送る平行光源と環境光で陰影を付けたり、アウトラインを足したりできます。Celesta はこの WGSL をコンパイルする前に検査します。独自のリソースをバインドすることはできず、エントリポイント、ワークグループ変数（`var<workgroup>`。コンピュートシェーダー専用です）、パイプラインで値を上書きする定数（`override`）、WGSL があらかじめ宣言している名前（`clamp` や `vec4f` など）、および `celesta` で始まる名前（大文字・小文字を問いません）を宣言することもできません。フレームごとに、モデルのマテリアルアニメーションのようにマテリアルのパラメータを変えることもできます。そのフレームのレイヤーのキャンバスの大きさを、モデルのものの代わりに指定することもできます（各辺 1〜16384 ピクセル）。これで、コンポーネントは欲しい解像度をレイヤーのデータで渡せます。テクスチャは、メッシュ用でもシーン用でも、各辺 1〜8192 ピクセル（GPU の上限）です。Celesta は画像ファイルをデコードする前にサイズを確認し、上限を超えるテクスチャや空のテクスチャはレイヤーのエラーとして拒否します。画像ファイルは絶対パスで渡します。プラグインのプログラムはプラグイン自身のフォルダで動作しますが、Celesta は Celesta 側の作業フォルダからファイルを開くため、相対パスはそのテクスチャ名を示して拒否します。モデルの頂点データの数値（位置・法線・テクスチャ座標・接線・ジョイントのウェイトと、モーフターゲットのオフセット）はすべて有限でなければなりません。NaN や無限大を含むモデルは、Celesta が開くときに拒否します。メッセージは `geometry 0's normals are not finite at vertex 12` のように、ジオメトリー（またはメッシュ）・ストリーム・頂点を示します。フレームはモデル・時刻・レイヤーのデータだけで決まるようにしてください。Celesta は、描き直しや書き出しのときなどに、同じフレームをもう一度求めることがあります。Celesta が各応答を待つ時間には上限があります。プログラムの起動とフレームは 30 秒、モデルを開くのは 2 分、閉じるのは 5 秒です。どのレイヤーも 300 回続けて描かなかったモデル（60 fps の再生や書き出しで約 5 秒）は Celesta が閉じ、後でレイヤーが描くときにまた開きます。時間内に応答しないプログラムは止められ、標準エラー出力に最後に書いた行とともに報告されます。次に必要になったときにもう一度起動されます。書き出しを中止すると、その書き出しが動かしているプログラムはフレームの途中でもすぐに止められます。**File → Reload Plugins** を選んだり別のファイルを開いたりすると、プレビューが動かしていたプログラムも止められます。モデルを開いたときには、モデルの利用条件のようなお知らせも返せます。お知らせは、[コンポーネントを使う](/ja/docs/plugins/#コンポーネントを使う)で説明したように表示されます。Rust なら `celesta-plugin` クレートを使えます。その `serve` は、Windows・macOS・Linux で標準出力を応答だけに使います。プログラムや、プログラムが読み込むライブラリがほかに標準出力へ書いたものは、標準エラー出力に出ます。プロトコル自体はシンプルな長さプレフィックス付き JSON です。

- **3D 空間を共有するシーン**：コンポジションは、複数のプラグインのシーンを 1 つの `<Scene3D>` の中に置けます。Celesta はそれらを、空間のカメラとライトでまとめて描きます。このときシーンのレイヤーは空間の**メンバー**になり、フレームのリクエストに `space` が付きます。`space` には、空間のキャンバスと、その時点で決まっているカメラとライトが、メンバー自身の座標で入ります（Rust では `ContentProvider::frame` が `Option<&SpaceInputs>` として受け取ります。単体で描かれるレイヤーには付きません）。シーンのフレームの `camera` と `lights` は省略できます。単体で描かれるシーンにはカメラが必要で、ライトがなければ何にも照らされません。空間の中では、どちらも空間への**提供**になります。空間がメンバーのカメラやライトを使うのは、空間自身に指定がなく、かつメンバーのコンポーネントが提供を宣言している場合（`<PluginLayer>` の `offers={['camera']}`）だけです。コンポーネントは、ユーザーがそのカメラやライトを指定したときだけ提供を宣言し、プログラムには `data` で「フレームに含める」と伝えてください。宣言した提供が採用されたのにフレームに含まれていないと、エラーになります。`space` を読まないプログラムもメンバーとして動きます。フレームの内容にかかわらず、Celesta は空間のカメラで描きます。メンバーの配置は、コンポーネントが `position`・`rotation`・`scale` を `<PluginLayer>` に渡して指定します。配置は Celesta が適用し、プログラムには伝えません。マテリアルでは、フレームの時刻は `frame.time` ではなく `draw.time` です（メンバーごとに時刻が異なるためです）。サンプルの `turntable` がこの一連の実装例です。

- **影とブレンドの色空間**：シーンのマテリアルは `castShadow` と `receiveShadow` を指定できます（どちらも既定はオフ）。フレームにメインライトのシャドウマップがあるとき、Celesta は `castShadow` のマテリアルのドローをライト側から見てマップに描きます。マップに描く頂点の位置は、スキニングとモーフを反映したものです。`material_vertex` で頂点を動かすマテリアルでも、その移動はマップには反映されません。また、カットアウトのマテリアルはポリゴン全体の形で影を落とします。マテリアルの WGSL からはマップを読めます。`shadow_visibility(position)` は、ワールド空間の点にメインライトが届いていれば 1、ほかのドローが光を遮っていれば 0 を返します。`shadow_depths(position)` は、その点のライトからの深度と、マップがその位置に持つ深度を返します（独自の影の計算式に使えます）。`shadow_exists()` は、そのドローが読めるマップの有無を返します。マップがなければ、すべての点に光が届いているものとして扱われます。`receiveShadow` を指定していないマテリアルには、シェーダーが何を呼んでもマップはありません。マップの横に外れた点と、マップの手前側（ライト寄り）の点には光が届いているものとして扱われます。マップの奥側を越えた点は、マップにあるものの影に入ります。`<Scene3D>` の中では、空間の `shadows` がマップを有効にします。投影は、空間の指定、メンバーの提供（`offers={['shadow']}` を宣言し、フレームの `shadow` にライトのクリップ空間への行列とサイズを入れます）、Celesta が求める範囲、の順で決まります。Celesta は、影を落とすマテリアルの見えているドローを持つメンバーに合わせて範囲を求めます。そのために、フレームは `bounds` を返せます（有限の値で、各軸の最小が最大を超えないこと）。影を受けるだけのものは範囲を広げません。単体のシーンは、フレームが `shadow` を返したときだけマップを持ちます。シーンのモデルは `colorOutput` も指定できます。`linear`（既定）か、マテリアルが sRGB エンコード済みの値で陰影を計算して返す場合の `encoded` です（ガンマ空間のまま計算するレンダラーに合わせたモデル向けです）。`encoded` のモデルでは、`srgb` のテクスチャはデコードせずに読まれます。単体のシーンはモデルの値のままブレンドされ、空間では `blendSpace` の指定か、メンバーが一致している値でブレンドされます。両者が異なる場合は Celesta がマテリアルの結果を変換するので、プラグインが用意するシェーダーは 1 つで済みます。

- **カスタム頂点属性**：シーンのジオメトリは、頂点ごとに 4 つの数値を持つ `attributes` ストリームを 6 本まで持てます。値の意味は Celesta が決めません。2 組目のテクスチャ座標、頂点カラー、頂点ごとのアウトライン幅などに使えます。シェーダーは読む本数を指定し（シェーダーの `attributes`）、WGSL ではストリーム `k` を、頂点フック（アウトラインのものも含む）では `vertex.attributes[k]`、フラグメントでは補間された `fragment.attributes[k]` として読みます。指定した本数より後ろの要素は 0 です。そのシェーダーで描くジオメトリには、指定した本数以上のストリームが必要です。同じジオメトリを、より少ない本数を読むシェーダーや、まったく読まないシェーダーで描くこともできます。

- **UV と属性のモーフターゲット**：モーフターゲットは、位置と法線の差分に加えて、テクスチャ座標の差分（`uvs`）と、ジオメトリの属性ストリームの差分（`attributes`。要素 `k` がストリーム `k`）を、頂点ごとに持てます。ターゲットが動かさないものは空のままにします。送信・保持されるのは、動かす分だけです。フレームのモーフウェイトは、位置と同じようにこれらもブレンドします。マテリアルの WGSL を変えなくても、動いたあとの `uv` と `attributes` が読めます。

- **頂点で計算する値**：シーンのマテリアルは `fn material_varyings(vertex: Vertex) -> array<vec4f, 4>` を定義できます。Celesta はこれを頂点ごとに呼び（渡される頂点は `material_vertex` と同じで、オフセットの適用前です）、返された 4 つのベクトルを三角形の上で補間します。マテリアルのフラグメント関数は、サーフェスとアウトラインのどちらでも、これを `fragment.varyings[k]` として読めます。値はそのまま補間されるので、方向ベクトルは短くなって届き、正規化し直されません。頂点でシェーディングするレンダラーを前提にしたフォーマットのためのものです。法線から作るテクスチャ座標やハイライトは、頂点で計算して補間した結果と、ピクセルごとに計算した結果とで一致しません。この関数を定義しないマテリアルではすべて 0 になり、コストも増えません。ほかの頂点関数と同じく、テクスチャのサンプリングには `textureSampleLevel` だけを使えます。

- **デフォーマー**：Celesta は、4 つのジョイントの行列をブレンドして頂点をスキニングします。これと異なる方式（球面ブレンドスキニングやデュアルクォータニオンスキニングなど）でスキニングするフォーマットのモデルは、`deformers` を持てます。デフォーマーは WGSL で、それを指定したジオメトリ（ジオメトリの `deformer`）の、モーフ適用後の各頂点をスキニング後の位置へ移します。`fn deform(vertex: DeformVertex) -> Deformed` を定義してください。`DeformVertex` には、ジオメトリ自身の空間でのモーフ適用後の `position`・`normal`・`tangent`、頂点の `joints` と `weights`、そして `streams` が入っています。`streams` は、ジオメトリがデフォーマー用に持つ、頂点ごとに 4 つの数値のストリームです（`deformerStreams`、最大 4 本。デフォーマーは読む本数を指定し、ジオメトリはちょうどその本数を持ちます）。`joint_matrix(joint)` はそのフレームのジョイントの行列を返します（スキンのないドローでは単位行列。スキンの最後のジョイントより後ろを指定すると、最後のジョイントの行列になります）。`linear_blend(vertex)` は Celesta 自身のブレンドで、フォールバックに使えます（ウェイトの合計が 1 でない場合は、組み込みのブレンドが投影で割るのと同じように、その分を割って戻します。ウェイトがすべて 0 の頂点は、組み込みのブレンドでは描かれませんが、こちらではジオメトリの空間の原点に置かれます）。戻り値はスキニング後の `position`・`normal`・`tangent` で、後ろの 2 つは Celesta が正規化し直します。デフォーマーはリソースをバインドできず、エントリーポイントも宣言できません。読めるのは渡された頂点とこの 2 つの関数だけで、Celesta 自身のバッファは使えません。マテリアルと同じく実行前に検証され、エラーにはデフォーマーと行番号が示されます。1 つのモデルにつき最大 8 個です。シャドウマップとアウトラインも、変形後の頂点で描かれます。カスタム頂点属性、これらのモーフターゲット、デフォーマーを使うプラグインは、マニフェストの `celesta` に、これらに対応したバージョンの範囲を指定してください。古い Celesta は知らないフィールドを無視するため、エラーを出さないままモデルを誤って描きます。
  ```wgsl
  // Blends the joints' rotations as dual quaternions would need more code;
  // this one only shows the shape: the built-in blend, moved by stream 0.
  fn deform(vertex: DeformVertex) -> Deformed {
      var deformed = linear_blend(vertex);
      deformed.position += vertex.streams[0].xyz * vertex.weights.x;
      return deformed;
  }
  ```

マニフェストのパス（`module`、`types`、`hooks`、`ambientTypes`、各 `executable`）はプラグインのフォルダからの相対パスで、フォルダの外を指すことはできません。区切りは `/` で書いてください。`\` もどのプラットフォームでも区切りとして読むので、`js\index.js` は Windows・macOS・Linux のどれでも同じファイルを指します。

macOS では、すべてのプログラムとライブラリに、少なくともアドホック署名が必要です。`cargo build` など Mac 上でリンクしたプログラムには最初からアドホック署名が付いていて、ビルドしたフォルダからそのまま動きます。`install_name_tool`、`dylibbundler`、`strip` のようにリンク後にバイナリを書き換えると署名が壊れ、プログラムの起動時に macOS が止めます。書き換えたファイルを内側のライブラリから順に署名し直し、プログラムを確認してください。

```sh
codesign --force --sign - path/to/Frameworks/libfoo.dylib
codesign --force --sign - path/to/program
codesign --verify --strict path/to/program
```

`codesign` は macOS に入っています。ほかの OS でクロスコンパイルしたプログラムには署名がないことがあります。その場合は `rcodesign` でアドホック署名できます。ユーザーがブラウザでダウンロードするプラグインには、アドホック署名では足りません（[macOS でダウンロードしたプラグイン](/ja/docs/plugins/#macos-でダウンロードしたプラグイン)をご覧ください）。ダウンロード後に追加の手順なしで動くプラグインを配布するには、Developer ID で署名して公証してください。macOS では、モジュールで Node.js のネイティブアドオン（`.node` ファイル）を使えません。Celesta の macOS リリースに同梱の Node.js は、署名のないライブラリ、アドホック署名のライブラリ、ほかの開発者が署名したライブラリを読み込まないためです。JavaScript だけのモジュールはどのプラットフォームでも動きます。

デスクトップアプリの Add メニューにコンポーネントを出すには、マニフェストの `components` に書きます。

```json
"components": [
  { "name": "Flag", "label": "Flag", "src": "image", "props": { "amplitude": 0.06 } }
]
```

`name` はモジュールがエクスポートするコンポーネント名で、英大文字で始まり、英字・数字・`_` が続きます。`label` はメニューに表示する名前です（省略すると `name`）。`src`（`"image"` または `"video"`）があると Image と同じように追加され、アプリはファイルを尋ねて `src`・`x`・`y`・`width` を書きます。`"src": "model"` は、3D モデルのようにプラグインが自分で読むファイルのためのものです。受け取るファイルの種類を `extensions` に（英小文字と数字、ドットなし、重複なし。`["glb"]` など）、レイヤーの幅÷高さを `aspect` に（1/16384〜16384。省略できません）書くと、アプリはその縦横比で枠を描きます。アプリはその種類のファイルだけを受け付け、Image と同じく `src`・`x`・`y`・`width` を書きます。`height` は書かないので、コンポーネント自身の既定の縦横比を `aspect` と同じにしてください。違うと、描いた枠とレイヤーが一致しません。`src` がなければ四角形として描かれ、`x`・`y`・`width`・`height` を書きます。`props` には、それらのあとに続けて挿入する追加の props を指定します。名前には英字・数字・`_` を使い、値は文字列・数値・真偽値のいずれかにします。ただし、配置時にアプリが自動挿入する props と同じ名前は使えません。`components` を持つマニフェストには `module` も必要です。

マニフェストには必ず `celesta` を書き、プラグインが動く Celesta のバージョンを `">=0.10.0, <0.11.0"` のような Cargo のバージョン範囲で示します。この範囲は、プログラムがプロトコルの上に頼る機能（`protocol` はメッセージの形式だけを表します。コンテンツプラグインは `1` で、3D シーンのような機能が加わっても `1` のままです。[メディアプラグイン](/ja/docs/media-plugins/)は `2` です）と、モジュールが使う `react` や `@celesta.studio/*` の API の両方を表します。これらの API は Celesta と同じバージョンで同梱されます。Celesta のプレリリースも、リリースと同じくバージョンの順序で範囲に入るかが決まります。`">=0.11.0, <1.0"` は `0.12.0-beta.1` を含みますが、`0.12.0-beta.1` は `0.12.0` より前なので、`">=0.12.0, <1.0"` は含みません。そのベータですでに動くプラグインは `">=0.12.0-beta.1, <1.0"` と書きます。上限は、そこに書いたバージョンのプレリリースも除きます。`<1.0` も `<1.0.0` も `1.0.0-alpha.1` を含みません。（プロジェクトがプラグインに指定するバージョンの要件はこれと違い、プレリリースは名前を挙げたときだけ一致します。）リポジトリの `scripts/plugins/build.mts` は、ビルドに使った Celesta から、その次のマイナーリリース（1.0 より前）またはメジャーリリースの手前までの範囲を自動で書きます。`celesta-plugin-build` でビルドするプラグインは、範囲を `plugin.json` に書き、ビルドがそれを確認します（[Celesta のリポジトリの外でプラグインをビルドする](#celesta-のリポジトリの外でプラグインをビルドする)を参照）。

マニフェストには `license` を書けます。プラグインを配布するときのライセンスを [SPDX ライセンス式](https://spdx.github.io/spdx-spec/v3.0.1/annexes/spdx-license-expressions/)で示します。`"MIT"`、利用者が選べるときは `"MIT OR Apache-2.0"`、複数が同時に適用されるときは `"(MIT OR Apache-2.0) AND LGPL-2.1-or-later"` のように書きます。ソースだけでなく、同梱物を含めた配布物全体のライセンスを書いてください。プロプライエタリなライセンスなど、[SPDX のライセンス一覧](https://spdx.org/licenses/)にないものは、`LicenseRef-` で始まる独自の識別子を書き、それが何を指すかを `licenseRefs` に書きます。

```json
{
  "license": "GPL-3.0-only OR LicenseRef-Acme-Commercial",
  "licenseRefs": {
    "LicenseRef-Acme-Commercial": { "name": "Acme Commercial License", "url": "https://acme.example/license" }
  }
}
```

式に書いた `LicenseRef-` の識別子には、それぞれ `name` を持つ項目が必要です。`url` は省略でき、`https://` で始めます。Celesta 本体はこれらの項目を読みません。レジストリはバージョンの公開時に検査し、読めないものは拒否します。`AND`・`OR`・`WITH` は大文字で、空白は 1 つずつにし、識別子は SPDX の一覧と同じつづりで、現行のものを使ってください（非推奨の `GPL-2.0` ではなく `GPL-2.0-only` か `GPL-2.0-or-later`）。レジストリのサイトと `celesta plugin info` がライセンスを表示し、宣言のないバージョンは未宣言と表示されます。リポジトリのプラグインでは、`plugin.json` に同じ 2 つのキーを書くと `scripts/plugins/build.mts` がマニフェストへコピーします（`licenses` キーは別のもので、プラグインの `licenses/` フォルダへコピーするライセンスファイルの一覧です）。

プラグインの `id` には英小文字・数字・`-`・`_`・`.` を使い、先頭は英小文字か数字にします。`builtin` は Celesta に組み込みのもののために予約されています。マニフェストで指定するファイルはすべて、プラグインのフォルダ内を指す相対パスにします。`..` を含むパスや、フォルダの外へ向かうリンクは使えません。これに反するプラグイン、`celesta` の範囲がないか動いている Celesta を含まないプラグイン、`protocol` が役割のものと違うプラグイン、コンテンツとメディアの両方の役割を持つプラグイン、上の決まりに反するコンポーネントを持つプラグインは、理由を示したうえで読み飛ばされます。

プラグインは、それを使うエージェントのために Agent Skills を同梱できます。リポジトリのプラグインでは、`plugin.json` にフォルダを列挙します。

```json
"skills": ["skills/acme-charts"]
```

各フォルダは `plugin.json` からの相対パスで、`SKILL.md` を置きます。`SKILL.md` は、`name` と `description` を書いたフロントマターで始めます。どちらも 1 行で書き、`>-` や `|` のブロックは使えません。`name` は半角小文字の英字・数字・`-` で 64 文字以内にし、フォルダ名と同じにします。ファーストパーティのプラグインは `celesta-<id>` を使います。フォルダ内のほかのファイル（`references/*.md` など）も一緒にコピーされます。`scripts/plugins/build.mts` はこれらを検査し、シンボリックリンクやプラグインの外に出るフォルダを拒否して、ビルド結果の `skills/<name>/` にフォルダを書き出し、`celesta-plugin.json` に `"skills": ["skills/<name>", …]` を書きます。手で書くマニフェストでも同じ形で列挙できます。マニフェストに列挙したスキルのフォルダが見つからないか、プラグインのフォルダの外に出ているときは、Celesta はそのスキルだけを理由つきでスキップし、プラグイン自体はスキップしません。`"skills": "skills/acme-charts"` のように `skills` がリストでないときも同じように知らせ、そのプラグインのスキルはないものとして扱います。`SKILL.md` がシンボリックリンクのスキルは、同期も MCP サーバからの提供もせず、同期がその理由を知らせます。プロジェクトへの届き方は[エージェントスキル](/ja/docs/plugin-registry/#エージェントスキル)を参照してください。

両方の部分の作り方はサンプルの README で説明しています。マニフェストとプロトコルはリポジトリの `docs/handoff/2026-11-01-plugin-system.md` で、その後の変更（`components` など）は `docs/handoff/2026-11-02-plugin-*.md` で、3D のシーンとお知らせは `docs/handoff/2026-11-03-plugin-scene-content.md` で、プラグインが持ち込むマテリアル（WGSL）・ライト・描画順・アウトラインは `docs/handoff/2026-11-03-plugin-scene-materials.md` で、VRM プラグインとモデルファイルを受け取るコンポーネントは `docs/handoff/2026-11-03-plugin-vrm.md` で説明しています。

## フック

Celesta はエントリを動かす前に、エントリと、そこからインポートされる npm パッケージやプラグインのモジュールを、[esbuild](https://esbuild.github.io/) で 1 つの ES モジュールにバンドルします。プラグインのフックは、このバンドルに関われます。フックを使うと、エントリからプラグイン独自のファイル形式や、プラグインが生成する仮想モジュールをインポートできます。ローダー、`define`、バナー、独自の esbuild プラグインを足すこともできます。[`palette` サンプル](https://github.com/celesta-studio/Celesta/blob/main/examples/plugins/palette/)では、エントリで `import colors from './brand.palette'` と書けます。

リポジトリで作るプラグインでは、`plugin.json` でフックのモジュールを指定します。

```json
{ "id": "palette", "version": "0.1.0", "hooks": "js/hooks.ts", "ambientTypes": "types/ambient.d.ts" }
```

このモジュールのデフォルトエクスポートは、`@celesta.studio/plugin-kit` の `definePlugin` で作るフックのオブジェクトです。`@celesta.studio/plugin-kit` は Celesta と同じバージョンで npm に公開しています。エディタで型を使うには、ビルドの対象にする Celesta のバージョンを指定して入れてください。たとえば Celesta 0.12 なら `npm install --save-dev @celesta.studio/plugin-kit@~0.12.0` です（プレリリースは `next` タグにあります）。peer dependency の `esbuild`（型のためだけに使います）は、npm が指定の範囲で入れます。`esbuild` を範囲なしで自分で入れると、範囲外の新しい版が入り、以後のインストールが失敗することがあります。`bundler` フックは、Celesta がこれからバンドルに使う esbuild のオプションを受け取り、使うオプションを返します。

```ts
import { definePlugin } from '@celesta.studio/plugin-kit';
import type { EsbuildPlugin } from '@celesta.studio/plugin-kit';

const palettes: EsbuildPlugin = {
  name: 'palette',
  setup(build) {
    build.onLoad({ filter: /\.palette$/ }, async (args) => ({ contents: '…', loader: 'js' }));
  },
};

export default definePlugin({
  bundler: (options, context) => ({ ...options, plugins: [...(options.plugins ?? []), palettes] }),
});
```

`context` には、エントリのパス（`entry`）、プロジェクトのフォルダ（`projectRoot`）、プラグイン自身のフォルダ（`pluginDirectory`）、エディタのプレビュー用のバンドルかどうか（`sourceLocations`）、Celesta の `esbuild` が入っています。esbuild の API が必要なフックは、esbuild に依存しなくても、この `esbuild` で同じバージョンを使えます。フックは非同期でもかまいません。フックだけを持つプラグインも作れます。`scripts/plugins/build.mts` は、フックのモジュールを Celesta の型で検査し、Node の組み込みモジュール以外のインポートをすべて含めて `js/hooks.mjs` にビルドします。CommonJS の依存には Node の `require` と、`js/hooks.mjs` 自身の `__filename` と `__dirname` を渡します。そのため、自分のソースの隣にあるファイルを読む依存は、そのファイルを見つけられません。この Celesta が知らない名前のフックは、警告を出して無視します。

- **どのプラグインのフックが動くか**：エントリのプロジェクトが宣言したプラグインのフックだけが動きます。宣言とは、`celesta.config.json` の `plugins.dependencies` に書くか、`plugins.paths` のフォルダに置くことです。宣言したプラグインが依存するプラグインのフックも動きます。プロジェクトに属さないエントリでは、どのフックも動きません。ユーザーのプラグインフォルダに入れただけのプラグインは、それを宣言していないプロジェクトには影響しません。承認待ちのプラグインのフックは動かず、そのせいでバンドルに失敗したときは、エラーがそのプラグインを示します。
- **順番**：プラグインが依存するプラグインを先に、それ以外は id の順に呼びます。各フックは前のフックが返したオプションを受け取るので、そのうち何を残すかを自分で決められます。
- **変えてはいけないオプション**：Celesta が必要とするオプションです。`entryPoints`、`bundle`、`write`、`format`、`platform`、`absWorkingDir`、`outfile`、`outdir`、`splitting`、`packages`、`sourcemap`、`sourceRoot`、`sourcesContent`、`jsx`、`jsxDev`、`jsxImportSource`、`jsxFactory`、`jsxFragment`、`tsconfig`、`tsconfigRaw`、`inject`、それに `define` の `import.meta.dirname` と `import.meta.filename` がこれに当たります。フックがこれらを変えるか、フックが足した esbuild プラグインが `setup` の中で変えると、そのプラグインの id を示してバンドルは失敗します。Celesta 自身の esbuild プラグインはフックが足したものより先に動くので、`react` と `@celesta.studio/*` は必ず Celesta のものを指します。
- **バンドルに含められるもの**：Celesta はバンドルを一時フォルダから読み込むので、バンドルに含められるのはインライン化できるものだけです。`file` と `copy` のローダーと `packages: 'external'` は使えません。`external` に指定できるのは、Node の組み込みモジュール、`file:` URL、絶対パスです。ただし Windows では絶対パスは使えず、`file:` URL で指定します。独自形式のデータは `text`、`json`、`binary`、`base64` のローダーで読み込むか、`onLoad` が返すコードにします。
- **アプリでの編集**：バンドルが読んだファイル（プラグイン独自の形式を含む）や、フックが足した esbuild プラグインが `watchFiles` や `watchDirs` に挙げたファイルが変わると、プレビューを読み込み直します。フックの esbuild プラグインが `onLoad` で中身を返したプロジェクトのファイルについては、アプリは JSX の位置を使いません。そのファイルに書かれたレイヤーを選ぶと、ほかのファイルに書かれたいちばん近い要素（たいていはエントリでそのコンポーネントを使っている箇所）が選ばれます。
- **速さ**：プレビューは変更のたびにバンドルし直すので、フックもそのたびに動きます。あるプラグインのフックと、それが足した esbuild プラグインのコールバックに合わせて 250 ms 以上かかると、Celesta は標準エラー出力にそう書きます。
- **esbuild のバージョン**：`bundler` フックは、Celesta に同梱の esbuild のオプションとプラグイン API をそのまま扱います。Celesta が esbuild のマイナーバージョンを上げるのは Celesta 自身のマイナーリリースのときだけなので、プラグインの `celesta` の範囲が、使われる esbuild のバージョンも決めます。どのバージョンかは `context.esbuild.version` でわかります。

`ambientTypes` には、フックでインポートできるようになるものの型定義（`declare module '*.palette'` など）を指定します。プラグインのフォルダの下にある専用のフォルダに置いた `.d.ts` ファイルでなければなりません。ビルドはこれを検査し、そのフォルダの `.d.ts` ファイルを `types/` にコピーします。Celesta は、このプラグインを宣言したすべてのプロジェクトの TypeScript サポート（`.celesta/`）にこれを入れます。そのため、エントリがプラグインのモジュールをインポートしているかどうかにかかわらず、プロジェクトのインポートに型が付きます。

## メディアプラグインのマニフェスト

メディアプラグインのマニフェストには `"roles": ["media"]` と `"protocol": 2` があり、プラグインが持つコンポーネントを `media` の下に並べます。どれにも `id` と表示する名前の `name` を書きます。

- `decoders` はファイルを読みます。読めるファイルの種類を `extensions`（ドットなし）に書きます。
- `videoEncoders` と `audioEncoders` は映像と音声を圧縮します。書き出すコーデックを `codecs` に、WebCodecs のコーデック文字列の最初のドットより前の部分（H.264 は `avc1`、AAC は `mp4a`）で書きます。映像エンコーダーは、受け取るピクセル形式を `inputFormats` に書けます。
- `muxers` はファイルを書きます。書けるファイルの `extensions`、受け付けるコーデックを `video` と `audio`（`audio` のないマルチプレクサーは音声を書きません）、既定で書くコーデックを `defaultVideo` と `defaultAudio` に書きます。先頭より前に置いた音声を隠せるなら `"trimsLeadingAudio": true` を書きます。`--loop` はこれを使います。
- `priority` は省略できる整数で、省略すると `0` です。同じ場所（自分でインストールしたプラグイン、または Celesta に同梱のプラグイン）のプラグインの中では、`priority` が大きいプラグインのデコーダーが先に尋ねられ、そのマルチプレクサーとエンコーダーが先に既定として選ばれます。Celesta に同梱の `ffmpeg` プラグインは `"priority": 1` なので、ほかの同梱プラグインより先になります。整数でない `priority` は理由を示したうえで読み飛ばされ、そのプラグインは `0` として扱われます。

```json
{
  "id": "ffmpeg",
  "name": "FFmpeg",
  "version": "0.10.0",
  "celesta": ">=0.10.0, <0.11.0",
  "protocol": 2,
  "roles": ["media"],
  "executable": { "macos-aarch64": "bin/celesta-codec-ffmpeg" },
  "media": {
    "decoders": [
      { "id": "ffmpeg", "name": "FFmpeg", "extensions": ["mp4", "mov", "webm", "mp3", "wav"] }
    ],
    "videoEncoders": [
      { "id": "prores", "name": "ProRes", "codecs": ["ap4h"], "inputFormats": ["rgba16"] }
    ],
    "audioEncoders": [
      { "id": "aac", "name": "AAC", "codecs": ["mp4a"] }
    ],
    "muxers": [
      { "id": "mp4", "name": "MP4", "extensions": ["mp4"], "video": ["avc1"], "audio": ["mp4a"],
        "defaultVideo": "avc1", "defaultAudio": "mp4a", "trimsLeadingAudio": true }
    ]
  }
}
```

プラグイン自身の `name` は省略でき、エディターの書き出しページがコンポーネントの横に表示する名前です。省略すると、プラグインの `id` が使われます。コンポーネントの `id` はプラグインの `id` と同じ決まりに従い（[プラグインを作る](/ja/docs/plugin-development/)を参照）、同じプラグインの同じ種類のほかのコンポーネントと重なってはいけません。これに反するコンポーネントは理由を示したうえで読み飛ばされ、そのプラグインのほかのコンポーネントは使われます。コンポーネントは `ffmpeg-x264/libx264` のように `<プラグイン>/<コンポーネント>` という名前を持ちます。プラグインを実行するとき、Celesta はそのコンポーネントについて尋ねます。各コンポーネントがこのコンピューターで使えるか（libvpx なしでビルドした FFmpeg は `vp9` についてそう答え、理由を添えます）と、その設定です。プラグインはメディアプラグインかコンテンツプラグインのどちらかで、両方の役割を持つマニフェストは読み飛ばされます。以前の `"roles": ["codec"]` 向けに作られたプラグインは無視され、Celesta はそれでメディアを読みません。お使いの Celesta 向けのリリースをインストールするか、ソースビルドでは `plugins/ffmpeg` をビルドし直してください。

## プラグインが必要とするものを宣言する

プラグインは、必要とするプラグインをマニフェストの `dependencies` に、プラグインの ID からバージョンの要件への対応として書きます。要件の意味は `plugins.dependencies` と同じです。リポジトリのプラグインでは `plugin.json` に書きます。`scripts/plugins/build.mts` がそれを確認し、`celesta-plugin.json` にコピーします。

- キーはパッケージではなく、プラグインの ID です。プラグインは `react` や `@celesta.studio/*` パッケージには依存しません。これらは Celesta と一緒にそのバージョンで入っていて、マニフェストの `celesta` の範囲がすでにカバーしています。`@celesta.studio/character` のようなキーは `@celesta.studio/character: runtime packages ship with Celesta; the manifest's celesta range covers them` として断られます。
- `builtin`、プラグイン自身の ID、メディアプラグインも依存先にはなれません。モジュールはメディアプラグインを読み込めません。
- メディアプラグインは依存関係を持てません。メディアプラグインは独立したプログラムとして動き、プラグインのモジュールを読み込めないためです。`build.mts` はそれを断り、プロジェクトのフォルダーにあるメディアプラグインのマニフェストにあると、`celesta plugin install` は `acme.codec is a media plugin; media plugins cannot have dependencies` で失敗します。
- 要件は `"0.2"` や `">=0.2.1, <0.4"` のような Cargo のバージョン要件で、`||`、ハイフンの範囲、ビルドメタデータは使えません。

`build.mts` はこのような項目を断ります。ビルド済みのマニフェストに使えない項目があると、Celesta はその項目だけを除き、理由を示して（`plugins/sharevox/celesta-plugin.json: a dependency was left out: …`）、プラグインのほかの依存関係は残します。

`build.mts` は、ほかのプラグインのモジュールをあなたのモジュールにバンドルしません。`@celesta-plugin/voicevox` は import のまま残り、Celesta がインストールされた `voicevox` に解決します。あなたのモジュールは、必要とする各プラグインの型宣言に対して型チェックされます。型宣言はまず、あなたのプラグインのフォルダと同じ階層にある、その ID の名前のプラグインフォルダ（`externals/sharevox` に対する `externals/voicevox`）からソースで生成し、なければ `CELESTA_PLUGIN_PATH` のプラグインフォルダから探します。インストール済みのものを使うときは、ここで指定します。どちらにもないとき、両方の場所を示して止まります。見つかったものがメディアプラグインのときも止まります。

レジストリは、各バージョンの `dependencies` をその `index/<id>.json` で公開します。公開のときは、必要とする各プラグインが、レジストリにあり、プラグイン自身でもメディアプラグインでもなく、要件に合う公開済みのバージョンを持つときだけ、そのバージョンを受け付けます。必要とするプラグインを先に公開してください。プロジェクトのプラグインすべてが互いに合うかどうかは確認しません。それはプロジェクトによるので、Celesta がプロジェクトをロックするときに確認します。

ほかのプラグインを必要とするプラグインをプロジェクトの中で開発するときは、それをプロジェクトのフォルダにビルドし、`plugins.dependencies` に書きます。すると `celesta plugin install` がそれをフォルダから（`local` として）ロックし、それが必要とするプラグインも一緒にロックします。`plugins.paths` にあっても設定ファイルにないプラグインは、依存関係を持ち込みません。

## Celesta のリポジトリの外でプラグインをビルドする

独自のリポジトリに置くプラグインは、npm パッケージ `@celesta.studio/plugin-build` の `celesta-plugin-build` でビルドします。Celesta が自身のプラグインに使うものと同じビルドで、Celesta のリポジトリのクローンはいりません。`@celesta.studio/plugin-kit` と同じように、ビルドの対象にする Celesta のバージョンを指定して開発用の依存として入れます（プレリリースは `next` タグにあります）。

```sh
pnpm add --save-dev @celesta.studio/plugin-build@~0.12.0
pnpm exec celesta-plugin-build            # plugin.json のあるフォルダで
```

モジュールを持つプラグインでは、ビルドが型チェックできるように、モジュールがインポートするものも開発用の依存として入れます。`react` と `@types/react`、それにモジュールがインポートする `@celesta.studio/*` のパッケージと `@celesta-plugin/*` のモジュールです。`pnpm add --save-dev @celesta.studio/react@~0.12.0 @celesta.studio/layout@~0.12.0` のように、ビルドの対象にする Celesta のバージョンを指定します。これらは Celesta と同じバージョンで npm に公開しています（プレリリースは `next` タグにあります）。対象は `@celesta.studio/react`、`math`、`media-utils`、`layout`、`shapes`、`text`、`shader`、`project`、`character`、`debug`、`transitions` と、Celesta に同梱のプラグインのモジュール `@celesta-plugin/code`、`components`、それにプラグイン `score` のモジュール `@celesta-plugin/score` です。`score` は、プロジェクトに `celesta plugin add score` で追加するプラグインです。ビルドはどれもバンドルしません。プラグインを読み込むとき、Celesta は `react` と `@celesta.studio/*` のパッケージに自分のものを使い、`@celesta-plugin/*` のモジュールをその ID のプラグインに解決します。（`@celesta.studio/exporter` も npm にありますが、Celesta のエクスポーターを動かす Node.js のライブラリで、モジュールがインポートするものではありません。）フックを持つプラグインでは、同じバージョンの `@celesta.studio/plugin-kit` を入れます。フックがインポートする `definePlugin` を、ビルドがそこからバンドルします。

Node.js 22 以降が必要で、プログラムを持つプラグインには Rust（`cargo` と `rustc`）も必要です。プラグインのディレクトリは `dist/<id>/` に書き出します（別の場所は `--out <フォルダ>` で指定します）。Celesta は、これを `--plugin-dir dist`、`CELESTA_PLUGIN_PATH`、アプリの Plugins タブで追加したフォルダから読み込みます。

`plugin.json` には、マニフェストのキーと、ビルドが読むいくつかのキーを書きます。

```json
{
  "id": "acme.demo",
  "version": "0.2.0",
  "celesta": ">=0.12.0",
  "description": "Draws demos.",
  "homepage": "https://github.com/acme/celesta-plugin-demo",
  "license": "MIT OR Apache-2.0",
  "licenses": ["LICENSE-MIT", "LICENSE-APACHE"],
  "cargoPackage": "celesta-plugin-demo",
  "module": "js/index.ts",
  "components": [{ "name": "Demo", "label": "Demo", "src": "model", "extensions": ["demo"], "aspect": 1 }]
}
```

- `celesta` は必須です（`--celesta <範囲>` で上書きできます）。ビルドはこれをそのままマニフェストにコピーします（`">=0.12.0"` のように上限を置かない範囲も指定できます）。ビルド自身のバージョンと、プラグインの `Cargo.lock` にある `celesta-plugin` クレートの各バージョンが範囲に入らないときは、`celesta is ">=0.11.0, <0.12.0", which leaves out @celesta.studio/plugin-build 0.12.0` のように示して止まります。
- `cargoPackage` は、プログラムの Cargo パッケージの名前です。`cargo build --release --locked` でビルドし、そのバージョンは `plugin.json` のバージョンと同じにします。プログラムは、パッケージと同じ名前のバイナリです。パッケージのほかのバイナリ（`name` を付けた `[[bin]]`。たとえばパッケージ `demo` の `celesta-plugin-demo`）をプログラムにするときは、`cargoBin` にその名前を書きます。`--features <features>`（カンマか空白で区切ります）と `--no-default-features` は Cargo に渡します。手元のビルドでだけ有効にする feature に使います。ビルドの対象は `--target`、`CARGO_BUILD_TARGET` の順に決まり、どちらもなければホストです。Windows（MSVC）では既定で Visual C++ ランタイムに動的リンクされ、ビルドはランタイム DLL を同梱しません。`bin/windows-x86_64/` に DLL を同梱する（または利用者に Visual C++ 再頒布可能パッケージの導入を求める）か、静的リンクする場合はプラグイン側の `.cargo/config.toml` に `[target.'cfg(all(target_os = "windows", target_env = "msvc"))']` と `rustflags = ["-C", "target-feature=+crt-static"]` を設定します。
- `module` は、コンポーネントのモジュールのエントリ `index.ts` です。ビルドはこれを、プラグインに入れた `@celesta.studio/*` のパッケージで型チェックし、`js/index.js` にバンドルします。`react`、`@celesta.studio/*`、ほかのプラグインのモジュールはバンドルせず、読み込む Celesta に任せます。それ以外に import する npm パッケージはバンドルします。
- `licenses` のファイルは `licenses/` にコピーします。プログラムを持つプラグインでは、プログラムのビルドに使ったクレート（ビルドに渡した features で決まります）のライセンス文を `licenses/rust/<クレート>-<バージョン>/` に加え、名前・バージョン・ライセンス・リポジトリの一覧を `licenses/rust-packages.json` に書きます。モジュールかフックを持つプラグインでは、それらにバンドルした npm パッケージのライセンス文を `licenses/npm/<パッケージ>-<バージョン>/`（`@scope/name` は `@scope__name`）に加え、一覧を `licenses/npm-packages.json` に書きます。ライセンスファイルが見つからなかったクレートとパッケージは、ビルドの出力に示します。
- `description` と `homepage`（`https://` の URL）はレジストリが表示します。Celesta 本体は読みません。
- `hooks`、`ambientTypes`、`skills`、`dependencies`、`license`、`licenseRefs` などは、この章の説明のとおりに働きます。

プログラムはシステムごとにビルドします。リリースでは、それぞれのターゲットで、ターゲットの一覧全体を渡してビルドし、アーカイブを書き出します。

```sh
pnpm exec celesta-plugin-build --targets linux-aarch64,linux-x86_64,macos-aarch64,windows-aarch64,windows-x86_64 \
  --registry dist/registry --download dist/release
```

`--targets` を渡すと、各ターゲットのマニフェストがすべてのターゲットのプログラムを挙げるので、どのターゲットのアーカイブも同じマニフェストを持ちます。`--registry <フォルダ>` は、レジストリ用に `<フォルダ>/<id>/<ターゲット>.zip` を書き出します。中身はプラグインのディレクトリの中身で、アーカイブのルートに置きます。プログラムのないプラグインのアーカイブは `any.zip` の 1 つです。`--download <フォルダ>` は、リリースページ用に `<フォルダ>/<cargoBin、cargoPackage、id のいずれか>-<バージョン>-<ターゲット>.zip` を書き出します。中身はプラグインのディレクトリそのものです。1 回のビルドで複数のプラグインが同じ名前のアーカイブを書き出すことになる場合は、何もビルドせずに失敗します。同じファイルを入れれば、アーカイブは同じバイト列になります。エントリは並べ替えられ、日付は 1980-01-01 で、プログラムには 0755、ほかのファイルには 0644 が付きます。アーカイブに入るのは、マニフェストが挙げるものとライセンスです。具体的には、マニフェスト、このターゲットのプログラムとそのフォルダ（`bin/<ターゲット>/`）の残り、`js/`（モジュールがなければ `js/hooks.mjs` だけ）、`types/`、スキルです。プログラムが読み込むネイティブライブラリ（DLL など）は、このフォルダに置きます。このフォルダは丸ごと入ります。プラグインのディレクトリにあるそれ以外のものは入りません。以前のビルドが残したほかのターゲットのプログラムや `.DS_Store` などです。以前の名前でビルドしたプログラムは削除します。`--registry` と `--download` の書き出し先を、プラグインのディレクトリの中にすることはできません。ほかのターゲットのプログラムを残すのは、以前のビルドがこのディレクトリで実際にビルドしたもの（`--targets` はビルドしていないプログラムもマニフェストに挙げます）で、今の `cargoBin` のバイナリであり、`celesta` の範囲と Cargo の features も同じときだけです。ほかのオプションは `celesta-plugin-build --help` で確認できます。

## Celesta のリポジトリで

ここは Celesta 自身のプラグインに貢献する人向けです。Celesta のバージョンに従うファーストパーティのプラグイン（`scripts/plugins/version.mts` の `FOLLOWS_CELESTA`）は、同じようなプラグインへの依存に `"workspace"` と書きます。`build.mts` はそこに、`celesta` に書くのと同じ範囲（`>=0.12.0-alpha.2, <0.13.0` など）を書くので、プレリリースどうしが一致します。それ以外の `"workspace"` は断られます。`scripts/plugins/affected.mts` は、プラグインが必要とするプラグインの入力をそのプラグインの入力にも数えるので、`voicevox` を変えると `sharevox` もテストされます。`scripts/publish-plugins.py` は、プラグインを、それが必要とするプラグインの後に送ります。そうしないとレジストリが断るからです。

## 共有メモリーと別の FFmpeg ビルド

メディアプラグインが対応していれば（`ffmpeg` プラグインは Celesta 0.10 から対応しています）、動画のフレームはプラグインのパイプではなく、Celesta とプラグインのプロセスが共有するメモリーを通ります。デコーダーから Celesta に届くフレームも、書き出しで映像エンコーダーに渡すフレームも同じです。このメモリーはほかのプロセスやユーザーからは開けません。書き出しでは、共有メモリーでもパイプでも、映像エンコーダーに最大 3 フレームを先に送ります。プラグインが前のフレームをエンコードしている間に、Celesta は次のフレームをレンダリングできます。8K のようなとても大きなフレームでは、待っているフレームが 256 MiB に収まるよう、先に送るフレームを減らします。対応していないプラグインや映像エンコーダー、デコードした 4096×2560 より大きなフレームはパイプを通ります。書き出しで約 3300 万ピクセルを超えるフレーム（8192×4320 など）もパイプを通ります。共有メモリーは、エンコーダーが受け取る最も大きな形式（`ffmpeg` プラグインのエンコーダーでは 16 ビットの RGBA）のフレームを入れられる大きさで、256 MiB までだからです。Celesta 自身が共有メモリーを用意できないとき（システムが作成やプラグインのプロセスへの受け渡しを拒んだとき）もフレームはパイプを通り、Celesta は標準エラー出力に `celesta: frames go through the pipe:` とその理由を一度だけ表示します。メディアプラグインがこの共有メモリーでうまく動かないときは、Celesta を起動する環境で環境変数 `CELESTA_CODEC_SHARED_MEMORY=0` を設定すると、デコードでも書き出しでも、すべてのフレームがパイプを通ります。

GPU プレビューと GPU 書き出しでは、`ffmpeg` デコーダーは対応する 10 ビット 4:2:0 の SDR・HDR 素材を P010 で送れます。転送量は RGBA8 の 1 ピクセルあたり 4 バイトから 3 バイトに減り、色変換と HDR のトーンマッピングはレンダラが行います。古いプラグインや対応していない素材は従来のデコード経路を使います。CPU 書き出しは変わりません。

同じ書き出しで A/B 比較をするには、Celesta の起動前に `CELESTA_DECODE_YUV=0` を設定します。GPU が YUV（P010 を含む）を受け取れる場合も、デコードするフレームは RGBA8 だけを要求します。未設定または `0` 以外の値では、通常のピクセル形式のネゴシエーションを保ちます。エンコードやプラグインの RGBA 変換は変わりません。

GPU 書き出しでは、対応するハードウェア GPU を使う場合、不透明な `ffmpeg/vp9` は YUV420P の読み戻しを直接受け取り、プラグインでの RGB→YUV 変換を省けます。ソフトウェアレンダラは対象外です。**Keep alpha** が有効な VP9（既定値）と ProRes は引き続き RGBA16 を使います。Celesta の起動前に `CELESTA_EXPORT_YUV=0` を設定すると、すべてのエンコーダーへの YUV 読み戻しの提示を無効にします。VP9 は RGBA16、x264 は RGBA8（10 ビットでは RGBA16）へ戻ります。未設定または `0` 以外の値では通常のネゴシエーションを保ちます。デコードには影響しません。

`ffmpeg` デコーダーは NV12 または I420 を返せます。macOS の `avfoundation` と Windows の `mediafoundation` は、NV12 が要求に含まれ、縦横が偶数で回転・反転がなく、BT.601/709 行列、BT.601/709 互換（または未指定）の原色・伝達関数と左寄せのクロマ位置に対応する 8 ビット 4:2:0 の H.264/HEVC Main SDR 動画では NV12 を返せます。それ以外の素材や RGBA だけの要求では既存の RGBA 変換を保ちます。アルファ付き、回転付き、HDR、10 ビットの素材はこの NV12 経路を使いません。Media Foundation は NV12 ではビデオプロセッサーを使わず、ネゴシエーション後の行列とレンジを検証します。それ以外は既存の RGB32 リーダーを使います。

別の FFmpeg ビルドを使う場合も、ビルドごとに prefix を分け、[ソースからのビルド](/ja/docs/build-from-source/)の環境変数を指定します。`node scripts/plugins/build.mts plugins/ffmpeg-x264 --out <ユーザーのプラグインフォルダ>` で目的のプラグインをビルドします（標準版では `plugins/ffmpeg` を指定します）。ユーザーのフォルダは同梱版より先に探され、アプリは実行前に確認します。`LICENSE-GPL-2.0` と `GPL-SOURCE-OFFER.md` を含むのは `ffmpeg-x264` だけです。`ffmpeg` には `LICENSE-LGPL-2.1` と `FFMPEG-SOURCE.md` が入り、どちらのビルドにも `LICENSE-MIT` と `LICENSE-APACHE` が入ります。リポジトリのルートには Celesta 本体の MIT/Apache のライセンス文だけを置き、FFmpeg の GPL/LGPL 文書は対応するプラグイン配下に置いています。配布時も各プラグインの `licenses/` に含め、リンクした FFmpeg ビルドの条件であることを区別します。配布する構成に合わせて、ソースと再リンク用の資料も用意してください。
