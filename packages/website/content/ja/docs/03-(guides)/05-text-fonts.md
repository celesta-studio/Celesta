## テキスト

`Text` の子は文字列、数値、`<Span>` 要素です。`style` で装飾します。

```tsx title="輪郭付きで折り返すキャプション"
<Text x={960} y={900} anchorX={0.5} anchorY={0.5} maxWidth={1400}
  style={{
    fontFamily: 'Hiragino Sans',
    fontSize: 64,
    fontWeight: 700,
    lineHeight: 80,
    align: 'center',
    fill: { type: 'solid', color: '#ffffff' },
    stroke: { paint: { type: 'solid', color: '#57456c' }, width: 8 },
  }}>
  Words that wrap onto a second line when they reach maxWidth.
</Text>
```

- `fontFamily` はインストール済み、または `<Font>` で読み込んだフォントのファミリー名です。デスクトップアプリと書き出しでは、選ばれたフェイスに `wght` 軸があれば、指定した `fontWeight` で描画します。軸の範囲外なら、範囲の最小値または最大値を使います。静的フォントでは、CSS と同様に最も近いウェイトを選びます。ネイティブレンダラーはその他の可変軸や `font-variation-settings` には対応していません。絵文字など不足する文字は別のインストール済みフォントにフォールバックします。JSON プロジェクトでは `font` 素材として同梱することもできます。
- `fontFamily` には CSS の総称ファミリー `sans-serif`、`serif`、`monospace`、`cursive`、`fantasy` も指定できます。大文字小文字は区別せず、単独でも、フォントスタックの中でも、`<Span>` でも使えます。デスクトップアプリと書き出しでは、それぞれをインストール済みのフォントで描画します。`sans-serif` は macOS では Helvetica、Windows では Arial、Linux では DejaVu Sans や Noto Sans、`serif` は Times、Times New Roman、DejaVu Serif など、`monospace` は Menlo、Consolas、DejaVu Sans Mono などです。警告が出るのは、どれもインストールされていない場合だけです。ブラウザのプレビューはブラウザ自身の既定フォントを使うので、グリフはコンピューターによって変わります。どこでも同じ見た目が必要なテキストでは `<Font>` でフォントを読み込んでください。`system-ui` などその他の総称名はファミリー名として扱います。
- `stroke` はグリフの縁取りです。配列を渡すと、白の内側と色付きの外側のような二重の縁取りを重ねられます：`stroke: [{ paint: outer, width: 14 }, { paint: inner, width: 7 }]`。各 `width` はグリフの輪郭からの太さなので、外側の縁取りほど大きい値になります。配列の順序は問いません。
- `lang` は `fontFamily` が省略された場合や文字が不足する場合のフォールバック言語を選びます。全体には `<Composition lang="ja-JP">` を設定します。子は `lang` を持つ最も近い `Composition`、`Group`、`Sequence` を継承します。字幕、プロジェクトタイムラインのテキスト、`useTextMetrics()`、`useFitText()`、コンポーネントのプレビューにも適用されます。これらのスコープはフレームごとに言語を変更でき、計測と描画は同じ値を使います。`<Text lang="zh-Hant">` は祖先より優先し、明示的な `style.lang` はさらに優先します。空の `lang` はシステムのロケールを選びます。`ja-JP`、`ko-KR`、`zh-Hans`、`zh-Hant`、`zh-Hant-HK` などに対応します。未設定時はシステムのロケールを使い、使用可能なグリフはインストール済みまたは同梱されたフォントによって決まります。ブラウザのプレビューでは、Canvas の言語選択に対応したブラウザで `lang` を適用します。

```tsx title="日本語を既定にして中国語のグループを配置"
<Composition width={1920} height={1080} fps={30} durationInFrames={90} lang="ja-JP">
  <Text>漢字とかな</Text>
  <Group lang="zh-Hant">
    <Text y={80}>繁體中文</Text>
    <Text y={160} lang="ko-KR">한국어</Text>
  </Group>
</Composition>
```

