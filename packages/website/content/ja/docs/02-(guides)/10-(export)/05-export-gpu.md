Celesta はグラフィックス API を通じて GPU で描画します。この章では、使う API の選び方と、CI のランナーやクラウドのコンテナのように GPU がない Linux マシンでの書き出しを説明します。

## 描画に使う API を選ぶ

アプリとエクスポーターの両方で、`--driver` に `auto`（既定）、`vulkan`、`dx12`（Windows）、`metal`（macOS）、`gl` を指定できます。`auto` は wgpu の順序（Vulkan、Metal、DX12、OpenGL）で利用可能な描画アダプタを探します。明示した API は、そのビルドと実行環境の両方で利用できる必要があります。これは描画用 API の選択で、エンコードは引き続きメディアコンポーネントで行います。

::::tabs[書き出しを行う OS]{default="macOS"}
:::tab[macOS]

```sh title="描画 API を指定する"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --driver auto first-scene.tsx output.mp4
```

:::
:::tab[Windows]

```sh title="描画 API を指定する"
& "C:\path\to\Celesta\Celesta-export.exe" --react --driver auto first-scene.tsx output.mp4
```

:::
::::

スクリプトや AI エージェント向けには `--json` を追加します。進捗は表示されず、完了時に JSON を 1 行だけ出力します。状態、生成ファイル、警告、読み込み後のサイズ・fps・フレーム数、失敗時のエラーコードとメッセージが含まれます。生成ファイルのうち動画には `"muxer"`（`"ffmpeg/mp4"` など）、`"video"` と `"audio"`（エンコーダーの `"component"` と書き出したコーデック文字列の `"codec"`、たとえば `"avc1.64001F"`。音声のない動画では `"audio"` が、音声だけの `.m4a` と `.wav` では `"video"` が `null`）、`"alpha"`（`true` または `false`）、マルチプレクサーが書いたすべてのファイルの `"files"` が付きます。音声のある動画には `"loudness"`（`"integratedLufs"`、`"truePeakDbtp"`、`--loudness` を付けたときは掛けたゲインの `"gainDb"`）も付きます。コンポーネントに関するエラーコードは、`unsupported_output`（出力の拡張子を書けるマルチプレクサーがない）、`component_unavailable`（コンポーネントがインストールされていないか、ここでは使えない。理由付き）、`incompatible_components`（マルチプレクサーがエンコーダーのコーデックを受け付けない）、`invalid_option`（エンコーダーにない設定や受け付けない値）、`unknown_preset`（その名前のプリセットがどのプリセットファイルにも組み込みにもない）、`invalid_presets`（プリセットファイルを読めないか、プリセットファイルではない）、`audio_required`（音声だけのファイルから音声を外そうとした）です。引数が拒否された場合は、状態とエラーのみです。

スクリプトが対応したい警告は `"codedWarnings"` にも入ります。各項目は安定したコード `"code"` と `"message"` を持ちます（該当がなければキーはありません）。`nondeterministic_render` は、コンポジションが描画中に `Math.random()` や、現在時刻を取得する `Date.now()` などの関数を呼び出したことを表します（[アニメーション](/ja/docs/animation/)を参照）。`rough_scenes` は、書き出した範囲にラフカットのシーン（`<Composition chapters>` で `status: 'rough'` のもの。[シーン・キュー・拍](/ja/docs/motion-toolkit/)を参照）があり、仮のカードのまま動画に入ったことを表します。代わりに書き出しを止めるには `--final` を付けます。このとき何も書き出さず、エラーコード `rough_scenes` で失敗します。MCP の `export_video` ツールと `@celesta.studio/exporter` も `final` を受け付け、`codedWarnings` を返します。

描画を初期化すると、テキスト出力の `graphics:` 行に、実際に選ばれたバックエンドとアダプタ名、ソフトウェア描画かハードウェア描画かが表示されます。最終的な `--json` の結果では、同じ情報が `graphics` に入ります（例：`{"backend":"vulkan","adapter":"llvmpipe","software":true}`）。`--info` など、描画を初期化しないコマンドでは省略されます。

