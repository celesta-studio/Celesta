`@celesta-plugin/voicevox` は、VOICEVOX の音声合成に使った `AudioQuery` から、各モーラ・音素・間が WAV のどこにあるかを求め、その時刻から `LipSyncTrack` を作成します。ローカルの VOICEVOX Engine で台本全体を音声合成し、その音声をキャッシュすることもできます。会話のコンポーネント、WAV ベースのリップシンク、`LipSyncTrack` は `@celesta.studio/character` にあります。`@celesta-plugin/voicevox` のアダプタはこのパッケージから直接インポートしてください。`@celesta.studio/character` からは再エクスポートされません。SHAREVOX の音声には、このプラグインを基にした [@celesta-plugin/sharevox](/ja/docs/sharevox/) を、AivisSpeech には [@celesta-plugin/aivis-speech](/ja/docs/aivis-speech/) を使います。COEIROINK v2 は VOICEVOX の API を提供しないため、[@celesta-plugin/coeiroink](/ja/docs/coeiroink/) を使ってください。

> [!NOTE]
> **プラグインを追加する**
> `@celesta-plugin/voicevox` は Celesta の[プラグインレジストリ](/ja/docs/plugin-registry/)にある公式プラグインです。`celesta` コマンドでプロジェクトに追加すると、`celesta.config.json` に宣言し、`celesta.lock` にバージョンを固定してダウンロードします。
>
> ```sh
> celesta plugin add voicevox
> ```
>
> プラグインのバージョンは Celesta 本体に連動しています。プレリリース版の Celesta を使う場合は、`celesta plugin add voicevox@0.10.0-alpha.4` のようにプレリリースバージョンを明示してください（プレリリースを指定しない要件には一致しません）。デスクトップアプリは、信頼済みとして保存されたプロジェクト（`celesta.config.json` を持つプロジェクト）の `celesta.lock` を読み込み、固定されたバージョンを実行します。そのようなプロジェクトを開いたとき、ロックされたプラグインがまだダウンロードされていなければダウンロードの確認が表示されます。
>
> `@celesta.studio/voicevox` をインポートするコンポジションも引き続き動作します。Celesta はそのパッケージを同梱したまま、移行先のインポートと実行すべき `celesta plugin add` コマンドを警告で案内します。

ブラウザのプレイグラウンドには対応していません。

## 音声合成の情報に合わせて口を動かす

WAV の生成に使った `AudioQuery` を、速度や間の設定も含めてそのまま使ってください。トラックは `Dialogue` や `CharacterView` の `lipSync` に渡すか、`useLipSync()` で読み取れます。これらの関数は音声を合成せず、VOICEVOX サーバへの通信も行いません。`AudioQuery` を `voicevox.tsx` と同じフォルダに `voicevox-query.json` として保存し、以下の例の音声と口の画像は手元の素材に置き換えてください。

```tsx file=examples/voicevox.tsx title="voicevox.tsx"
```

## 台本から音声を合成する

`prepare()` の中で `prepareNarration(lines, options)` を呼ぶと、ローカルで起動中の VOICEVOX Engine を使って各台詞を音声合成します。`audio`、`lipSync`、`narration` を設定した台詞が返るため、そのまま `planDialogue()` に渡せます。Celesta はエンジンをインストールも起動もしません。たとえば `docker run --rm -p 127.0.0.1:50021:50021 voicevox/voicevox_engine:cpu-ubuntu24.04-latest` で先に起動してください。

```tsx
const lines = await prepareNarration([
  { id: 'intro', speaker: 'zunda', text: 'HPが1です。', spokenText: 'エイチピーがいちです。' },
  { id: 'reply', speaker: 'metan', text: '危ないわね。', expression: 'surprised' },
], {
  speakers: {
    zunda: { baseUrl: 'http://127.0.0.1:50021', styleId: 3 },
    metan: { baseUrl: 'http://127.0.0.1:50021', styleId: 2, query: { speedScale: 1.1 } },
  },
  cacheDir: './.celesta/voices',
});
plan = await planDialogue(lines, { fps: 30 });
```