`prepare()` は `<Composition>` が描画される前に実行されます。計測時の言語は `measureText()` に `lang` として明示してください。例：`measureText('漢字とかな', { lang: 'ja-JP' })`。

未インストールのフォントファイルは `<Font>` で宣言します。相対パスの `src` はエントリファイルのフォルダから解決され、`fontFamily` はファイル名ではなく内部のファミリー名を使います。TrueType、OpenType、WOFF、WOFF2 に対応し、`src` は `http://` / `https://` の URL でも構いません。

```tsx title="エントリと同じフォルダのフォントを読み込む"
<Composition width={1920} height={1080} fps={30} durationInFrames={90}>
  <Assets>
    <Font src="./fonts/MPLUSRounded1c-Bold.ttf" />
  </Assets>
  <Text style={{ fontFamily: 'M PLUS Rounded 1c', fontWeight: 700, fontSize: 96 }}>
    Hello
  </Text>
</Composition>
```

`src` には Google Fonts の CSS リンクなど、Web フォントのスタイルシートも指定できます。`@font-face` のルールごとにフォントファイルを最大 1 つ読み込みます。`fontFamily` にはファイル内部のファミリー名ではなく、ルールの `font-family` を指定します。`font-family` のないルールは無視します。Celesta が対応する項目を含む最後の `src` を読み、その中で `format()` の指定が TrueType、OpenType、WOFF、WOFF2 のいずれかであるか、指定のない最初の `url()` を使います。EOT、SVG フォント、フォントコレクションと指定された項目や、Celesta が描画できない `tech()`（COLRv1 のカラーグリフなど）の付いた項目は読み飛ばします。そのような `url()` が `src` にないルールは、代わりにインストール済みのフォントで描画します。`local()` の項目を順に試し、フルネーム（`local("Hiragino Sans W6")` など）または PostScript 名（`local(HiraginoSans-W6)` など）が大文字小文字を区別せずに一致する、コンピューターにインストール済みの最初のフォントを使います。ファミリー名では検索しないため、`local("Hiragino Sans")` はどれにも一致しません。`local(Arial)` が一致するのは、Arial のレギュラーのフルネームも「Arial」だからです。どれもインストールされていなければ、そのルールは何も描画せず、文字は別のフォントにフォールバックします。デスクトップアプリと書き出しでは、これをフォントのフォールバック警告として表示します。`local()` の後に `url()` があればそちらを使うため、描画がコンピューターに左右されるのは、スタイルシートにダウンロードするファイルがない場合だけです。そのフォントがインストールされていないコンピューターで書き出すと、見た目が変わります。ブラウザのプレビューでは、ブラウザが独自の規則で名前を照合し、使えるインストール済みフォントを限ることがあります。Safari は OS に付属するフォントにしか一致させません。ブラウザと同じく、各ルールの `font-weight`、`font-style`、`unicode-range` で描画するものが決まります。Celesta の文字は斜体にならないため、ファミリーの中から正体のフェイスを斜体（oblique、italic）より先に選び、その中で、CSS のフォントマッチングと同じ向きに探して指定に最も近いウェイトのフェイスを使います。`font-weight: 100 900` のような範囲は、可変フォントを指定どおりのウェイトで描画します。残ったフェイスのうち、`unicode-range` がその文字を含み、フォントにその文字がある最後のルールで各文字を描画します。どれも描画しない文字は、別のウェイトのフェイスにその文字があっても、スタックの次のファミリー、または別のフォントにフォールバックします。スタイルシートのファミリーは、同じ名前のインストール済みファミリーを隠します。`font-family: "Hiragino Sans"; src: local(HiraginoSans-W8)` は 400 の文字でも W8 で描画します。デスクトップアプリと書き出しでは、スタイルシートのファミリーのフォントがどれもなければ、インストール済みのファミリーは使わずにフォールバックします。ブラウザのプレビューは読み込めなかったフェイスを登録しないため、ブラウザがインストール済みのファミリーで描画することがあります。`font-stretch` など、その他の記述子は無視します。ブラウザと違い、ファイルの読み込みに失敗しても次の項目は試しません。リンクに必要なウェイトをすべて含めてください。不足する場合は提供された最も近いウェイトで描画します。

