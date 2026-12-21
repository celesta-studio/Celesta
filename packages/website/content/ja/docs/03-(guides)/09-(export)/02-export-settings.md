Celesta は書き出すファイル名からエンコーダーと設定を選びます。この章では、それらを自分で選ぶ方法、選んだ設定をプリセットとして保存する方法、macOS と Windows に組み込まれたエンコーダーを使う方法を説明します。

## エンコーダーと設定を選ぶ

Celesta は動画を 3 つのメディアコンポーネントで書き出します。ファイルを書くマルチプレクサー（muxer）、映像エンコーダー、音声エンコーダーです。どれも `ffmpeg-x264/libx264` のように `<プラグイン>/<コンポーネント>` という名前を持ちます。出力の拡張子でマルチプレクサーが決まり、マルチプレクサーの既定のコーデックでエンコーダーが決まります。

| 拡張子 | マルチプレクサー | 映像エンコーダー | 音声エンコーダー |
| --- | --- | --- | --- |
| `.mp4`、`.m4v` | `ffmpeg/mp4` | `avfoundation/h264`（macOS）、`mediafoundation/h264`（Windows）、または `ffmpeg/h264_nvenc`、`ffmpeg-x264/libx264`、`ffmpeg/h264_vaapi` の順で最初に利用可能なもの（Linux） | `ffmpeg/aac`（AAC） |
| `.mov` | `ffmpeg/mov` | `ffmpeg/prores`（ProRes 4444） | `ffmpeg/pcm`（24 bit PCM） |
| `.webm` | `ffmpeg/webm` | `ffmpeg/vp9`（アルファ付き VP9） | `ffmpeg/opus`（Opus、48 kHz） |

