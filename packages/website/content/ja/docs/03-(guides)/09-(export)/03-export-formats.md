Celesta は通常の MP4 のほかに、つなぎ目なく繰り返し再生できる動画、アニメーション GIF、音声だけのファイル、背景が透明な動画、静止画を書き出せます。

## 繰り返し再生する動画

Shorts や TikTok は動画を繰り返し再生します。最後のフレームが最初のフレームへつながる動画では、`--loop` を付けて音もつながるようにします。AAC のエンコーダーは無音からエンコードを始めるため、付けないと最初のフレームのキックなどの立ち上がりが約 10 ms にじみ、繰り返すたびにそれが再生されます。`--loop` を付けると、エンコーダーは先にサウンドトラックの末尾をエンコードし、その分は MP4 の edit list で隠します。音声の長さは映像とちょうど同じままです。サウンドトラック自体はループしている必要があり、末尾からはみ出す響きは先頭に重ねておきます。`--loop` はどの動画にも付けられます。MP4 と MOV はその分を隠し、WebM のようにそれを隠せないマルチプレクサーでは `--loop` は何も変えません。`.mov` の PCM 音声にはエンコーダーの遅延がないので、付けなくてもつながります。

::::tabs[書き出しを行う OS]{default="macOS"}
:::tab[macOS]

```sh title="繰り返し再生する動画を書き出す"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --loop first-scene.tsx loop.mp4
```

:::
:::tab[Windows]

```sh title="繰り返し再生する動画を書き出す"
& "C:\path\to\Celesta\Celesta-export.exe" --react --loop first-scene.tsx loop.mp4
```

:::
::::

## アニメーション GIF

出力を `.gif` にすると、README や投稿に載せる短いループ向けのアニメーション GIF を書き出します。Celesta が組み込みのエンコーダー `builtin/gif` とマルチプレクサー `builtin/gifFile` で自分で書くので、メディアプラグインは要りません。GIF には音声がないため、サウンドトラックは含まれず、`--loudness` を付けると音声がない旨の警告が出ます。アプリでは書き出しページの **Container** で **GIF · Built-in** を選び、設定は **Video** セクションにあります。

```sh
Celesta-export --react loop.tsx loop.gif
Celesta-export --react loop.tsx loop.gif --video-option scale=50 --video-option frameRate=25
Celesta-export --react badge.tsx badge.gif --video-option transparent=true
```

| 設定 | 値 | 既定 |
| --- | --- | --- |
| `frameRate` | `source`、`50`、`30`、`25`、`24`、`20`、`15`、`12`、`10`、`5` | `source`：50 fps まではすべてのフレーム、それを超えると 2 枚（3 枚…）に 1 枚 |
| `scale` | 1〜100（%） | 100 |
| `palette` | `global`（GIF 全体で 1 つ）、`frame`（フレームごと） | `global` |
| `colors` | 2〜256 | 256（うち 1 色は透明用） |
| `dither` | `true`、`false` | `true`（Floyd–Steinberg） |
| `plays` | 0〜65536（0 で無限ループ） | 0 |
| `transparent` | `true`、`false` | `false` |

