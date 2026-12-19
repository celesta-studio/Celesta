この章では、ブラウザ、デスクトップアプリ、コマンドラインからコンポジションを動画ファイルに書き出す方法と、字幕ファイルの書き出し、描画に使う API の選び方を説明します。このセクションのほかの章では次の内容を説明します。

- [エンコーダーとプリセット](/ja/docs/export-settings/): エンコーダーと設定を選び、プリセットとして保存する。
- [ループ・GIF・音声・静止画](/ja/docs/export-formats/): 通常の MP4 以外の出力。
- [公開前の確認](/ja/docs/export-checks/): ラウドネス、点滅、コントラスト、テンポ。

## ブラウザから

[Web エディター](/ja/#playground)で TSX コンポジションを開くか編集し、**MP4 に書き出す**を選びます。ソース、プレビュー、書き出しは Celesta の React シーン評価器を使います。**メディアを追加**でローカルのメディアファイルを名前で追加できます。ブラウザには H.264 の WebCodecs 対応が必要で、音声を含める場合は AAC エンコードにも対応している必要があります。ブラウザのプレビューは無音ですが、書き出した MP4 には一定速度の音声クリップを含められます。文字の計測・自動調整（`TextBox`、`fitText`、`useFitText`、`measureText`、`useTextMetrics`）、PSD、プロジェクトのタイムライン、`prepare()`、外部インポート、音声のピッチ（`pitch` / `preservePitch`）、ネイティブ描画による出力には、インストールしたアプリまたは CLI を使ってください。

## アプリから

FFmpeg の構成のうち、アプリに同梱されているのは標準の `ffmpeg` のみです。
ProRes/MOV と WebM（VP9 と Opus）は追加ダウンロードなしで使えます。macOS 版には `avfoundation/h264`、Windows 版には
`mediafoundation/h264` も同梱されており、利用可能であればユーザーが追加した x264 より優先して
MP4 の既定の映像エンコーダーになります。Linux では対応する GPU とドライバーがあれば、
標準の `ffmpeg` で `ffmpeg/h264_nvenc` と `ffmpeg/h264_vaapi` を利用できます。
MP4 の自動選択では NVENC、次に追加配布のソフトウェアエンコーダー **ffmpeg-x264** を優先し、どちらも利用できない場合にのみ VA-API を候補にします。
自動選択された NVENC を開始できない場合は、ほかの互換エンコーダーを試します。
エンコーダーを明示した場合は切り替えません。
どの OS でも x264 を選ぶには `ffmpeg-x264/libx264` を明示してください。
詳しくは[追加コーデックのダウンロード](/ja/docs/media-plugins/#追加コーデックのダウンロード)を参照してください。

Ubuntu 22.04 でビルドした Linux CLI の tarball とレジストリの ZIP には libva 2.14 と libdrm が同梱されています。
新しいシステムドライバーは、同梱版より新しい libdrm を必要とする場合もあります。
新しいディストリビューションのドライバーが新しい libva ドライバー ABI を必要とする場合、VA-API は利用できないことがあります。
ABI に互換性があり、ドライバーが同梱 libva の Debian/Ubuntu 向け検索パスにない場合は、
`LIBVA_DRIVERS_PATH` にドライバーのディレクトリ（Fedora なら `/usr/lib64/dri`、
Arch Linux なら `/usr/lib/dri` など）を指定できます。ABI の不一致はこの設定では解消できません。
VA-API を利用できない場合は x264 または NVENC を使ってください。

保存済みの書き出し設定がない場合、書き出しページは既定のエンコーダーがインストールされている
コンテナを選びます。H.264 がインストールされていれば MP4、標準版のみの場合は ProRes/MOV で開きます。
インストールされている H.264 エンコーダーがこのコンピューターで動作しない場合
（Media Feature Pack のない Windows N など）は、使用できる次のコンテナで開き、
MP4 を選ばなかった理由と使えるようにする方法が **Preset** の下に警告として表示されます。
明示したパス、プリセット、前回の書き出しの形式はそのまま保持され、代わりに該当のエラーが表示されます。

タイトルバーの **Export**、または **File → Export…**（`⌘ Shift E`、`Ctrl Shift E`）で書き出しページを開きます。ページは左側の **Assets** パネルと入れ替わり、ビューア、右のドック、タイムラインはそのまま残るため、コンポジションを確認しながら設定できます。ページを閉じるには、もう一度 **Export** を押すか、パネルの閉じるボタン（×）を押すか、Escape キーを押します。選択した内容は保持されます。上から順に次の項目があります。

- **Preset**：Celesta の既定の設定を使う **None** に続いて、プロジェクトのプリセットが **This project**、自分のプリセットが **My presets** の下に並びます（[書き出しプリセット](/ja/docs/export-settings/#書き出しプリセット)を参照）。
- **Container**：ファイルを書くマルチプレクサーです。H.264 の動画なら **MP4 · FFmpeg**、透過動画なら **QuickTime · FFmpeg** か **WebM · FFmpeg**（[透過動画](/ja/docs/export-formats/#透過動画)を参照）、アニメーション GIF なら **GIF · Built-in**（[アニメーション GIF](/ja/docs/export-formats/#アニメーション-gif)を参照）、音声だけなら **M4A · FFmpeg**、**WAV · FFmpeg**、**MP3 · FFmpeg** のいずれか（[音声のみ](/ja/docs/export-formats/#音声のみ)を参照）を選びます。
- **Range**：**Whole composition**（全体）か、タイムラインで In と Out（`I` と `O`）を使って指定した開始・終了です。**Clear** で全体に戻せます。
- **Video** セクション：映像エンコーダーとその設定です。エンコーダーの分け方どおりにまとまって並びます。ほかの選択のときだけ効く設定は、その選択をするまで隠れています。使うことの少ない設定は **Advanced** の中にあり、最初は閉じています。
- **Audio** セクション：音声エンコーダーとその設定です。音声のない動画にするには **None** を選びます。最後に **Loudness** があり、**Off**、**Streaming (-14 LUFS)**、**Broadcast (-23 LUFS)** のいずれかで、サウンドトラックをラウドネスの目標値に合わせます（[配信・放送向けのラウドネス](/ja/docs/export-checks/#配信放送向けのラウドネス)を参照）。選んだ値はアプリを終了するまで保たれます。音声エンコーダーが **None** のときや、コンテナが音声を受け付けないときは、書き出しに音声が入らないので、**Loudness** は無効になり、音声を書き出さない旨の注記が表示されます。M4A のように音声だけを書くコンテナでは **None** は選べず、**Video** セクションには映像を書き出さない旨だけが表示されます。

コンポーネントには **ProRes (prores_ks) · FFmpeg** のように名前とプラグインが表示され、プロジェクトに付属するプラグインのものには **(project)** が付きます。ページを開くと、Celesta は各メディアプラグインに、どのコンポーネントがこのコンピューターで使えるかを問い合わせます。応答が返るまでは **Checking…** と表示され、使えないものは一覧に残りますが選択できず、理由が添えられます。まったく応答できなかったプラグインには、次にページを開いたときに再度問い合わせます。ページは、プロジェクトに既定のプリセットがあればそれで、なければ前回書き出したときの選択で、それもなければ `.mp4` の既定の設定（使えなければ上記のとおり次に使えるコンテナ）で開きます。読み込めないプリセットファイルがあると、**Preset** の下にそのファイル名と問題点が表示され、そのプリセットは一覧に出ません。

**Container** を変えると、ページで選んだエンコーダーや、選んだプリセットが指定しているエンコーダーは、新しいコンテナが受け付ければ設定ごと残ります。それ以外のエンコーダーは新しいコンテナの既定に替わるので、**MP4** から **QuickTime** に変えると、`.mov` に書き出すときと同じく ProRes 4444 と PCM 音声になります。**None** にした音声はオフのままです。IVF のように音声を受け付けないコンテナのせいで外れただけの音声は、次に音声を受け付けるコンテナを選ぶと戻ります。同じように、M4A や WAV のように音声だけを書くコンテナの間は、選んだ映像エンコーダーは脇に置かれ、それを受け付ける次の動画コンテナを選ぶと戻ります。**None** にした音声は、音声が必要なこれらのコンテナでは有効に戻ります。

ページ下部の **Export…** を押すか、ページで Enter キーを押して、保存先を選びます。保存パネルにはコンテナの最初の拡張子が入っており、コンテナが書かない拡張子を付けた名前はその拡張子に置き換わります。保存先を決めるとエディターは編集の画面に戻り、進捗はステータスバーに表示されます。バーと、描画した割合とフレーム数、描画の速さ、描画の残り時間が `42%  252/600  31.5 fps  0:11 left` のように並びます。速さと残り時間は、描画が始まって 1 秒たつと表示されます。開始中、音声のミックス中、Mux 中は進み具合を測れないため、バーが動き続け、ステータスバーにその段階が表示されます。ページを閉じても選んだ内容は残り、アプリを終了するか、別のプロジェクトを開くか、JSON プロジェクトやプラグインを再読み込みするまで、次に開いたときもそのままです。保存パネルを開いている間は、プロジェクトを開くことも、JSON プロジェクトやプラグインを再読み込みすることもできません。先に保存パネルを閉じてください。React エントリの再読み込みでは、ページはそのまま残り、保存パネルを開いている間も再読み込みできます。**Export…** は選んだ内容を自分のプリセットファイルにも記録します（[書き出しプリセット](/ja/docs/export-settings/#書き出しプリセット)を参照）。そのファイルに書き込めなかったときは **Problems** タブの **Export presets** に表示され、書き出しはそのまま進みます。タイトルバーの **Cancel export** でキャンセルできます。応答を待っているプラグインがあれば、それも止められます。書き出しが終わると、完了の通知にサウンドトラックのラウドネスが表示されます。書き出し中に出た警告と注記（プレビューしていないフレームのフォントのフォールバックやプラグインの注記など）は、**Problems** タブに 1 つの項目として記録されます。それぞれ一度だけ、出た順に、コマンドラインの出力と同じ形で並びます。

**Save as preset…** は、ページで選んだ内容に名前を付けて、**This project** か **My presets** に保存します。まだ保存していないプロジェクトは、先に保存する必要があります。保存先に同じ名前のプリセットがあるとボタンは **Replace** になり、そのプリセットを置き換えます。名前入力欄で Enter キーを押しても保存できます。一方、**Export…** は常に書き出しを実行します。保存したプリセットは **Preset** で選んだときと同じく選択された状態になるため、そのあと **Container** を変えてもそのエンコーダーが残ります。**Export…** と同じく、確認中や設定が正しくないあいだは保存できず、その理由が表示されます。プリセットを選ぶと、そのコンテナ、エンコーダー、設定が入ります。そのあとでどれかを変えると、**Preset** は **None** に戻ります。古いバージョンのプラグインで保存したプリセットには、プラグインにもうない設定や、もう受け付けない値、なくなったコンポーネントが含まれていることがあります。ページはその設定を外すか、設定の既定値か既定のコンポーネントを使い、変えた内容をそれぞれ **Preset** の下に表示します。前回書き出したときの選択も同じように確かめ、その警告が前回の書き出しによるものであることをページに表示します。

## コマンドラインから

ディスプレイのない Linux で `celesta` に PATH が通っている場合は、`first-scene.tsx` があるプロジェクトフォルダで次のコマンドを実行します。

```sh title="React コンポジションの確認と書き出し"
celesta info --react first-scene.tsx --json
celesta export --react first-scene.tsx --frame 0 frame.png
celesta export --react first-scene.tsx output.mov
```

Linux の Docker イメージでは、これらのサブコマンドをイメージ名の直後に指定します。[Docker で統合 CLI を使う手順](https://github.com/celesta-studio/Celesta/blob/main/packaging/linux/README.md#unified-cli)も参照してください。

`celesta info` は描画せずにサイズ、フレームレート、長さ、React コンポジションを表示します。`celesta export` には `--list-components --check` を含め、単体のエクスポーターと同じ引数を渡せます。`celesta-exporter` と Docker イメージの既定のエントリポイントも、従来の引数のまま使えます。

書き出す前に `celesta doctor --json` を実行すると、Node.js、配置済みの React ランタイム、グラフィックスアダプタを確認できます。特定のソースと出力を確認するには、両方を指定します。

```sh title="ディスプレイのない環境で描画できるか確認"
celesta doctor --json --react first-scene.tsx --frame 0 frame.png
celesta doctor --json --react first-scene.tsx --from 0 --to 1 output.mov
```

ソースを指定すると、プロジェクトの `celesta.lock` に従って、実際に使用するメディアコンポーネントで描画します。一時出力は破棄され、指定した出力ファイルは作成も上書きもしません。動画ではコンポジション全体を確認するため、必要に応じて時間範囲を指定してください。JSON プロジェクトには Node.js は不要です。JSON モードでは `schemaVersion: 1`、全体の `status`、`checks.node`、`checks.graphics`、`checks.output` を含むレポートを 1 件出力します。各チェックの状態は `ok`、`error`、`skipped` のいずれかで、エラーには機械処理用の `code` が付きます。失敗時の終了コードは 0 以外です。

描画に失敗した場合は、必要なコーデックプラグインや単一フレームの指定方法など、診断に合った案内が `checks.output.hint` に入ることがあります。ディスプレイのない Linux 環境で `XDG_RUNTIME_DIR` が未設定の場合、`doctor` は専用の一時ディレクトリを使います。設定済みのディレクトリは変更しません。

アプリに同梱される単体のコマンドラインエクスポーターを使う場合は、OS に合ったコマンドを選んでください。

::::tabs[書き出しを行う OS]{default="macOS"}
:::tab[macOS]

以下は Celesta を `/Applications` にインストールした場合の例です。別の場所ならパスを変更してください。

```sh title="React コンポジションを書き出し"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react first-scene.tsx output.mp4
```

:::
:::tab[Windows]

PowerShell を使います。`C:\path\to\Celesta` を Celesta のインストール先または展開先に置き換えてください。インストーラーは Celesta を PATH に追加しません。

```sh title="React コンポジションを書き出し"
& "C:\path\to\Celesta\Celesta-export.exe" --react first-scene.tsx output.mp4
```

:::
::::

出力の拡張子で書き出すファイルの種類が決まります。`.mp4` は H.264 映像と AAC 音声、`.mov` と `.webm` は透過動画（[透過動画](/ja/docs/export-formats/#透過動画)を参照）、`.gif` はアニメーション GIF（[アニメーション GIF](/ja/docs/export-formats/#アニメーション-gif)を参照）、`.m4a`、`.wav`、`.mp3` は音声のみ（[音声のみ](/ja/docs/export-formats/#音声のみ)を参照）、`.png`、`.jpg`、`.webp` は静止画（[静止画とコンタクトシート](/ja/docs/export-formats/#静止画とコンタクトシート)を参照）です。既存の出力ファイルを置き換えるには `--overwrite` を追加します。`--from` と `--to` で時間範囲を指定できます。

::::tabs[書き出しを行う OS]{default="macOS"}
:::tab[macOS]

```sh title="最初の 1 秒を書き出し"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --from 0 --to 1 --react first-scene.tsx section.mp4
```

:::
:::tab[Windows]

```sh title="最初の 1 秒を書き出し"
& "C:\path\to\Celesta\Celesta-export.exe" --from 0 --to 1 --react first-scene.tsx section.mp4
```

:::
::::

スクリプトや AI エージェント向けには `--json` を追加します。進捗は表示されず、完了時に JSON を 1 行だけ出力します。状態、生成ファイル、警告、読み込み後のサイズ・fps・フレーム数、失敗時のエラーコードとメッセージが含まれます。生成ファイルのうち動画には `"muxer"`（`"ffmpeg/mp4"` など）、`"video"` と `"audio"`（エンコーダーの `"component"` と書き出したコーデック文字列の `"codec"`、たとえば `"avc1.64001F"`。音声のない動画では `"audio"` が、音声だけの `.m4a`、`.wav`、`.mp3` では `"video"` が `null`）、`"alpha"`（`true` または `false`）、マルチプレクサーが書いたすべてのファイルの `"files"` が付きます。音声のある動画には `"loudness"`（`"integratedLufs"`、`"truePeakDbtp"`、`--loudness` を付けたときは掛けたゲインの `"gainDb"`）も付きます。コンポーネントに関するエラーコードは、`unsupported_output`（出力の拡張子を書けるマルチプレクサーがない）、`component_unavailable`（コンポーネントがインストールされていないか、ここでは使えない。理由付き）、`incompatible_components`（マルチプレクサーがエンコーダーのコーデックを受け付けない）、`invalid_option`（エンコーダーにない設定や受け付けない値）、`unknown_preset`（その名前のプリセットがどのプリセットファイルにも組み込みにもない）、`invalid_presets`（プリセットファイルを読めないか、プリセットファイルではない）、`audio_required`（音声だけのファイルから音声を外そうとした）です。引数が拒否された場合は、状態とエラーのみです。

スクリプトが対応したい警告は `"codedWarnings"` にも入ります。各項目は安定したコード `"code"` と `"message"` を持ちます（該当がなければキーはありません）。`nondeterministic_render` は、コンポジションが描画中に `Math.random()` や、現在時刻を取得する `Date.now()` などの関数を呼び出したことを表します（[アニメーション](/ja/docs/animation/)を参照）。`rough_scenes` は、書き出した範囲にラフカットのシーン（`<Composition chapters>` で `status: 'rough'` のもの。[シーン・キュー・拍](/ja/docs/motion-toolkit/)を参照）があり、仮のカードのまま動画に入ったことを表します。代わりに書き出しを止めるには `--final` を付けます。このとき何も書き出さず、エラーコード `rough_scenes` で失敗します。MCP の `export_video` ツールと `@celesta.studio/exporter` も `final` を受け付け、`codedWarnings` を返します。

描画を初期化すると、テキスト出力の `graphics:` 行に、実際に選ばれたバックエンドとアダプタ名、ソフトウェア描画かハードウェア描画かが表示されます。最終的な `--json` の結果では、同じ情報が `graphics` に入ります（例：`{"backend":"vulkan","adapter":"llvmpipe","software":true}`）。`--info` など、描画を初期化しないコマンドでは省略されます。

CLI の `--json` と MCP の `export_video` のどちらでも、`outputs` の字幕項目の `lang` は、出力パスに `{lang}` がなくても、前後の空白を取り除いた小文字のタグになります（例：`ja-JP` は `ja-jp`）。タグが未指定、空、または `und` のときは `lang` を省略しますが、ファイル名の `{lang}` には `und` が入ります。

ソースビルドを使う場合は、[開発者向け手順](/ja/docs/build-from-source/)に対応する Cargo コマンドがあります。

コマンドラインでの書き出しオプションは、`celesta-exporter --help`（デスクトップ版では `Celesta-export --help`）で確認できます。`celesta-react-render` は Celesta が React コンポジションを評価するための補助コマンドで、`celesta-mcp` は標準入出力を通じて MCP クライアントと通信するサーバです。どちらも `--help` と `--version` ではプロトコル通信を開始しません。React の補助コマンドでこれらのオプションを使えるのは npm パッケージの `celesta-react-render` ラッパーだけです。デスクトップアプリが直接起動する内部用の `dist/cli.js` では使えません。

時刻は秒数、`MM:SS.mmm`、`HH:MM:SS.mmm` の形式で指定できます。指定した範囲は、先頭を `00:00` とする新しい動画として書き出されます。

## 字幕ファイル

SRT や WebVTT の字幕ファイルは、`import` してから `parseSubtitles()` で読み込みます。結果は `{ from, durationInFrames, text }` の配列で、`Sequence` にそのまま渡せる形です。BOM、CRLF、複数行の字幕、`,` と `.` のどちらで区切ったミリ秒にも対応し、`<i>` などのタグは取り除きます。

```tsx title="SRT の字幕を描く"
import { Sequence, Subtitles, Text, parseSubtitles } from '@celesta.studio/react';
import captions from './captions.srt';

const cues = parseSubtitles(captions, { fps: 30 });

// コンポジションの中で
<Subtitles cues={cues} />
{cues.map((cue, index) => (
  <Sequence key={index} from={cue.from} durationInFrames={cue.durationInFrames}>
    <Text x={960} y={960} anchorX={0.5} anchorY={0.5}>{cue.text}</Text>
  </Sequence>
))}
```

`--subtitles` を付けると、動画と一緒に字幕ファイルを書き出します。拡張子が `.srt` なら SRT、`.vtt` なら WebVTT です。`<Subtitles>` で宣言した字幕と `<Dialogue>` の台詞が、表示されている間の時刻で入ります。`--from`/`--to` と組み合わせると、字幕の時刻も区間の開始を 0 として詰め、区間の外にはみ出す部分は切ります。

`'film.{lang}.srt'` のようなパスを指定すると、言語ごとに字幕ファイルを書き出します。`{lang}` のないパスに書き出せるのは 1 言語だけです。どちらの場合も、言語タグは前後の空白を除いて小文字にし、未指定または空のタグは `und` として扱います。字幕ファイルの出力先が重複する場合は、動画ファイルを出力先に保存したり既存の字幕を置き換えたりする前に失敗します。MCP の `export_video` で字幕だけを書き出す場合は `output` を省略し、`loudness`、`truePeak`、`peakHandling` は指定できません。

::::tabs[書き出しを行う OS]{default="macOS"}
:::tab[macOS]

```sh title="字幕ファイルも書き出す"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react first-scene.tsx output.mp4 --subtitles output.srt
```

:::
:::tab[Windows]

```sh title="字幕ファイルも書き出す"
& "C:\path\to\Celesta\Celesta-export.exe" --react first-scene.tsx output.mp4 --subtitles output.srt
```

:::
::::

時刻付きのデータを自分で書き出すときは `formatSubtitles(cues, { fps, format: 'srt' })` を使います。

## React ワーカー数を指定する

React コンポジションの動画を GPU で書き出すときは、複数の Node.js ワーカーでフレームを評価し、元の順序で書き出します。既定では 1 ワーカーで開始し、フレーム評価待ちで描画が繰り返し遅れる場合にワーカーを追加します。上限は利用可能な論理 CPU 数から 2 を引いた値を 1〜6 に収めた数で、書き出すフレーム数を超えません。`--react-workers N` でワーカー数を固定でき、`--react-workers 1` なら単一のランタイムを使います。各ワーカーはエントリを読み込み、個別に `prepare()` を実行します。アニメーションは前のフレームの状態に依存させず、フレーム番号や時刻から計算してください。ソフトウェア描画、静止画、音声のみの書き出しでは、単一のランタイムを使用します。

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

> [!NOTE]
> **書き出しの前に**
> MP4 は H.264 映像と AAC 音声です。MOV と WebM については[透過動画](/ja/docs/export-formats/#透過動画)を参照してください。幅・高さは 0 でない偶数にしてください。書き出し中は、参照しているすべてのローカルメディアファイルを利用可能な状態にしておいてください。
