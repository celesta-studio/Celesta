Celesta は Remotion のようにパッケージに分かれています。コアの API は `@celesta.studio/react` から、それ以外はパッケージ列のパッケージからインポートします。乱数・ノイズ・数学ヘルパーは `@celesta.studio/math`（[ガイド](/ja/docs/math/)）、構文ハイライト付きコードは `@celesta-plugin/code`（[ガイド](/ja/docs/code/)）にあります。Celesta の TypeScript 宣言により、完全な props の型とエディタ補完を利用できます。

**レイヤー**

| API | パッケージ | 用途 |
| --- | --- | --- |
| `Composition` | `@celesta.studio/react` | `width`、`height`、`fps`、`durationInFrames` を設定します。任意の `lang` で既定のテキスト言語を、`fontFallback="loaded"` で OS のフォントより先に `<Font>` のフォントへフォールバックする挙動を指定できます。default export から 1 つだけ返してください。 |
| `Rect` | `@celesta.studio/react` | `width`、`height` と、任意の `fill`、`stroke`、`strokeWidth`、`cornerRadius` を持つ矩形を描画します。`dash`、`dashOffset`、`cap` で `stroke` を破線にできます。 |
| `Text` | `@celesta.studio/react` | 文字列・数値の子要素を `style` で装飾し、`maxWidth` で折り返します。任意の `lang` で言語を指定でき、`style.lang` がさらに優先されます。[テキストとフォント](/ja/docs/text-fonts/)を参照してください。 |
| `Group` | `@celesta.studio/react` | 子のレイヤーに共通の位置・拡大縮小・回転・スキュー・3D 回転（`rotationX`、`rotationY`、`perspective`）・不透明度を適用します。回転などの軸は自身の原点、または `originX` / `originY` で指定した点です。任意の `lang` で既定のテキスト言語を、`fontFallback` でフォントのフォールバック先を指定できます。また、`clip` で矩形、`mask` で任意の描画を指定して子の表示範囲を制限できます。[図形とレイアウト](/ja/docs/layout/)を参照してください。 |
| `Mask` | `@celesta.studio/react` | `Group` のマスクの解釈方法を設定します。`mode="luminance"` と `invert` を指定できます。 |
| `Image` / `Video` / `Audio` | `@celesta.studio/react` | `src` でローカルファイルや HTTP(S) のメディアを指定します。`Image` と `Video` は `width` と `height` で表示サイズを指定でき、片方だけなら縦横比を保ちます。[画像・動画・音声](/ja/docs/media/)を参照してください。 |
| `defineShader` | `@celesta.studio/shader` | WGSL のカスタムフィルタを定義します。パラメータを渡して呼び出し、結果を `shader` に渡します。 |
| `brightness`、`contrast`、`saturation`、`hue`、`grayscale`、`invert`、`tint`、`vignette` | `@celesta.studio/shader` | `shader` 配列でカスタムシェーダーと組み合わせて使える色補正フィルタです。同名の props としてどのレイヤーにも指定できます。[図形とレイアウト](/ja/docs/layout/)を参照してください。 |
| `pixelate`、`halftone`、`chromaticAberration`、`wave`、`noise`、`scanlines`、`zoomBlur`、`chromaKey` | `@celesta.studio/shader` | `shader` 配列に入れられるスタイライズエフェクトとクロマキーです。同名の props としてどのレイヤーにも指定できます。[図形とレイアウト](/ja/docs/layout/)を参照してください。 |
| `Font` | `@celesta.studio/react` | `src` でフォントファイルや Web フォントのスタイルシートを読み込み、`Text` で使えるようにします。[テキストとフォント](/ja/docs/text-fonts/)を参照してください。 |
| `PluginLayer` | `@celesta.studio/react` | コンテンツプラグインのプログラムが描画するレイヤーです。`plugin`（ID）、`assets`（名前付きファイル）、`data`（フレームごとの JSON）、`time`（既定は親シーケンスの時刻）を渡します。プラグインモジュール向けです。[プラグイン](/ja/docs/plugin-development/)を参照してください。 |
| `Scene3D` | `@celesta.studio/react` | 3D 空間を共有するレイヤーです（`width`、`height`）。子には 3D のプラグインレイヤーを置きます。子は 1 つの `camera` と同じ `lights` でまとめて描かれ（`shadows` と `blendSpace` も指定できます）、`position`・`rotation`・`scale` で配置されて、位置に応じて互いを隠します。`useScene3D()` は、コンポーネントが空間の中にあればそのキャンバスを、なければ `null` を返します。[複数のモデルを 1 つの空間に置く](/ja/docs/vrm/#複数のモデルを-1-つの空間に置く)を参照してください。 |

**時間と動き**

| API | パッケージ | 用途 |
| --- | --- | --- |
| `Sequence` | `@celesta.studio/react` | `from`（有限の数値、既定値 `0`）と任意の `durationInFrames`（`0` 以上。省略または `Infinity` で親の範囲の終わりまで）で子要素をフレームオフセット配置します。`NaN`・無限大・数値以外の `from` と、`NaN`・負の数・数値以外の `durationInFrames` はエラーになります。任意の `lang` で既定のテキスト言語を、`fontFallback` でフォントのフォールバック先を指定できます。 |
| `Loop` | `@celesta.studio/react` | `from` から `durationInFrames` フレームごとに、`times` 回または親の範囲の終わりまで子要素を繰り返します。周期ごとに子要素の時計・映像・音声が最初に戻ります。 |
| `FreezeFrame` | `@celesta.studio/react` | 子要素を、コンポジション全体の `frame` 時点（絶対フレーム）の状態で、音声なしで描画します。 |
| `MotionBlur` | `@celesta.studio/react` | フレームを中心に開いたシャッター（`shutterAngle`、既定値 `180`）の間の `samples` 時点（既定値 `8`）で子要素を描画し、平均化します。 |
| `Trail` | `@celesta.studio/react` | 子要素の下に、`lagInFrames` ずつ古く薄い複製を `copies` 個描画します。 |
| `Transition` | `@celesta.studio/transitions` | 親シーケンスの開始・終了に、フェード・スライド・拡大縮小を単独または組み合わせて適用します。 |
| `Series` / `computeSeries` | `@celesta.studio/react` | 長さ指定でシーンを連続して並べます。[シーン・キュー・拍](/ja/docs/motion-toolkit/)を参照してください。 |
| `defineScenes` / `Scenes` / `useScene()` / `sceneAt` | `@celesta.studio/react` | 名前付きチャプターを連続して並べ、現在のチャプターとその進捗を取得します。 |
| `ScenePlaceholder` | `@celesta.studio/react` | ラフ段階のシーンで表示される仮カードです。名前、`desc`、位置、長さを描画します。`<Scenes>` は `status: 'rough'` のエントリに対してこれを描画します。[シーン・キュー・拍](/ja/docs/motion-toolkit/)を参照してください。 |
| `SceneBoundary` / `SceneRenderError` | `@celesta.studio/react` | シーンを分離します。シーン内で例外が発生すると、プレビューではエラーカードを描画し、書き出しではそのシーン名を含む `SceneRenderError` で失敗します。`Scenes`、`Series`、`TransitionSeries` は各シーンをこれで囲みます。[シーンでエラーが起きたとき](/ja/docs/motion-toolkit/#シーンでエラーが起きたとき)を参照してください。 |
| `<Composition chapters>` / `listChapters` | `@celesta.studio/react` | エディターのプレビューで一覧表示し、シークできる名前付きの区間です。シーン一覧、台詞プラン、または単純な区間の配列から作成します。[シーン・キュー・拍](/ja/docs/motion-toolkit/)を参照してください。 |
| `TransitionSeries` / `computeTransitionSeries` | `@celesta.studio/transitions` | シーンの間をカット・クロスフェード・スライド・ワイプ・アイリス・クロックワイプ・ズーム・ディゾルブ・ぼかし・フリップ・キューブでつなぎ、重なりと全体の長さを計算します。[シーン・キュー・拍](/ja/docs/motion-toolkit/)を参照してください。 |
| `defineTransition` / `iris`、`clockWipe`、`zoom`、`dissolve`、`blur`、`flip`、`cube`、`crossfade`、`slide`、`wipe` | `@celesta.studio/transitions` | `TransitionSeries` 用のトランジションを関数で定義したり、組み込みトランジションのオプションを指定したりします。 |
| `Stagger` | `@celesta.studio/react` | 各子要素を前の子要素から一定フレーム遅らせて開始します。 |
| `progress` | `@celesta.studio/react` | フレームの区間を、イージング付きで `0`〜`1` にクランプした値に変換します。 |
| `useBeat()` / `beatAt` | `@celesta.studio/react` | BPM のテンポから拍・小節・パルスを取得します。 |
| `useCue()` / `cueAt` | `@celesta.studio/react` | `{ at, …data }` のリストから現在有効なキューを取得します。 |
| `TextReveal`, `useTypewriter()`, `typewriterFrames()`, `useCountUp()` | `@celesta.studio/text` | マスク付きの行表示、タイピング表示（各文字が表示されるフレームの取得を含む）、数値カウンターを提供します。 |
| `Camera` | `@celesta.studio/layout` | 大きなワールドの一部を、ズーム・回転・揺れ付きで映します。 |
| `Line` / `Polyline` / `Path` / `pointOnPolyline` | `@celesta.studio/shapes` | 線分・曲線・塗りつぶし図形を描画します。折れ線とパスは段階的に描画できます。 |
| `pointOnPath` / `tangentOnPath` / `measurePath` / `getLength` / `getPointAtLength` / `getTangentAtLength` | `@celesta.studio/shapes` | 曲線を含むパスコマンド上の位置・向き・長さを取得します。 |
| `interpolatePath` / `parseSvgPath` / `toSvgPath` | `@celesta.studio/shapes` | コマンドの異なるパス間のモーフィングと、SVG パスデータとの相互変換を行います。 |
| `Circle` / `Ellipse` / `Arrow` | `@celesta.studio/shapes` | 図形コンポーネントです。円は角を丸めた `Rect`、楕円と矢印は `Path` です。円と楕円は `Rect` と同様に配置します。 |
| `Triangle` / `Polygon` / `Star` / `Pie` / `Heart` | `@celesta.studio/shapes` | `Path` で描画する閉じた図形です。任意で角を丸められ、扇形の角度はアニメーションできます。 |
| `trianglePath` / `polygonPath` / `starPath` / `piePath` / `heartPath` | `@celesta.studio/shapes` | 同じ図形をパスコマンドとして返します。`Path` に渡したり変形したりできます。 |
| `interpolate` / `Easings` | `@celesta.studio/react` | フレームをイージング・外挿付きの値に変換します。`Easings.whip` は速いカメラ移動のホイップパン向けのイージングです。 |
| `interpolateColor` | `@celesta.studio/react` | フレームを `#RRGGBBAA` 形式の色に変換し、乗算済みアルファでブレンドします。 |
| `keyframes` | `@celesta.studio/react` | `keyframes(frame, keys, { fps? })` は、キー `{ frame, value, easing?, drift? }` の並びからそのフレームでの値を返します。値は数値または数値オブジェクトで、各区間には終点キーのイージングが適用されます。同じフレームにキーを 2 つ置くとカットになります。`drift` はホールド中の値を 1 秒あたりの変化率で動かし（`{ log }` は乗算）、`fps` が必要です。[アニメーション](/ja/docs/animation/)を参照してください。 |
| `frameKeyframes` | `@celesta.studio/react` | `frameKeyframes(keys, { fps, origin? })` は、フレーム番号から音量・再生速度・ピッチのキーフレームを作成します。時刻は親シーケンスの時計で `(frame - origin) / fps` 秒となり、`origin` の既定値は `0` です。音声のフェードなどに使えます。ブラウザでの書き出しは音量と再生速度のキーフレームに対応していますが、ピッチには対応していません。 |
| `spring` | `@celesta.studio/react` | 物理モデルで `0` から `1` に収束する値を返します。 |
| `useCurrentFrame()` / `useCurrentTime()` | `@celesta.studio/react` | 親シーケンスを基準にした現在のフレームまたは正確な時刻を返します。 |
| `useVideoConfig()` | `@celesta.studio/react` | コンポジション（またはシーケンス）のサイズ・フレームレート・長さを返します。 |
| `timecodeToFrame()` / `frameToTimecode()` | `@celesta.studio/react` | `MM:SS.mmm` 形式のタイムコードをフレーム番号に変換し、フレームを `HH:MM:SS:FF` 形式に整形します。 |

**キャラクター**

| API | パッケージ | 用途 |
| --- | --- | --- |
| `Assets` / `Character` | `@celesta.studio/react` `@celesta.studio/character` | キャラクターの立ち絵・表情・口パク用の口パーツ・字幕スタイルを宣言します。 |
| `CharacterView` | `@celesta.studio/character` | キャラクターの立ち絵を配置します。`expression`、`mouth`、`lipSync` を受け取ります。 |
| `DialogueSeries` / `planDialogue` | `@celesta.studio/character` | 音声の長さからタイミングを計算し、台詞のシーケンスを描画します。[キャラクターの台詞](/ja/docs/dialogue/)を参照してください。 |
| `importVoiceFolder` | `@celesta.studio/character` | 音声合成ツールが書き出した `.wav` と `.txt` の組を含むフォルダを台詞の列として読み込みます。[キャラクターの台詞](/ja/docs/dialogue/)を参照してください。 |
| `matchVoiceLevels` / `analyzeVoiceLevel` / `scaleVolume` | `@celesta.studio/character` | `prepare()` でローカルの WAV 音声を測定し、各台詞の音量に倍率を掛けて声の大きさをそろえます。[キャラクターの台詞](/ja/docs/dialogue/)を参照してください。 |
| `duckingVolume` / `speechIntervals` | `@celesta.studio/character` | `duckingVolume(plan, duck, { levels?, origin? })` は、台詞プランの音声に合わせて音量を下げる BGM 用の音量カーブを作成します。`matchVoiceLevels` の `report` を渡すと、実際に発話している区間に合わせて調整します。`speechIntervals(plan, { levels? })` はその発話区間を秒単位で返します。カーブは `<Audio duck>` と同じものです。 |
| `duckEnvelope` | `@celesta.studio/media-utils` | `duckEnvelope(intervals, duck, { origin? })` は、秒単位の区間から `<Audio duck>` と同じ既定値でダッキングカーブを音量キーフレームとして返します。`origin` は秒単位です（`duckingVolume` ではフレーム単位）。`duck.volume` でカーブ全体をスケーリングできます。 |
| `Dialogue` | `@celesta.studio/character` | 台詞を字幕として表示し、`audio` を再生して、有効な間の表情を変更します。台詞の途中のキュー時刻で表情を切り替えることもできます。 |
| `expressionAt` | `@celesta.studio/character` | 台詞の `expression`（表情名、または `{ at, expression }` のキュー）から、台詞内の指定時刻における表情を返します。 |
| `loadLipSync` / `useLipSync` | `@celesta.studio/character` | WAV 録音から口の形を生成し、現在の形を取得します。 |
| `paginateSubtitles` | `@celesta.studio/character` | 長い台詞の字幕を文字計測の結果から時間指定のページに分割します。明示的なセグメント対応があれば音声タイミングに合わせ、なければ近似で配分します。台詞には `subtitlePages` と `emphasis` を手動で指定することもできます。 |
| `loadDialogueLipSync` / `spokenTextOf` | `@celesta.studio/character` | 計画済みの台詞に、ローカルの WAV と `spokenText`（字幕の `text` とは別に実際に発話する内容）から波形ベースのリップシンクを付与します。 |
| `loadPsdPreset` | `@celesta.studio/character` | PSDTool の `.pfv` お気に入りから表示レイヤーを読み込みます。 |

**レイアウト・データ・ツール**

| API | パッケージ | 用途 |
| --- | --- | --- |
| `TextBox` / `fitText` / `useFitText` / `measureText` / `useTextMetrics` | `@celesta.studio/text` `@celesta.studio/react` | 組版後のテキストを計測したり、枠に収まるフォントサイズを選んだりします。[テキストとフォント](/ja/docs/text-fonts/)を参照してください。 |
| `emphasisContent` / `resolveEmphasis` / `sliceEmphasis` / `graphemes` | `@celesta.studio/text` | データとして渡したテキストの一部を、書記素クラスタ単位の範囲と色・太さで強調し、`<Span>` として描画します。 |
| `phrases` / `phraseBoundaries` | `@celesta.studio/text` | 日本語を、`lineBreak: 'phrase'` が 1 行に保つのと同じ BudouX モデルで文節に分割します。 |
| `useTextMeasurer` | `@celesta.studio/text` | `useTextMetrics()` が 1 つのテキストを計測するように、描画中に任意の数のテキストを計測します。 |
| `resolveTimedRanges` / `timedRangeAt` | `@celesta.studio/text` | 半開区間のフレーム範囲で表示する要素（字幕、字幕ページ）の空白・重なり・範囲外を検証し、指定フレームの要素を取得します。 |
| `FrameChrome` | `@celesta.studio/components` | 四隅のブラケット・タイトル・タイムコード・現在のチャプター・プログレスバーを、キャンバスサイズに合わせて画面の周囲に配置します。 |
| `PatternBackground` | `@celesta.studio/components` | ドット・格子・ストライプ、または独自のマークをキャンバスや指定領域いっぱいに繰り返して描画し、クリップします。フレームに合わせて動かせます。 |
| `Panel` | `@celesta.studio/components` | 背景・枠線・角丸・影を持つ指定サイズの枠です。子要素は余白の内側に配置され、任意で枠内にクリップできます。 |
| `Badge` | `@celesta.studio/components` | 計測したテキストのサイズに合わせた `Panel` 上のラベルです。テキスト前の装飾、`cornerRadius="pill"` による半円の両端、`maxWidth` での折り返しに対応します。 |
| `Counter` / `StatCard` / `formatNumber` | `@celesta.studio/components` | カウントアニメーションする数値を、固定のロケール（既定値 `'en-US'`）・小数桁・接頭辞 / 接尾辞・フォーマッタで整形して描画します。単独でも、ラベルと補足を載せたカードとしても使えます。 |
| `BarChart` / `Ranking` | `@celesta.studio/components` | 順番に伸びる横棒と、同じ進捗に合わせてカウントアップする数値を描画します。`Ranking` は順位を追加し、行がソート済みかどうかを明示します。 |
| `Callout` | `@celesta.studio/components` | 計測したタイトルと本文からサイズを決める注釈ボックスと、同じ座標系の対象点へ向かう直線または折れ線の矢印を描画します。[テキスト効果・カメラ・線](/ja/docs/text-camera-lines/)を参照してください。 |
| `CaptionTrack` | `@celesta.studio/components` | データのみで表示する時間指定の字幕です（`parseSubtitles()` のキューまたは独自の配列）。各フレームの字幕を帯に載せ、行数の上限まで折り返し、強調やフェードイン・アウトを適用します。`render` コールバックで描画方法を差し替えてもキューの時計は共通です。`highlight` は単語ごとのタイミングから発話中の語を色・背景帯・拡大で強調し、`paging` は語数・行数・文・間で区切ったページを順に表示します（日本語は文節単位で区切ります）。 |
| `MediaFrame` | `@celesta.studio/components` | 画像または動画（`kind` で指定）を `Panel` の枠内に contain / cover で収め、角丸・枠線・キャプションを付けます。動画の再生設定と音声はそのまま保たれます。[画像・動画・音声](/ja/docs/media/)を参照してください。 |
| `Motion` | `@celesta.studio/components` | 1 つの要素をフェード・移動・拡大縮小で登場させ、記述した状態を保持したあと退場させます。表示区間は親シーケンスの区間、または独自に指定した区間を使います。シーン同士のつなぎには `TransitionSeries` を使います。 |
| `TitleCard` | `@celesta.studio/components` | チャプター番号・キッカー・タイトル・副題を 1 つのブロックにまとめたタイトル画面です。キャンバスやセーフエリア内で、左・中央・右および上・中央・下に配置します。タイトルは明示的な改行を保ち、収まるまで縮小します。各要素は順番に、または同時に登場します。 |
| `LowerThird` | `@celesta.studio/components` | 名前と任意の肩書きを、テキストに合わせた帯とアクセントバーでキャンバスやセーフエリアの隅に表示するテロップです。長い行は折り返し、収まるまで縮小します。帯がスライドインしてから各行が続き、親シーケンスの終わりで退場します。 |
| `TypewriterText` | `@celesta.studio/components` | テキストを 1 文字ずつタイプ表示し、計測した組版位置に線またはブロックのキャレットを配置します。フォントを問わず、`\n` や折り返しにも追従します。 |
| `Center`, `SafeArea`, `Stack`, `Grid`, `Fit`, `LayoutBounds` | `@celesta.studio/layout` | 子のレイヤーを配置します。[レイアウトのヘルパー](/ja/docs/layout/)を参照してください。 |
| `preloadMedia` / `mediaDurationInFrames` | `@celesta.studio/media-utils` | `prepare()` 内でメディアの長さとサイズを読み込みます。 |
| `loadAudioSpectrum` / `useAudioSpectrum` / `spectrumAt` | `@celesta.studio/media-utils` | `prepare()` で音声ファイルを解析し、フレームごとの周波数帯と音量を取得します。[画像・動画・音声](/ja/docs/media/)を参照してください。 |
| `parseSubtitles` / `formatSubtitles` / `Subtitles` | `@celesta.studio/react` | SRT・WebVTT ファイルをフレーム単位のキューに読み込み、書き出します。`Subtitles` は `--subtitles` で書き出すキューを宣言します。[動画の書き出し](/ja/docs/export/)を参照してください。 |
| `DebugOverlay` / `DebugBounds` / `useDebugGuides()` / `useIsPreview()` | `@celesta.studio/debug` `@celesta.studio/react` | プレビューと `--debug-guides` を付けた PNG 書き出しで描画されるデバッグガイドです。動画書き出しには含まれません。 |

## 旧 JSON プロジェクト用 API

次の API は既存の JSON タイムラインとの互換性のために残っています。新しいコンポジションでは、React コンポーネントと通常の props を直接使えます。

**旧 JSON プロジェクト用 API**

| API | パッケージ | 用途 |
| --- | --- | --- |
| `loadProject`, `ProjectProvider`, `useProjectProperty` | `@celesta.studio/project` | JSON プロジェクトから値を読み込みます。 |
| `ProjectTimeline` / `ProjectTrack` | `@celesta.studio/project` | 対応する JSON プロジェクトのタイムライン全体、または 1 トラックを描画します。 |
| `registerComponent` / `defineProjectProperties` | `@celesta.studio/react` | JSON プロジェクトや Inspector でコンポーネント・プロパティを使えるようにします。 |
| `definePalettes` / `mix` / `alpha` / `contrastRatio` | `@celesta.studio/react` | 作品のパレットを役割（`ground`、`main`、`second`、`accent`）と派生色で定義し、`<Theme palette>` やパレットプロパティで使えるようにします（[ガイド](/ja/docs/data/#コードを変えずにパレットを切り替える)）。 |