- GIF はフレームの長さを 1/100 秒単位で持ち、ブラウザは 2/100 秒より短いフレームを 10/100 秒で再生します。そのため GIF は最大 50 fps で、前のフレームから 2/100 秒未満のフレームは残しません。表示時間は各フレームの時刻で丸めるので、30 fps では 3/100 秒と 4/100 秒が交互になり、GIF の長さはコンポジションと同じになります。
- 前のフレームと同じフレームは前のフレームにまとめられます（そのぶん長く表示されます）。`palette=global` では各フレームに変わった矩形だけを保存するので、動かない背景はほとんど容量を使いません。`palette=frame` では各フレームを丸ごと保存します。変わっていないピクセルでも、フレームごとのパレットでは前のフレームと違う色になるためです。
- フレームの色がパレットに収まる数ならその色をそのまま使い、収まらなければパレットをピクセルから学習します（NeuQuant）。`palette=global` はフレーム間で色が安定し、ファイルも最小になりますが、最後まですべてのフレームをメモリーに保持します。`palette=frame` はフレームを来た順に書き、色が変わっていくシーンに向きます。
- `scale` はコンポジションに対する GIF の大きさです（等倍で描画してから縮小します）。GIF の一辺は最大 65535 ピクセルです。
- `transparent=true` にすると、何も描かれていない領域が透明になります。GIF の透明は 1 bit なので、アルファが 128 未満のピクセルは透明、それ以外は不透明になり、柔らかい縁は硬くなります。このとき各フレームは前のフレームを消去し、フレーム全体が保存されます。
- 音声のない GIF では `--loop` は何も変えません。繰り返すかどうかは `plays` で決まります。
- GIF が長い・大きい（30 秒超、または全フレームで 1 億ピクセル超）とき、グローバルパレットが 1 GB を超えるフレームを保持するときは警告が出ます。`scale` や `frameRate` を下げるか、`--from` と `--to` で範囲を絞ってください。
- プリセットでもほかの出力と同じように指定できます：`{ "name": "README loop", "muxer": "builtin/gifFile", "video": { "options": { "scale": 50, "frameRate": "25" } } }`。`--describe builtin/gif` で設定の一覧が見られ、`--json` の結果の映像は `{"component": "builtin/gif", "codec": "gif"}` です。
- アニメーション WebP と APNG はまだ書き出せません。`.webp` と `.png` には引き続きフレームの指定が必要です。

## 音声のみ

出力を `.m4a`、`.wav`、`.mp3` のいずれかにすると、サウンドトラックだけを書き出します。書き出す範囲のコンポジションのミックスで、映像は入りません。`.m4a` は AAC（`ffmpeg/m4a` と `ffmpeg/aac`）、`.wav` は 24 bit PCM（`ffmpeg/wav` と `ffmpeg/pcm`。16 bit 整数や 32 bit 浮動小数点にするには `--audio-option format=s16le` か `format=f32le`）、`.mp3` は LAME でエンコードした固定 192 kbit/s の MP3（`ffmpeg/mp3` と `ffmpeg/libmp3lame`。ビットレートを変えるには `--audio-option bitrate=320000` のように指定し、上限は 320 kbit/s）です。フレームを描画しないので GPU は要らず、同じ長さの動画よりずっと短い時間で書き出せます。アプリでは書き出しページの **Container** で **M4A · FFmpeg**、**WAV · FFmpeg**、**MP3 · FFmpeg** のいずれかを選びます。

```sh
Celesta-export --react film.tsx soundtrack.m4a
Celesta-export --react film.tsx soundtrack.wav --loudness streaming
Celesta-export --react film.tsx narration.wav --from 10 --to 40 --subtitles narration.srt
Celesta-export --react film.tsx soundtrack.mp3 --audio-option bitrate=320000
```

- `--from` と `--to`、`--loudness`、`--true-peak`、`--peak-handling`、`--subtitles` は動画と同じように使えます。`--loop` を付けると、M4A の音声は MP4 と同じくサウンドトラックの末尾から始まります。WAV と MP3 は付けないときと同じに書き出します。
- MP3 の音声はサンプル単位で元のミックスと同じ長さです。エンコーダーの遅延と末尾の詰め物の長さを LAME タグに書くので、FFmpeg をはじめ、タグを読むプレーヤーはそれを除いて再生します。タグを読まないプレーヤーでは、前後に数十ミリ秒の無音が入ります。
- 音のないコンポジションは、コンポジションと同じ長さの無音として書き出し、警告を出します。
- `--audio-encoder none` はエラーコード `audio_required` で拒否されます。ファイルに映像がないので、映像エンコーダーや `--video-option` を指定しても拒否されます。プリセットの映像の設定は使われず、音声を外すプリセットでも音声は残ります。どちらも警告が出ます。
- `--frame`、`--frames`、`--every`、`--contact-sheet` は、音声だけのマルチプレクサーでは書き出せません。
- `--json` の結果では、そのファイルの `"video"` は `null` です。

## 透過動画