音声はエントリファイルからの相対パスである `cacheDir` にキャッシュされます。読み上げる文（または `kana`）、`prosody`、スタイル、クエリの設定、合成のフラグ、`revision` のいずれかが変わった台詞だけを合成し直します。`spokenText` を変えずに字幕だけを修正したとき（`kana` のある台詞ではどの文を変えたときも）や、表情・順番・間を変えたときは、同じ音声を再利用します。キャッシュ済みの台詞はエンジンを使わずにディスクから読み込むため、台本が変わっていなければエンジンを止めたままプレビューや書き出しができます。エンジンのユーザー辞書、エンジン本体、音声モデルの変更はキャッシュからは検知できないため、変更したら `revision` を変えるか `refresh` を指定してください。`audio` を指定済みの台詞は合成しません。失敗すると、台詞・話者・失敗した段階（リクエスト前の `config`、`audio_query`、`accent_phrases`、`prosody`、`synthesis`、`write`）を示す `NarrationError` が投げられます。リポジトリの `packages/cli/examples/with-narration.tsx` が、実行できる 2 人の会話の例です。

| オプション | 用途 |
| --- | --- |
| `speakers` | 話者キーごとの音声設定です。`baseUrl`、`styleId`（エンジンの `GET /speakers` で確認）、省略可能な `query` 設定（`speedScale`、`pitchScale`、`pauseLengthScale` など）、`interrogativeUpspeak`、`katakanaEnglish`、`revision` を指定します。台詞の `voice` でその台詞だけ上書きできます。 |
| `cacheDir` | 各台詞の WAV と最終的なクエリの保存先です。既定値は `./.celesta/voices` です。 |
| `concurrency`、`timeout`、`signal` | 同時に合成する台詞の数（既定値 `2`）、エンジンへの各リクエストの制限時間（ミリ秒、既定値 `60000`）、中止に使う `AbortSignal` です。 |
| `revision`、`refresh` | すべての台詞のキャッシュを無効化するか、キャッシュに関係なく再合成します（`true` または台詞の ID のリスト）。 |

### アクセントとイントネーションを調整する

VOICEVOX エディタと同じように、台詞の `kana` でアクセントを指定し、`prosody` で読みの一部の音高と長さを調整できます。

```tsx
{ id: 'warn', speaker: 'zunda', text: '絶対に開けちゃダメなのだ！',
  kana: "ゼッタイニ'/アケチャ'/ダ'メナノダ",
  prosody: [
    { match: 'ゼッタイ', pitch: 0.3, length: 1.2 },   // 強調：高く、少し長く
    { match: 'ダメ', pitch: 0.2 },
    { match: 'ノダ', pitch: [0, 0.4], length: 1.5 },  // 語尾を上げながら伸ばす
  ] }
```

`kana` は VOICEVOX の AquesTalk 風記法で書いた台詞の読みです。指定すると、エンジンは `spokenText ?? text` の代わりにこれを読みます。

- `'` はアクセントのあるモーラの直後に付けます。すべてのアクセント句に 1 つ必要で、平板のアクセント句では最後のモーラの後ろに付けます（`ゼッタイニ'`）。`’` ではなく半角の `'` を使ってください。
- `/` でアクセント句を区切ります。`、` で区切ると間が入ります。
- モーラの前の `_` はそのモーラを無声化し、アクセント句の末尾の `？` は疑問文にします。

`text` は字幕のままです。Celesta は `kana` を更新せず、文と一致しているかも確認しません。`kana` のある台詞では、`spokenText` や `text` だけを変えてもキャッシュ済みの音声がそのまま使われます。それでも、読みの元になる文（`spokenText` または文字列の `text`）は残してください。文を変更したら、エンジンの新しい読みを元に `kana` を書き直します。合成済みの台詞の `narration.query.kana` には、エンジンが文から作った記法が入っているので（`kana` なしで一度合成すると確認できます）、それを元に書き換えるのが簡単です。