`--list-components` は、インストールされているすべてのコンポーネントを種類とプラグインとともに一覧表示します。Celesta に組み込みの画像コンポーネント（`builtin/png` など。`built-in` と表示されます）も含まれ、これらは静止画だけを書き出します（[静止画とコンタクトシート](/ja/docs/export-formats/#静止画とコンタクトシート)を参照）。`--check` を加えると、各プラグインにそのコンポーネントがこのコンピューターで使えるかを問い合わせます（プラグインを 1 回ずつ起動します）。`--describe <プラグイン/id>` は、1 つのコンポーネントの設定を、キーごとに型、既定値、選択肢または範囲とともに表示します。どちらも `--json` で JSON を出力し、ソースも出力も取りません。

`--video-encoder` と `--audio-encoder` はマルチプレクサーの既定とは別のエンコーダーを、`--muxer` は拡張子とは別のマルチプレクサーを選びます。そのマルチプレクサーが出力の拡張子を挙げていなくてもファイルは書き出され、`ffmpeg/webm does not write .mp4 files; the file is written as WebM anyway` のような警告が出ます。`--audio-encoder none` は音声のない動画を書き出します。`--audio-option` とは一緒に指定できません。マルチプレクサーが音声を受け付けず、音声エンコーダーも指定していないときも、`--audio-option` は指定できません。`--video-option key=value` と `--audio-option key=value` は選んだエンコーダーの設定を指定し、値はその設定の型で読まれます。複数の設定は繰り返して指定します。エンコーダーにないキーや受け付けない値は、描画を始める前に失敗します。Celesta の標準・追加 FFmpeg プラグインには、このリリースでは次の設定があります。書き出しページではそれぞれラベルで表示され、たとえば x264 の `preset` は **Speed preset**、`rateControl` は **Mode** です（インストールされているコンポーネントの設定は `--describe` で確認できます）。

Linux で x264 が自動選択され、プリセットに映像設定がない場合、`--video-option bitrate=N` を指定すると、
`rateControl` を省略したとき、または `bitrate` に設定したときは VBR になります。
x264 を明示的に選ぶ場合は `rateControl=vbr` を指定してください。

| コンポーネント | キー | 値（既定値） |
| --- | --- | --- |
| `ffmpeg-x264/libx264` | `preset` | `ultrafast`、`superfast`、`veryfast`、`faster`、`fast`、`medium`、`slow`、`slower`、`veryslow`（`medium`） |
| | `rateControl` | 品質一定の `crf`、平均ビットレートの `vbr`（`crf`） |
| | `crf` | 0〜51、`rateControl=crf` のとき。小さいほど高画質・大容量（18） |
| | `bitrate` | ビット毎秒、`rateControl=vbr` のとき（8000000） |
| | `bitDepth` | `8`、または 10 bit の H.264（High 10）の `10`（`8`） |
| | `tune` | `film` や `animation` などの x264 の tune（なし） |
| `ffmpeg/prores` | `profile` | `4444`、またはアルファのない 422 HQ の `hq`（`4444`） |
| `ffmpeg/vp9` | `crf` | 0〜63（20） |
| | `alpha` | `true` または `false`（`true`） |
| `ffmpeg/av1` | `preset` | 0〜13。大きいほど速く、小さいほど同じ画質でファイルが小さくなります（8） |
| | `rateControl` | 画質を一定にする `crf`、または平均ビットレートの `bitrate`（`crf`） |
| | `crf` | 0〜63。`rateControl=crf` のとき使い、小さいほど高画質でファイルが大きくなります（30） |
| | `bitrate` | 100000〜100000000 ビット毎秒。`rateControl=bitrate` のとき使います（8000000） |
| `ffmpeg/aac`、`ffmpeg/opus` | `bitrate` | 32000〜512000 ビット毎秒（192000） |
| `ffmpeg/pcm` | `format` | `s16le`、`s24le`、`f32le`（`s24le`） |
| `ffmpeg/libmp3lame` | `bitrate` | 32000〜320000 ビット毎秒（192000）。32 kHz 未満では、LAME は 160000 までしか使いません |

マルチプレクサーは既定の設定のままです。MP4 と MOV は `faststart` 付きで書き出し、インデックスを先頭に置くので、ブラウザはダウンロードが終わる前に再生を始められます。

AV1 は、`--video-encoder ffmpeg/av1` か書き出しページの **AV1 (SVT-AV1)** で選んだときに、`ffmpeg/av1`（SVT-AV1）が MP4 または WebM に書き出します。既定で選ばれることはありません。AV1 は同じ画質なら H.264 や VP9 よりファイルが小さくなることが多い一方、エンコードに時間がかかります。下書きでは `preset` を大きくしてください。AV1 はアルファを持てず、動画の幅と高さは 64 ピクセル以上必要です。`--json` の結果には、`"muxer": "ffmpeg/webm"` や `"video": { "component": "ffmpeg/av1", "codec": "av01.0.08M.08" }` のように、マルチプレクサーとコーデックが入ります。

`veryfast` などの速い x264 のプリセットは、画質をほぼ保ちながらエンコード時間を短縮しますが、ファイルは大きくなる傾向があります。`bitDepth=10` は暗いグラデーションをより滑らかに保てますが、再生できる環境は限られます。`--render-quality draft` は拡大した文字の再描画を省略して動きの確認を速くします。仕上がりの確認には既定の `final` を使ってください。エンコーダーが YUV を受け取り、描画がソフトウェアでないときは、Celesta が GPU で RGB から YUV に変換します。それ以外ではエンコーダーが変換します。

すべての動画の書き出しは、リミテッドレンジの BT.709 です。変換は GPU で行い、エンコーダーが RGB を受け取るときはエンコーダーが行います。ファイルにはそのことを示すタグ（H.264 の VUI、MP4 と MOV の `colr`、WebM の `Colour`）が付くので、プレーヤーは描画どおりの色で表示します。以前のリリースは、タグのない MP4 を BT.601 の係数で書き出していたため、HD を BT.709 とみなすプレーヤーでは色がわずかにずれて見えました。

::::tabs[書き出しを行う OS]{default="macOS"}
:::tab[macOS]

```sh title="速いプリセットで書き出す"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --video-encoder ffmpeg-x264/libx264 --video-option preset=veryfast --video-option crf=18 first-scene.tsx draft.mp4
```

```sh title="インストール済みのコンポーネントを一覧にする"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --list-components --check
```

:::
:::tab[Windows]

```sh title="速いプリセットで書き出す"
& "C:\path\to\Celesta\Celesta-export.exe" --react --video-encoder ffmpeg-x264/libx264 --video-option preset=veryfast --video-option crf=18 first-scene.tsx draft.mp4
```

```sh title="インストール済みのコンポーネントを一覧にする"
& "C:\path\to\Celesta\Celesta-export.exe" --list-components --check
```

:::
::::

MCP の `export_video` ツールと `@celesta.studio/exporter` は、同じ選択を `muxer`、`videoEncoder`（`{ "id": "ffmpeg-x264/libx264", "options": { "preset": "veryfast", "crf": 18 } }`）、`audioEncoder`（同じ形、または `"none"`）で受け取り、書き出しプリセットを `preset` と `presetFile` で受け取ります（[書き出しプリセット](#書き出しプリセット)を参照）。MCP は各オプションの型を確かめるので、`crf` は数値で渡します。パッケージはオプションを `--video-option` と `--audio-option` のテキストとしてエクスポーターに渡し、コマンドラインと同じく各設定の型で読むので、`"18"` でも受け付けます。MCP の `list_components` と `describe_component` ツール、パッケージの `listComponents()` と `describeComponent()` で、コンポーネントを一覧にしたり、その設定を確認したりできます。

## 書き出しプリセット

書き出しプリセットは、コンテナ、エンコーダー、その設定の組み合わせに名前を付けたものです。プリセットは `export-presets.json` という名前のファイルに、2 か所で保存されます。

- 自分のプリセットは、Celesta の設定フォルダ（`settings.json` と同じ場所）にあります。macOS では `~/Library/Application Support/Celesta`、Windows では `%APPDATA%\Celesta`、それ以外では `$XDG_CONFIG_HOME/celesta`（既定では `~/.config/celesta`）です。
- プロジェクトのプリセットは、プロジェクトのルート（`celesta.config.json` のあるフォルダ、なければコンポジションのあるフォルダ）にあります。プロジェクトのリポジトリに含めて管理できるため、CI での書き出しにもそのまま利用できます。

どちらもアプリの **Save as preset…** で書き込めるほか、手で書くこともできます。書き直したファイルはアクセス権をそのまま保ち（新しいファイルは macOS と Linux では誰でも読める `0644` になります）、シンボリックリンクのファイルはリンク先に書き込まれます。

```json title="export-presets.json"
{
  "version": 1,
  "presets": [
    { "name": "YouTube 1080p",
      "muxer": "ffmpeg/mp4",
      "video": { "component": "ffmpeg-x264/libx264", "options": { "crf": 18, "preset": "slow" } },
      "audio": { "component": "ffmpeg/aac", "options": { "bitrate": 192000 } } },
    { "name": "Silent", "muxer": "ffmpeg/mp4", "audio": "none" }
  ],
  "default": "YouTube 1080p"
}
```

コンポーネントは `<プラグイン>/<コンポーネント>` で指定し、`"audio": "none"` は音声を入れません。プリセットで省いた部分は既定のままです。`muxer` がなければ出力の拡張子で決まり、`component` がなければマルチプレクサーの既定のエンコーダーが、プリセットに `options` があればそれとともに使われます（下のように自分でエンコーダーを指定したときを除きます）。`options` には既定値と違う設定だけを書けば十分です。**Save as preset…** もそれだけを保存するので、変えていない設定はプラグインがのちに既定値を変えるとそれに従います。`"default"` を持てるのはプロジェクトのファイルだけです。自分のファイルには、アプリで前回書き出したときの選択も `"last"` として残ります。`version` は `1` です。

`--preset <名前>` でプリセットを使って書き出します。名前は `--preset-file <パス>` で指定したファイル、プロジェクトのファイル、自分のファイル、インストール済みメディアプラグインのマニフェスト（`media.presets`）が提供するプリセットの順に探し、最初に見つかったものを使います。プロジェクトや自分のファイルに同じ名前のプリセットがあれば、プラグイン提供のプリセットより優先されます。プロジェクトのプリセットが自分のプリセットと同じ名前のときは、自分のほうが隠れることを警告します。どこにもない名前はエラーコード `unknown_preset` で失敗します。x264 のプリセットは書き出しプリセットではなく上の設定です。`--preset veryfast` は `unknown_preset` で失敗します。代わりに `--video-encoder ffmpeg-x264/libx264 --video-option preset=veryfast` を使います。`--json` を付けないときは、エラーのヒントはメッセージのあとの `hint:` の行に表示されます。`--preset-file` のファイルがないか、プリセットファイルでないときは、引数の誤りとして拒否されます。

標準の `ffmpeg` メディアプラグインのマニフェスト（`media.presets`）には、主要な動画プラットフォーム向けの 5 つの公式 MP4 プリセットが含まれています。いずれも `ffmpeg/mp4` を指定し、映像・音声エンコーダーのコンポーネント名は省いているため、上の表にある実行環境の既定の H.264/AAC エンコーダーと平均ビットレート制御で書き出されます。

| プリセット名 | 映像ビットレート | 音声ビットレート | 備考 |
| --- | --- | --- | --- |
| `YouTube 1080p` | 8 Mbps | 384 kbps | YouTube 公式推奨アップロード設定の 1080p SDR（24〜30 fps）・ステレオ音声基準 |
| `YouTube Shorts` | 8 Mbps | 384 kbps | 1080p と同じ H.264/AAC 基準（縦長 1080×1920 などの解像度はコンポジション側で設定） |
| `TikTok` | 8 Mbps | 192 kbps | TikTok 公式の 1080p H.264/AAC MP4 推奨仕様の範囲内（アップロード経路により最大 287.6 MB〜4 GB） |
| `Instagram Reels` | 8 Mbps | 128 kbps | Instagram 公式の Reels 仕様（H.264 MP4・AAC 128 kbps・VBR）基準 |
| `niconico` | 12 Mbps | 320 kbps | ニコニコ動画の 1080p 推奨投稿仕様（H.264 12 Mbps・AAC ステレオ 320 kbps）基準 |

ほかのフラグはプリセットより優先されます。`--muxer`、`--video-encoder`、`--audio-encoder` はプリセットのコンポーネントを置き換え、`--video-option` と `--audio-option` は指定したキーの値を置き換えます。プリセットの設定は、保存したときのエンコーダーにだけ使われます。プリセットがエンコーダーを指定しているときは、`--video-encoder`（または `--audio-encoder`）で同じエンコーダーを指定すれば設定は残り、別のエンコーダーを指定すれば使われません。プリセットがエンコーダーを指定していないときは、自分でもエンコーダーを指定しない場合に限り、マルチプレクサーの既定のエンコーダーに設定が使われます。既定と同じエンコーダーであっても、指定すると使われません。プリセットのマルチプレクサーが出力の拡張子を挙げていないときも、`--muxer` と同じ警告を出してそのまま書き出します。

動画の書き出しで `--preset` も、`--muxer`、`--video-encoder`、`--audio-encoder` のどれも指定しないときは、プロジェクトのファイルに `default` があればそのプリセットを使います。`--audio-encoder none` もこのフラグに含まれます。一方、`--video-option` と `--audio-option` だけなら既定のプリセットの上に重ねて使われます。`default` の名前のプリセットがどのファイルにもインストール済みメディアプラグインにもないときは `unknown_preset` で失敗します。読めない、JSON として正しくない、`version` が違うプリセットファイルは `invalid_presets` で失敗しますが、失敗するのは、そのファイルからプリセットを探す必要がある書き出しだけです。自分のファイルが壊れていても、既定のプリセットのないプロジェクトをプリセットを指定せずに書き出すときや、プリセット（または既定のプリセット）がプロジェクトのファイルで見つかるときは影響しません。後者では、同じ名前のプリセットがあるか自分のファイルを確かめられなかったことを警告して、そのまま書き出します。

古いバージョンのプラグインで保存したプリセットには、エンコーダーにもうない設定、もう受け付けない値、なくなったかここでは使えないコンポーネントが含まれていることがあります。そのプリセットでも書き出しは止まりません。その設定を外すか、設定の既定値か既定のコンポーネント（プリセットのそのコンポーネント向けの設定は使わずに）を使い、それぞれをコマンドラインと `--json` の結果の `warnings` で警告します。`--video-option` や `--audio-option` で自分で指定した値は、これまでどおり `invalid_option` で失敗します。ただし、音声を入れないプリセット（`"audio": "none"` で、`--audio-encoder` も指定しないとき）での `--audio-option` は、プリセットが音声を入れないことを警告して無視します。

::::tabs[書き出しを行う OS]{default="macOS"}
:::tab[macOS]

```sh title="プリセットで書き出す"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --preset "YouTube 1080p" first-scene.tsx output.mp4
```

:::
:::tab[Windows]

```sh title="プリセットで書き出す"
& "C:\path\to\Celesta\Celesta-export.exe" --react --preset "YouTube 1080p" first-scene.tsx output.mp4
```

:::
::::

MCP の `export_video` ツールと `@celesta.studio/exporter` は `preset` と `presetFile` を受け取り、同じ順に探します。プロジェクトの既定のプリセットも同じ場合に使い、結果には同じ警告が入ります。

## macOS の AVFoundation コンポーネント

macOS 版のアプリには `avfoundation` メディアプラグインも同梱されています。Apple の VideoToolbox と AudioToolbox で（Mac にメディアエンジンがあればそれを使って）エンコードし、AVFoundation で MP4 と MOV のファイルを書きます。H.264 は MP4 の既定エンコーダーになり、ユーザーが追加した x264 より優先されます。マルチプレクサーと AAC の既定は FFmpeg のままです。それ以外のコンポーネントは、`--muxer`、`--video-encoder`、`--audio-encoder` や書き出しプリセット（`"muxer": "avfoundation/mp4"`、`"video": { "component": "avfoundation/hevc" }`）で名前を指定したときだけ使われます。FFmpeg のコンポーネントと組み合わせることもでき、`--video-encoder avfoundation/hevc` だけを指定すると、VideoToolbox の HEVC を `ffmpeg/mp4` に `ffmpeg/aac` と一緒に書きます。このプラグインは macOS 専用で、Windows と Linux にはありません。

| コンポーネント | 種類 | 書き出すもの |
| --- | --- | --- |
| `avfoundation/h264` | 映像エンコーダー | H.264 |
| `avfoundation/hevc` | 映像エンコーダー | HEVC（8 bit または 10 bit） |
| `avfoundation/prores` | 映像エンコーダー | アルファ付きの ProRes 4444、または 422 HQ |
| `avfoundation/aac` | 音声エンコーダー | 固定ビットレートの AAC |
| `avfoundation/mp4` | マルチプレクサー | `.mp4` と `.m4v`。H.264 または HEVC と、AAC。既定は `avfoundation/h264` と `avfoundation/aac` |
| `avfoundation/mov` | マルチプレクサー | `.mov`。H.264、HEVC、ProRes のいずれかと、AAC または PCM。既定は `avfoundation/prores`（4444）と `avfoundation/aac` |

Apple M4 では、VideoToolbox の H.264 と HEVC は、4K の作品を既定の設定の x264 の約 3 倍の速さで書き出しました。それぞれの既定の設定では、H.264 のファイルは x264 より約 10〜20% 大きく画質はわずかに低く、HEVC のファイルはほぼ同じ画質で約 15〜30% 小さくなりました。ただし、HEVC は H.264 より再生できる機器が限られます。

このリリースでの設定は次のとおりです（`--describe avfoundation/hevc` でも確認できます）。

| コンポーネント | キー | 値（既定値） |
| --- | --- | --- |
| `avfoundation/h264` | `profile` | `high`、`main`、`baseline`（`high`） |
| | `rateControl` | 品質一定の `quality`、平均ビットレートの `bitrate`（`quality`） |
| | `quality` | 0〜100、`rateControl=quality` のとき。大きいほど高画質・大容量（70） |
| | `bitrate` | ビット毎秒、100000 以上、`rateControl=bitrate` のとき（8000000） |
| | `keyframeInterval` | 1〜1000、キーフレームの間隔の最大フレーム数（250） |
| | `bFrames` | `true` または `false`。フレームを並べ替えると圧縮率が上がります。デコードできないプレーヤー向けには無効にします（`true`）。Baseline では常に使いません |
| | `hardware` | Mac にメディアエンジンがあればそれを使う `true`、または VideoToolbox のソフトウェアエンコーダーを使う `false`（`true`） |
| `avfoundation/hevc` | `rateControl`、`quality`、`bitrate`、`keyframeInterval`、`bFrames`、`hardware` | `avfoundation/h264` と同じ |
| | `bitDepth` | Main の `8`、または Main 10 の `10`（`8`） |
| `avfoundation/prores` | `profile` | `4444`、またはアルファのない 422 HQ の `hq`（`4444`） |
| `avfoundation/aac` | `bitrate` | 32000〜320000 ビット毎秒（192000） |

`hardware=true` でも、仮想マシンの Mac のようにそのコーデックのメディアエンジンがないときは、VideoToolbox はソフトウェアエンコーダーを使います。VideoToolbox のソフトウェアの H.264 エンコーダーには品質一定のモードがないため、`hardware=false` の `avfoundation/h264` には `rateControl=bitrate` が必要です。既定の `rateControl=quality` のままだと、エラーコード `invalid_option` で失敗します。ソフトウェアの HEVC エンコーダーは、どちらのレート制御も 10 bit も使えます。Apple M4 では、ソフトウェアの HEVC エンコーダーはメディアエンジンの約 10 倍（既定の設定の x264 よりも長い）時間がかかり、ファイルはほぼ同じ画質で約 11% 小さくなりました。ソフトウェアの H.264 エンコーダーは、メディアエンジンと同じビットレートで、1080p ではほぼ同じ時間、4K では約 1.7 倍の時間がかかり、画質はわずかに低くなりました。

AudioToolbox が受け付けるビットレートは、サンプルレートとチャンネル数によってこの範囲より狭くなります。44.1 kHz と 48 kHz では、モノラルが 32000〜256000、ステレオが 64000〜320000 で、それより低いレートではさらに狭くなります。範囲外のビットレートは、音声をミックスし終えてエンコーダーを開くときにエラーコード `invalid_option` で失敗し、メッセージに範囲が示されます。既定値の 192000 は、32 kHz 未満のステレオと 44.1 kHz 未満のモノラルでは高すぎるため、そのレートでミックスする音声には低い `bitrate` を指定します。マルチプレクサーは FFmpeg のものと同じく既定の設定（`faststart` など）のままです。

`avfoundation/mov` は、PCM を書く `ffmpeg/mov` と違い、既定で AAC を書きます。PCM にするには `--audio-encoder ffmpeg/pcm` を指定します。`--loop` はどちらのマルチプレクサーでも使えます。先頭に入れた音声と AAC 自体の遅延は隠されるので、FFmpeg を使うプレーヤーでも Apple のプレーヤーでも、同じサンプルから音声が再生されます。色は FFmpeg と同じく、リミテッドレンジの BT.709 で、タグも付きます。Mac の VideoToolbox にそのコーデックのエンコーダーがないときは、コンポーネントはこの Mac では使えないと答え（`VideoToolbox has no HEVC encoder on this Mac`）、指定するとエラーコード `component_unavailable` で失敗します。どれが使えるかは `--list-components --check` で確認できます。

このプラグインには、MP4、MOV、M4A のファイルを読むデコーダー `avfoundation/avfoundation` もあります。FFmpeg のデコーダーが先に読むので、これが読むのは FFmpeg が読めないファイルだけです（`ffmpeg` プラグインをオフにしたときは、これらのファイルをすべて読みます）。色は AVFoundation 自身の変換で BT.709 にするため、HDR の動画は FFmpeg のデコーダーのようなトーンマッピングを通らず、見え方が異なることがあります。

```sh title="VideoToolbox で HEVC を書き出す"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --muxer avfoundation/mp4 --video-encoder avfoundation/hevc --video-option quality=80 --audio-option bitrate=256000 first-scene.tsx output.mp4
```

MCP の `export_video` ツールと `@celesta.studio/exporter` も同じ名前を受け取ります。`"muxer": "avfoundation/mp4"`、`"videoEncoder": { "id": "avfoundation/hevc", "options": { "quality": 80 } }` のように指定します。

## Windows の Media Foundation コンポーネント

Windows 版のアプリには `mediafoundation` メディアプラグインも同梱されています。Windows 自身の Media Foundation で（Windows が GPU の映像エンコーダーを使えるときはそれを使って）H.264、HEVC、AAC をエンコードします。マルチプレクサーは持たず、エンコーダーはほかのプラグインのコンテナに書きます。コンテナはいつもどおり出力の拡張子で決まり（`.mp4` なら `ffmpeg/mp4`、`.mov` なら `ffmpeg/mov`）、`--muxer` でも指定できます。H.264 は MP4 の既定エンコーダーになり、ユーザーが追加した x264 より優先されます。マルチプレクサーと AAC の既定は FFmpeg のままです。それ以外のコンポーネントは、`--video-encoder` と `--audio-encoder` や書き出しプリセット（`"video": { "component": "mediafoundation/hevc" }`）で名前を指定したときだけ使われます。`--video-encoder mediafoundation/hevc` だけを指定すると、Media Foundation の HEVC を `ffmpeg/mp4` に `ffmpeg/aac` と一緒に書きます。アプリの書き出しページでも、映像と音声のエンコーダーの中に表示されます。このプラグインは Windows 専用で、macOS と Linux にはありません。

| コンポーネント | 種類 | 書き出すもの |
| --- | --- | --- |
| `mediafoundation/h264` | 映像エンコーダー | H.264 |
| `mediafoundation/hevc` | 映像エンコーダー | HEVC（8 bit または 10 bit） |
| `mediafoundation/aac` | 音声エンコーダー | 44.1 kHz または 48 kHz の AAC |

NVIDIA GeForce RTX 4070 では、GPU の H.264 と HEVC のエンコーダーは、4K の作品を既定の設定の x264 の約 2 倍の速さで書き出しました。それぞれの既定の設定では、ファイルは x264 より約 15% 小さく画質はわずかに低く、1080p ではほぼ同じ大きさでした。Microsoft のソフトウェアエンコーダー（`hardware=false`）は GPU のものより時間がかかり、ファイルは x264 より 10〜54% 大きくなりました。

このリリースでの設定は次のとおりです（`--describe mediafoundation/hevc` でも確認できます）。

| コンポーネント | キー | 値（既定値） |
| --- | --- | --- |
| `mediafoundation/h264` | `profile` | `high`、`main`、`baseline`（`high`） |
| | `rateControl` | 品質一定の `quality`、平均ビットレートの `bitrate`（`quality`） |
| | `quality` | 0〜100、`rateControl=quality` のとき。大きいほど高画質・大容量で、0 は Microsoft のエンコーダーが受け付ける最低の 1 として扱います（70） |
| | `bitrate` | ビット毎秒、100000 以上、`rateControl=bitrate` のとき（8000000） |
| | `keyframeInterval` | 1〜1000、キーフレームの間隔の最大フレーム数（250） |
| | `bFrames` | `true` または `false`。フレームを並べ替えると圧縮率が上がります。デコードできないプレーヤー向けには無効にします（`true`）。Baseline では常に使いません |
| | `hardware` | Windows が GPU のエンコーダーを使えるときにそれを使う `true`、または Microsoft のソフトウェアエンコーダーを使う `false`（`true`） |
| `mediafoundation/hevc` | `rateControl`、`quality`、`bitrate`、`keyframeInterval`、`bFrames`、`hardware` | `mediafoundation/h264` と同じ |
| | `bitDepth` | Main の `8`、または Main 10 の `10`（`8`） |
| `mediafoundation/aac` | `bitrate` | `96000`、`128000`、`160000`、`192000` ビット毎秒のいずれか（`192000`） |

`bFrames` はフレームの並べ替えを求める設定で、NVIDIA のものなど並べ替えられないエンコーダーは、並べ替えずに映像を書きます。GPU のエンコーダーが指定した `rateControl` を受け付けないときは、Windows が挙げる次のエンコーダーを使い、最後は Microsoft のソフトウェアエンコーダーになります。Windows のソフトウェアの HEVC エンコーダーは Microsoft Store の HEVC ビデオ拡張機能に含まれていて 8 bit のみなので、10 bit の HEVC には GPU のエンコーダーが必要です。`bitDepth=10` と `hardware=false` を指定すると、エラーコード `component_unavailable` で失敗します。AAC は 16 bit のサンプルから、モノラルまたはステレオ、44.1 kHz または 48 kHz でエンコードします。ほかのレートでミックスする音声は 48 kHz でエンコードします。

`--loop` はこれらのエンコーダーでも使えます。先頭に入れた音声と、`mediafoundation/aac` が最初に入れる短い無音は、FFmpeg の AAC の遅延と同じく MP4 の edit list で隠します。色は FFmpeg と同じく、リミテッドレンジの BT.709 で、タグも付きます。Microsoft のソフトウェアエンコーダーは H.264 と HEVC のストリーム自体にこのタグを書かないので、プラグインが書き加えます。Windows にそのコーデックのエンコーダーがないときは、コンポーネントはこのコンピューターでは使えないと答え（`Media Foundation has no HEVC encoder on this system; install a GPU driver with one or the HEVC Video Extensions`）、指定するとエラーコード `component_unavailable` で失敗します。どれが使えるかは `--list-components --check` で確認できます。Media Foundation 機能がインストールされていない Windows Server や、Media Feature Pack がインストールされていない N エディションの Windows では、どれも使えません。

このプラグインには、MP4、MOV、M4A のファイルを読むデコーダー `mediafoundation/mediafoundation` もあります。FFmpeg のデコーダーが先に読むので、これが読むのは FFmpeg が読めないファイルだけです（`ffmpeg` プラグインをオフにしたときは、これらのファイルをすべて読みます）。色は Media Foundation 自身の変換によるため、HDR の動画は FFmpeg のデコーダーのようなトーンマッピングを通らず、見え方が異なることがあります。また、アルファチャンネルは破棄されます。

```sh title="Media Foundation で HEVC と AAC を書き出す"
& "C:\path\to\Celesta\Celesta-export.exe" --react --video-encoder mediafoundation/hevc --video-option quality=80 --audio-encoder mediafoundation/aac --audio-option bitrate=160000 first-scene.tsx output.mp4
```

MCP の `export_video` ツールと `@celesta.studio/exporter` も同じ名前を受け取ります。`"videoEncoder": { "id": "mediafoundation/hevc", "options": { "quality": 80 } }`、`"audioEncoder": { "id": "mediafoundation/aac", "options": { "bitrate": "160000" } }` のように指定します。AAC の `bitrate` は選択肢なので、MCP では文字列で渡します。