スタイルシートの `url()` は、ブラウザと同じくスタイルシートの場所を基準に解決します。URL から読み込んだスタイルシートでは、相対的な `url()` は同じサイトの URL になり、クエリを付けたままダウンロードします。コンピューター上のスタイルシートファイルでは、相対的な `url()` を同じフォルダにあるファイルへの URL パスとして読みます。パーセントエスケープはデコードされるため `url(My%20Font.woff2)` は `My Font.woff2` を読み込み、`?v=2` や `#iefix` のようなクエリやフラグメントは無視します。このようなスタイルシートでは、`url(file:///Users/me/fonts/a.woff2)` のような `file:` URL でファイルを指定することもできます。プロトコル相対の `url(//host/a.woff2)` は引き継ぐスキームがないため読み飛ばします。

```tsx title="Google Fonts のファミリーを読み込む"
<Assets>
  <Font google="M PLUS Rounded 1c" weights={[400, 700]} subsets={['japanese']} />
</Assets>
<Text style={{ fontFamily: 'M PLUS Rounded 1c', fontWeight: 700, fontSize: 96 }}>
  こんにちは
</Text>
```

`google` は Google Fonts のファミリー名を 1 つ受け取り、`src` の代わりとして使います（どちらか一方を選んでください）。`weights` の既定値は `[400]` で、100〜900 の 100 刻みの静的ウェイトを指定できます。テキストで使用するウェイトをすべて列挙してください。`subsets` を省略すると、CSS2 API のリンクと同様に、そのファミリーが持つすべての文字体系を読み込みます。`subsets` を指定すると、`latin`、`cyrillic`、`japanese` などの Google Fonts の文字体系名でリクエストを絞り込めます（ラテン文字が利用可能な場合は含まれます）。これらのオプションは [Google Fonts CSS API](https://developers.google.com/fonts/docs/getting_started) を使用します。クライアントによっては、`subsets` の指定にかかわらず Google がすべての Unicode 範囲を返す場合があります。Celesta は複数のファイルに分割された日本語フォントを含め、返されたすべてのフェイスを読み込みます。可変ウェイト範囲を使う場合は、`src` に CSS URL を指定してください。Celesta のテキストは斜体にならないため、斜体フェイスが使われるのは正体フェイスを持たないファミリーに限られます。

日本語のフォントファミリーは多数のファイルに分割されており、その大半は動画で一度も描画されない文字を含んでいます。`text` を指定すると、渡した文字だけをウェイトごとに 1 つの小さなファイルとして読み込みます。

```tsx title="動画で描画する文字だけを読み込む"
const captions = ['字幕の組版を改善', '日本語の折り返し'];

<Assets>
  <Font google="Noto Sans JP" weights={[500, 700]} text={captions.join('')} />
</Assets>
```

文字は重複を除いてソートされるため、同じ文字を異なる順序で渡しても同じリクエストを再利用します。`text` に含まれない文字は `fontFamily` スタックの次のファミリー、またはシステムのフォールバックフォントで描画され、書き出し時にそのファミリーにグリフがない旨の警告が出ます。props やデータによって選ばれる文字列も含め、動画が描画するすべての文字列を含めてください。`text` は `subsets` と併用できず、1 文字以上を含める必要があります。

デスクトップアプリとエクスポーターは、スタイルシートと各フォントファイルの両方を既存のリモートアセットキャッシュに保存します。一度読み込みに成功したリクエストは、新しいプロセスを含め、以降の実行でオフライン動作します。`weights`・`subsets`・`text` を変更すると別のリクエストになり、初回利用時にネットワークアクセスが必要です。キャッシュ済みファイルの再検証は行いません。ブラウザのプレビューはブラウザの HTTP キャッシュを使うため、オフラインでの利用は保証されません。存在しないファミリーや利用できないウェイトは Google Fonts エラーとして報告され、ネットワーク障害は引き続きダウンロードエラーとなります。

`prepare()` 内での計測には、同じ URL ヘルパーを使います。

```tsx
import { googleFont, measureText } from '@celesta.studio/react';

export async function prepare() {
  await measureText('こんにちは', { fontFamily: 'Noto Sans JP', fontWeight: 700 }, {
    fonts: [googleFont('Noto Sans JP', { weights: [700], subsets: ['japanese'] })],
  });
}
```

### Google Fonts のライセンス

フォントはそれぞれ独自のライセンスを保持します。ダウンロードやキャッシュによって Celesta のライセンスに変更されることはありません。使用するファミリーのライセンスは [Google Fonts](https://fonts.google.com) または [Google Fonts リポジトリ](https://github.com/google/fonts) で確認してください。フォントファイルをプロジェクトやアプリケーションと一緒に再配布する場合は、該当するライセンスと著作権表示を含め、予約フォント名（Reserved Font Name）などの条件に従ってください。Celesta のキャッシュにはダウンロードしたフォントファイルと CSS のみが含まれ、ライセンスファイルは自動的に取得されません。レンダリングされた画像や動画にはフォントファイル自体は同梱されませんが、許可される用途についてはフォントのライセンスを確認してください。詳しくは Google の[フォントライセンスガイド](https://github.com/google/fonts/blob/main/cc-by-sa/knowledge/glossary/terms/licensing/content.md)を参照してください。

## 欧文と和文でフォントを分ける（和欧混植）

`fontFamily` にはフォントファミリー名の並び（フォントスタック）も指定できます。各文字は、並びの先頭から順に見て、その文字を持つ最初のフォントで描かれます。英数字は欧文フォント、かなと漢字は和文フォント、という組み方ができます。文字と、それに付く結合文字や異体字セレクターは、常に同じフォントで描かれます。

```tsx title="一行の中で欧文フォントと和文フォントを使い分ける"
<Composition width={1920} height={1080} fps={30} durationInFrames={90} lang="ja-JP">
  <Assets>
    <Font google="Inter" weights={[500]} />
    <Font google="Noto Sans JP" weights={[500]} subsets={['japanese']} />
  </Assets>
  <Text style={{ fontFamily: ['Inter', 'Noto Sans JP'], fontWeight: 500, fontSize: 64 }}>
    Celesta 0.5.0 で字幕の組版を改善
  </Text>
</Composition>
```

インストールも読み込みもされていないフォントファミリーはスキップします。ベースラインは、並びのうち使える最初のファミリーが決めます。そのため、和文を含む行と含まない行で行間が変わりません。並びのどのファミリーにもない文字は、`lang` に応じて選ばれる OS のシステムフォントにフォールバックします。既定では `<Font>` で読み込んだフォントはフォールバック先に選ばれないので、並びに加えるか、後述の `fontFallback` を指定してください。計測と折り返しも並びに従います。`<Code>` にも並びを指定できます（`style={{ fontFamily: ['JetBrains Mono', 'Noto Sans JP'] }}`）。`<Span style={{ fontFamily }}>` も並びを受け付けます。書き出し時は、並びのどのファミリーもインストールまたは読み込みされていないときに警告し、どのファミリーにもない文字がある場合はその文字を挙げて警告します。ブラウザのプレビューは並びを CSS の `font-family` リストとしてブラウザに渡します。そのため、並びのどのファミリーにもない文字は、書き出しと見た目が変わることがあります。

- `maxWidth` は単語の境界で折り返し、`align` はその幅の中に各行を配置します。`maxWidth` がない場合、`align` は最も長い行の幅の中に各行を配置します。文字列に `\n` を入れると任意の位置で改行できます。
- 日本語は通常、多くの文字の間で折り返すため「フレーム」のような単語も分かれます。禁則処理により「、」「。」などは行頭に来ません。スタイルに `lineBreak: 'phrase'` を指定すると、[BudouX](https://github.com/google/budoux) の日本語モデルで検出した文節の境界だけで折り返します。`lang` は現在フォールバックフォントの選択だけに使われます。文節が `maxWidth` より長い場合は通常どおり内部で折り返します。ブラウザのプレビューは `lineBreak` を無視し、空白でのみ折り返します。
- 単一行のテキストは見えるグリフを縦方向の基準にするので、`anchorY={0.5}` は見えない行ボックスではなく文字自体を中央に置きます。幅は送り幅なので、前後の空白も幅を持ちます。改行や `maxWidth` での折り返しで複数行になったテキストは、`measureText()` と同じ行ボックスを基準にします。
- `anchorY="baseline"` は最初の行のベースラインをアンカーにします。同じ `y` を持つテキストは、文字やサイズによらずベースラインが揃います。

### 読み込んだフォントにフォールバックする

`fontFallback="loaded"` を指定すると、`<Font>` で読み込んだフォントを OS のフォントより先に探します。並び（スタック）に毎回書く必要はありません。`fontFamily` のどのファミリーにもない文字は、`<Font>` を宣言した順に見て、その文字を持つ最初の読み込みフォントで描かれます。どれにもない文字だけが OS のフォントで描かれます。そのため、書き出す環境にインストールされたフォントによってグリフが変わることがなくなります。

```tsx title="和文を OS のフォントではなく読み込んだフォントで描く"
<Composition width={1920} height={1080} fps={30} durationInFrames={90} lang="ja-JP" fontFallback="loaded">
  <Assets>
    <Font google="JetBrains Mono" />
    <Font google="Noto Sans JP" subsets={['japanese']} />
  </Assets>
  <Text style={{ fontFamily: 'JetBrains Mono', fontSize: 64 }}>let 名前 = "値";</Text>
</Composition>
```

- `<Group>` と `<Sequence>` にも `fontFallback` を指定できます。子は `lang` と同じく最も近い指定を受け継ぎ、`style.fontFallback` がさらに優先します。既定は `'system'` です。
- `fontFamily`（テキスト自身か `<Span>` のもの）を指定したテキストにだけ効きます。指定のないテキストは OS の既定のフォントのままです。
- `prepare()` 内の `measureText()` と `fitText()` はコンポジションの外で動くため、`lang` と同じく、スタイルに `fontFallback: 'loaded'` を明示してください。
- 計測、折り返し、ベースラインも描画と同じ選び方に従います。
- 読み込んだフォントで描いた文字は、書き出し時に警告しません。どの読み込みフォントにもない文字は、これまでどおり報告されます。
- ブラウザのプレビューは、読み込んだファミリーを CSS の `font-family` リストの末尾に加えます。ブラウザはクラスタ単位ではなく文字単位でフォントを選ぶため、結合文字が元の文字と別のフォントで描かれることがあります。

## 文章の一部を強調する

`<Span>` は文章の一部の `fill`、`fontWeight`、`fontFamily`、`fontFeatures` を変えます。文章全体は一つの段落として組まれたままで、折り返し・揃え・計測も一つの段落として行われ、ベースラインは文章自身の文字が決める位置から動きません。`<Span>` は入れ子にでき、ウェイトの選び方はテキスト全体と同じです。

```tsx title="一つの段落の中で一語を強調する"
<Text style={{ fontSize: 48, fill: { type: 'solid', color: '#ffffff' } }}>
  速い、<Span style={{ fill: '#28A34A', fontWeight: 700 }}>カンタン</Span>、頼もしい。
</Text>
```

`<Span>` は `<Text>`、`<TextBox>`、`<TextReveal>`、`<Dialogue>`、`DialogueSeries` の台詞と、`useTextMetrics()`、`measureText()`、`useFitText()`、`fitText()`、`useTypewriter()` で使えます。タイプライター表示の文字数を `visibleCharacters` に渡すと、組版を変えずに装飾付きの文章をタイプライター表示できます。`<Span>` を返すコンポーネントはテキストの中では使えません。日本語・中国語・韓国語の文章で `<Span>` を使うときは `lang` を指定してください。`<Span>` はシェーピング（字形処理）を分割するため、言語の指定がないと、`<Span>` の隣の文字が別のフォントにフォールバックする場合があります。ブラウザのプレビューは `<Span>` ごとにそのフォントで描くため、`<Span>` の境目で書き出し結果とわずかに異なる場合があります。

## 合字などの OpenType 機能を切り替える

`fontFeatures` は、CSS の `font-feature-settings` と同じように、フォントの OpenType 機能を切り替えます。JetBrains Mono のようなコード用フォントは、`liga` と `calt` の機能で `===` や `->`、`!=` を一つの記号にまとめます。コードを書いたとおりに見せるときは、これらをオフにします。

```tsx title="合字を使わず、コードを書いたとおりに描く"
<Assets>
  <Font google="JetBrains Mono" weights={[400]} />
</Assets>
<Text style={{ fontFamily: 'JetBrains Mono', fontSize: 48, fontFeatures: { liga: false, calt: false } }}>
  {'a === b'}
</Text>
```

キーは `liga`、`calt`、`kern`、`zero`、`tnum`、`ss01` などの 4 文字の機能タグで、値は `true`、`false`、または代替グリフの番号（`salt: 2`）です。フォントにない機能を指定しても何も変わりません。タグや値の形式が正しくないとエラーになります。`<Span style={{ fontFeatures }}>` は文章の一部の機能を、単語の途中でも切り替えます。指定はタグごとにテキスト本体の指定へマージされます。計測も同じ機能の指定でシェーピングを行うため、計測した幅と描画した幅は一致します。`<Code>` はフォントの合字を有効にしたまま描きます。コードを書いたとおりに見せるときは、`style` に同じ `fontFeatures` を指定します。

ブラウザのプレビューは、`<Font>` で読み込んだフォント（ファイルから読み込んだものと、スタイルシートが `local()` で描画するもの）にだけ機能を適用し、`fontFeatures` を指定した文章がインストール済みのフォントをファミリー名で使う場合や `fontFamily` を指定していない場合はエラーになります。書き出しではインストール済みのフォントにも適用されます。

## 文字を測る・枠に収める

デスクトップアプリと CLI では、`prepare()` 内で非同期の `measureText(text, style, options)`、描画中に `useTextMetrics(text, style, options)` を使えます。どちらも `Text` と同じシェーピングで、幅、高さ、行数、ベースラインのメトリクス、グリフ位置を返します。折り返す幅は `maxWidth` で指定します。`prepare()` の時点では `<Font>` がまだマウントされていないため、`options.fonts` にフォントファイルを指定してください。フックは現在の言語設定と宣言されたフォントを引き継ぎます。

デスクトップアプリと CLI で利用できる `TextBox` は、`width`・`height` および任意の `maxLines` に収まるよう、`minFontSize` から `maxFontSize` の範囲でフォントサイズを選びます。`x` / `y` は枠の左上、`verticalAlign` は `top`・`middle`・`bottom` です。最小サイズでも収まらない場合の `overflow` は `clip`（既定）、`visible`、`error` から選べます。描画せずに調整後のスタイルと `fits` フラグを得るには、`prepare()` で `fitText()`、描画中に `useFitText()` を使います。

```tsx file=examples/fitted-text.tsx title="fitted-text.tsx"
```