`prosody` は、エンジンが作ったモーラ（`kana` があればそこから作ったもの）を合成の前に調整します。各項目の `match` には読みの一部をカタカナで書きます。ひらがな、記法の記号、空白は無視されるので、`kana` からコピーした部分もそのまま使えます。表記は `query.kana` に表示されるエンジンの読みに合わせてください。長音は `ー` ではなく母音で（`ラアメン`、`ホントオ`）、助詞の「は」「を」は `ワ`・`オ`、「づ」は `ズ` と書きます。`pitch` は各モーラの音高に加算され、`[始点, 終点]` と書くと範囲内で直線的に変化します。`length` は各モーラの子音と母音の長さに掛ける倍率です。値はすべて相対値なので、スタイルを変えても調整の意図が残ります。一致はモーラ単位でだけ判定し（`チャ` の途中の `ャ` には一致しません）、アクセント句をまたいでもかまいません。2 回以上一致する場合は `nth` で何番目か（1 始まり）を指定するか、`'all'` ですべてを対象にします。`nth` がなければ台詞は `prosody` の段階で失敗し、メッセージに一致した箇所が並びます。同じモーラに複数の項目が当たると、音高は加算、長さは乗算されます。無声化したモーラ（音高 0）は無声のままです。リップシンクとタイミングは調整後の長さに合わせて動きます。

| 台詞のフィールド | 合成する台詞（`audio` なし） | `audio` を指定した台詞 |
| --- | --- | --- |
| `speaker` | 必須。`speakers` にあること | 任意 |
| `text` | 必須。`spokenText` も `kana` もなければ文字列であること | 必須 |
| `spokenText` | `text` が `<Span>` を含み `kana` がない場合は必須。`kana` がある場合は任意だが、読みの元として残すこと | 任意 |
| `kana`、`prosody`、`voice` | 任意 | 残せるが使われない（音声の作り方の記録になります） |

**@celesta-plugin/voicevox**

| API | 用途 |
| --- | --- |
| `prepareNarration(lines, options)` | 台本の音声を合成・キャッシュし、`planDialogue()` に渡せる台詞を返します。 |
| `lipSyncFromVoicevox(query, options?)` | `AudioQuery` を `LipSyncTrack` に変換します。先頭の無音も含め、WAV の開始時点が 0 秒です。 |
| `lipSyncFromVoicevox(timing)` | 計算済みのタイミングから同じトラックを作成します。口の動きとタイミングが食い違いません。オプションは `timingFromVoicevox` に渡してください。 |
| `timingFromVoicevox(query, options?)` | すべてのモーラ・音素・間・アクセント句について、WAV の開始からの秒数を返します。構造はクエリと同じで、`accentPhrases[i].moras[j]` が `accent_phrases[i].moras[j]` に対応します。発話に合わせてモーラをハイライトしたり、間で表情を変えたりするのに使えます。 |
| `voicevoxVowelShape(vowel)` | 音素を `a`/`i`/`u`/`e`/`o`/`closed` に対応付けます。大文字の無声化母音も同じ形になり、`N`、`cl`、`pau`、`sil` および未知の値は `closed` になります。 |

**タイミングの設定**

| API | 用途 |
| --- | --- |
| `frameRate` | 既定値は VOICEVOX の音素の時間刻みである `93.75` Hz です。丸めない場合は `null`、別のエンジンではその時間刻みを指定します。コンポジションの `fps` とは別の設定です。 |
| `interrogativeUpspeak` | 既定値は `true` です。疑問文の語尾上げを無効にして音声を合成した場合は `false` を指定してください。 |

このほか、`NarrationError`、`NarrationLine`、`NarrationProsody`、`NarratedLine`、`NarrationAsset`、`NarrationStage`、`PrepareNarrationOptions`、`VoicevoxVoice`、`VoicevoxVoiceSettings`、`VoicevoxQuerySettings`、`VoicevoxAudioQuery`、`VoicevoxAccentPhrase`、`VoicevoxMora`、`VoicevoxTiming`、`VoicevoxTimedAccentPhrase`、`VoicevoxTimedMora`、`VoicevoxTimedPause`、`VoicevoxTimedPhoneme`、`VoicevoxSpan`、`VoicevoxTimingOptions`、`VoicevoxLipSyncOptions` もエクスポートされます。`LipSyncTrack` は `@celesta.studio/character` からインポートします。