動画の形式は拡張子で決まります。`.mp4` は H.264 映像と AAC 音声です（[エンコーダーと設定を選ぶ](/ja/docs/export-settings/#エンコーダーと設定を選ぶ)を参照）。`.mov` は ProRes 4444（`yuva444p10le`）と 24 bit PCM 音声、`.webm` はアルファ付きの VP9（`yuva420p`、CRF 20）と 48 kHz の Opus 音声です。アプリでは書き出しページの **Container** で **QuickTime** か **WebM** を選びます。コマンドラインでは、書き出しのコマンド（[コマンドラインから](/ja/docs/export/#コマンドラインから)を参照）の出力を `overlay.mov` や `overlay.webm` にします。アルファを残すかどうかはエンコーダーが決めます。ProRes 4444 と VP9 は、`--video-option profile=hq` や `--video-option alpha=false` を指定しない限りアルファを残し、H.264 は残しません。

何も描かれていない領域だけが透明になるため、フレーム全体を覆うレイヤー（全面の背景など）があると出力は不透明になります。アルファはストレート（非乗算済み）で、色は BT.709（リミテッドレンジ）に変換されてタグ付けされます。

Celesta は[メディアプラグイン](/ja/docs/media-plugins/)でエンコードします。プラグインの FFmpeg のビルドに動画に必要なエンコーダーがない場合、または追加のエンコーダープラグインがない場合（H.264 はネイティブのエンコーダーか `ffmpeg-x264` が必要）、書き出しはエラーコード `component_unavailable` で、その理由とともに失敗します。メディアプラグインがない場合は、その拡張子を書けるマルチプレクサーがないため、プラグインのインストール方法のヒント付きで `unsupported_output` で失敗します。

リリースとレジストリの Linux 版 `ffmpeg-x264` 0.10.0 は、Ubuntu 22.04 x86-64 に付属するものより新しい glibc が必要です。利用できるバージョンが 0.10.0 なら、その環境で[ソースからプラグインをビルド](/ja/docs/build-from-source/)してください。

## 静止画とコンタクトシート

`--frame`/`--frames` で、0 から始まるフレーム番号を指定します。複数指定すると `check-000090.png` のような名前で保存されます。`--every N` は `--from`/`--to` の範囲（省略時は全体）から N フレームごとと最後のフレームを選びます。`--contact-sheet` を加えると、番号付きの一覧画像を作成できます。列数は `--columns`、各画像の幅は `--tile-width` で指定します。フレーム番号の直接指定は `--every`、`--from`、`--to` と併用できません。

画像の形式は拡張子で決まります。書き出すのは Celesta に組み込みの画像コンポーネントなので、静止画にはメディアプラグインは要りません。`.png` は可逆圧縮の PNG（`builtin/png`）、`.jpg` と `.jpeg` は JPEG（`builtin/jpeg`）、`.webp` は WebP（`builtin/webp`）で、後述の `lossless=true` を指定しない限り非可逆圧縮です。JPEG と WebP はファイルが小さく、サムネイルに向きます。`--quality` で品質を 1〜100（既定値 90）の範囲で指定でき、PNG には指定できません。既定では、フレームは MP4 と同じ不透明な背景の上に描くため、透過チャンネルを持たない JPEG でも失われるものはありません。PNG と WebP は、後述の `transparent=true` で透過を残せます。コンタクトシートは一辺 16384 ピクセルまでで、それより大きいものは描画前に `invalid_selection` で失敗します。WebP は一辺 16383 ピクセルまでのため、幅か高さが 16384 ピクセルの WebP のシートも、描画前に `invalid_option` で失敗します。

`--video-option key=value` で、動画のエンコーダーと同じように画像エンコーダーの設定を指定できます。設定は `--describe builtin/png` などで確認できます。

| コンポーネント | キー | 値（既定値） |
| --- | --- | --- |
| `builtin/png` | `compression` | `none`、`fastest`、`fast`、`balanced`、`high`。どれも可逆圧縮で、小さいファイルほど書き出しに時間がかかります（`balanced`） |
| | `depth` | `8`、または 16 bit の PNG の `16`（`8`）。コンタクトシートは 8 bit のみです |
| | `transparent` | `true` で背景を透明のままにします（`false`） |
| `builtin/jpeg` | `quality` | 1〜100、`--quality` と同じです（90） |
| `builtin/webp` | `lossless` | `true` で可逆圧縮の WebP にします（`false`） |
| | `quality` | 1〜100、`--quality` と同じです。可逆圧縮でないとき（90） |
| | `transparent` | PNG と同じです（`false`） |

品質は `--quality` か `--video-option quality=` のどちらか一方で指定します。`transparent=true` にすると、透過動画と同じように、何も描かれていない領域が透明のまま残ります。アルファはストレート（非乗算済み）で、フレーム全体を覆うレイヤーがあると画像は不透明になります。JPEG には透過チャンネルがないため、この設定はありません。コンタクトシートでは透明な領域がグレーの市松模様の上に表示され、シート自体は不透明です。

メディアプラグインは、ほかの画像形式や、これらの形式を書く独自のコンポーネントを追加できます。Celesta がそれを使うのは、`--muxer` と `--video-encoder` で名前を指定したときだけです。`builtin/image` のように 1 枚の画像を書き出すマルチプレクサーは 1 フレームまたはコンタクトシートに対応し、複数のフレームを書き出す場合は `builtin/imageSequence` のような連番用のマルチプレクサーが必要です。静止画には書き出しプリセットは使えません。`--preset`、`--preset-file`、プロジェクトの既定のプリセット、音声のオプションは動画にだけ適用されます。複数のフレームは 1 枚ずつ書き出すため、途中のフレームで失敗したり書き出しをキャンセルしたりしても、それまでに書き出したファイルは残ります。1 枚の画像は完成してから書き出すため、キャンセルすると何も残りません。MCP の `render_frames` と `contact_sheet` ツール、`@celesta.studio/exporter` の `exportStills` は、動画の書き出しと同じく `muxer` と `videoEncoder`（`{ "id": "builtin/webp", "options": { "lossless": true } }`）を受け取ります。`depth` のような選択式の設定は、文字列（`"16"`）で指定します。

::::tabs[書き出しを行う OS]{default="macOS"}
:::tab[macOS]

```sh title="指定したフレームを書き出す"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --frames 0,90 first-scene.tsx check.png
```

```sh title="コンタクトシートを書き出す"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --every 30 --contact-sheet --columns 4 --tile-width 320 first-scene.tsx sheet.png
```

```sh title="JPEG のサムネイルを書き出す"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --frame 90 --quality 85 first-scene.tsx thumbnail.jpg
```

```sh title="背景が透明な PNG を書き出す"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --frame 90 --video-option transparent=true first-scene.tsx overlay.png
```

:::
:::tab[Windows]

```sh title="指定したフレームを書き出す"
& "C:\path\to\Celesta\Celesta-export.exe" --react --frames 0,90 first-scene.tsx check.png
```

```sh title="コンタクトシートを書き出す"
& "C:\path\to\Celesta\Celesta-export.exe" --react --every 30 --contact-sheet --columns 4 --tile-width 320 first-scene.tsx sheet.png
```

```sh title="JPEG のサムネイルを書き出す"
& "C:\path\to\Celesta\Celesta-export.exe" --react --frame 90 --quality 85 first-scene.tsx thumbnail.jpg
```

```sh title="背景が透明な PNG を書き出す"
& "C:\path\to\Celesta\Celesta-export.exe" --react --frame 90 --video-option transparent=true first-scene.tsx overlay.png
```

:::
::::

`--debug-guides` を加えると、React コンポジションの `<DebugOverlay>` と `<DebugBounds>` を、プレビューと同じように静止画やコンタクトシートに描きます。動画の書き出しには描かれません。

::::tabs[書き出しを行う OS]{default="macOS"}
:::tab[macOS]

```sh title="コンタクトシートでセーフエリアを確かめる"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --every 30 --contact-sheet --debug-guides first-scene.tsx sheet.png
```

:::
:::tab[Windows]

```sh title="コンタクトシートでセーフエリアを確かめる"
& "C:\path\to\Celesta\Celesta-export.exe" --react --every 30 --contact-sheet --debug-guides first-scene.tsx sheet.png
```

:::
::::