CLI の `--json` と MCP の `export_video` のどちらでも、`outputs` の字幕項目の `lang` は、出力パスに `{lang}` がなくても、前後の空白を取り除いた小文字のタグになります（例：`ja-JP` は `ja-jp`）。タグが未指定、空、または `und` のときは `lang` を省略しますが、ファイル名の `{lang}` には `und` が入ります。

ソースビルドを使う場合は、[開発者向け手順](/ja/docs/build-from-source/)に対応する Cargo コマンドがあります。

コマンドラインでの書き出しオプションは、`celesta-exporter --help`（デスクトップ版では `Celesta-export --help`）で確認できます。`celesta-react-render` は Celesta が React コンポジションを評価するための補助コマンドで、`celesta-mcp` は標準入出力を通じて MCP クライアントと通信するサーバです。どちらも `--help` と `--version` ではプロトコル通信を開始しません。React の補助コマンドでこれらのオプションを使えるのは npm パッケージの `celesta-react-render` ラッパーだけです。デスクトップアプリが直接起動する内部用の `dist/cli.js` では使えません。

時刻は秒数、`MM:SS.mmm`、`HH:MM:SS.mmm` の形式で指定できます。指定した範囲は、先頭を `00:00` とする新しい動画として書き出されます。

## GPU がない Linux

Linux で Vulkan を使う場合は `--driver vulkan` を指定します。CI やクラウドのコンテナなど GPU のない環境では、CPU で描画する Mesa のソフトウェア Vulkan ドライバ（lavapipe）をインストールしてください。[ソースからビルドしたツール](/ja/docs/build-from-source/)でも使えます。

```sh title="ソフトウェア Vulkan をインストール"
sudo apt-get install -y mesa-vulkan-drivers
```

「No suitable graphics adapter found」と表示された場合は、ヒントに Mesa/lavapipe の設定方法が表示されます。`VK_DRIVER_FILES` または `VK_ICD_FILENAMES` を設定している場合は、インストール済みの Vulkan ドライバのマニフェストを指していることを確認してください。

ソフトウェア描画は GPU より遅く、4 コアでは 1080p をシーンによって約 10〜60 fps で描画します。全体の前に PNG で 1 フレーム確認してください。リポジトリのルートで実行します。

```sh title="1 フレームを書き出し"
cargo run -p celesta-exporter --release -- --react --driver vulkan packages/cli/examples/title.tsx --frame 0 frame.png
```

最小構成のコンテナにはフォントがないことがあり、少なくとも 1 つなければテキストは描けません。`fonts-dejavu-core`（日本語には `fonts-noto-cjk`）などをインストールするか、`<Font>` でファイルを読み込んでください。

ソフトウェア描画では、RGB から YUV への変換はエンコーダーが行います。そのほうが描画側で変換するより速いためです。`--render-quality draft` はタイミング確認には速いですが、ピクセル確認には不向きです。自分で Celesta をビルドせずコンテナから書き出すには、ルートで [Linux コンテナイメージ](https://github.com/celesta-studio/Celesta/tree/main/packaging/linux)を作り、`/work` にマウントするプロジェクトのフォルダから実行します。`--user` で出力の所有者を root ではなく自分にします。

```sh title="コンテナイメージをビルド"
docker build -f packaging/linux/Dockerfile -t celesta-exporter .
```

```sh title="コンテナで書き出し"
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" celesta-exporter export --react first-scene.tsx output.mov
```

イメージには ProRes/MOV と WebM 用の標準 `ffmpeg` プラグインと、H.264/MP4 用の独立した GPL の `ffmpeg-x264` プラグインが同梱されています。コーデックのダウンロードやマウントは不要です。

```sh title="コンテナで MP4 を書き出し"
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" celesta-exporter export --react first-scene.tsx output.mp4
```

イメージ名の後に `doctor`、`init`、`plugin` を指定すれば、エントリポイントを上書きせずにそのコマンドを実行できます。`export` を省略した従来の書き出しコマンドも引き続き使えます。

> [!NOTE]
> **書き出しの前に**
> MP4 は H.264 映像と AAC 音声です。MOV と WebM については[透過動画](/ja/docs/export-formats/#透過動画)を参照してください。幅・高さは 0 でない偶数にしてください。書き出し中は、参照しているすべてのローカルメディアファイルを利用可能な状態にしておいてください。
