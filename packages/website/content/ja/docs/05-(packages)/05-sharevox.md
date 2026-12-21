`@celesta-plugin/sharevox` は、ローカルの SHAREVOX Engine で台本を音声合成して音声をキャッシュします。また、SHAREVOX の `AudioQuery` と、そこから合成された WAV から、各モーラ・音素・間が WAV のどこにあるかを求め、その時刻から `LipSyncTrack` を作成します。[@celesta-plugin/voicevox](/ja/docs/voicevox/) を基にしていて、使い方は同じです。このページでは違う点を説明します。会話のコンポーネントと `LipSyncTrack` は `@celesta.studio/character` にあります。

> [!NOTE]
> **プラグインを追加する**
> `@celesta-plugin/sharevox` は Celesta の[プラグインレジストリ](/ja/docs/plugin-registry/)にある公式プラグインです。`celesta` コマンドでプロジェクトに追加すると、`celesta.config.json` に宣言し、`celesta.lock` にバージョンを固定してダウンロードします。
>
> ```sh
> celesta plugin add sharevox
> ```
>
> プラグインのバージョンは Celesta 本体に連動しています。プレリリース版の Celesta を使う場合は、`celesta plugin add sharevox@0.12.0-alpha.1` のようにプレリリースバージョンを明示してください。レジストリには Celesta 0.12.0 から登録されています。まだリリースされていない変更を試すときは、リポジトリのチェックアウト先で `node scripts/plugins/build.mts externals/sharevox` を実行してビルドし、`Celesta-export` に `--plugin-dir externals/dist` を渡すか、そのフォルダを `CELESTA_PLUGIN_PATH` に追加してください。使う部分の `@celesta-plugin/voicevox` を含んでいるため、両方を追加する必要はありません。

ブラウザのプレイグラウンドには対応していません。

## SHAREVOX と VOICEVOX の違い

SHAREVOX Engine は VOICEVOX と同じ API を提供し、`AudioQuery` を同じ方法で合成します。どの音素の長さも、同じ 93.75 Hz のフレーム単位に丸められます。SHAREVOX 0.2.1 では、すべての話者で、話速 0.7〜1.5、疑問文の語尾上げのあり・なし、前後の無音を長くした場合、24000 Hz の出力のいずれでも、WAV の長さが `AudioQuery` から求めた長さとサンプル単位で一致しました。この WAV から組んだ字幕は音声と合います。違うのは次の点です。

| | SHAREVOX | `@celesta-plugin/sharevox` の扱い |
| --- | --- | --- |
| ポート | SHAREVOX アプリを開いている間、エンジンは `http://127.0.0.1:50025` で待ち受けます（VOICEVOX は 50021）。 | `baseUrl` のない話者は `http://127.0.0.1:50025` を使います。 |
| `pauseLength`・`pauseLengthScale` | SHAREVOX の `AudioQuery` にはなく、合成では無視されます。 | リクエストの前にエラーにします。間を長くするには台詞の `gap` を使うか、`speedScale` で台詞をゆっくりにしてください。 |
| `katakanaEnglish` | `/audio_query` が受け取りません。 | リクエストの前にエラーにします。英語の読みは `spokenText` にかなで書いてください。 |
| 間のあとの無音 | 一部の話者（0.2.1 のらごぱすブラック・らごぱすホワイト）は、間や先頭の無音の直後のモーラが 0.15〜0.35 秒の無音で始まります。`AudioQuery` だけから作った口は、声よりその分だけ早く開きます。 | WAV から声の始まりを求め、そこまで口を閉じたままにします。 |

`@celesta-plugin/voicevox` に `baseUrl: 'http://127.0.0.1:50025'` を指定しても SHAREVOX の音声を合成でき、字幕も合います。ただし、上の話者では間のあとで口が早く開き、間の設定は口の動きだけを変えて音声は変えません。SHAREVOX には `@celesta-plugin/sharevox` を使ってください。

## 台本から音声を合成する

`prepare()` の中で `prepareNarration(lines, options)` を呼ぶと、SHAREVOX Engine が各台詞を読み上げます。オプションは [VOICEVOX の prepareNarration](/ja/docs/voicevox/#台本から音声を合成する) と同じで、キャッシュも同じように働きます。キャッシュ済みの台詞は、エンジンを使わずにディスクから読み込みます。最初にプレビューする前に SHAREVOX アプリを起動してください。Celesta はエンジンのインストールや起動を行いません。スタイルの一覧はエンジンの `GET /speakers` で得られます（0.2.1 では、たとえば 21 がらごぱすブラック、14 が小春音アミ ノーマルv3 です）。台詞の `kana` と `prosody` による[アクセントとイントネーションの調整](/ja/docs/voicevox/#アクセントとイントネーションを調整する)も VOICEVOX と同じように使えます。SHAREVOX 0.2.1 も同じ AquesTalk 風記法を読みます。

```tsx
import { planDialogue } from '@celesta.studio/character';
import { prepareNarration } from '@celesta-plugin/sharevox';

export async function prepare() {
  const lines = await prepareNarration([
    { id: 'intro', speaker: 'black', text: 'はい、そうです。' },
    { id: 'reply', speaker: 'ami', text: 'でも、本当にそれでいいんですか？', expression: 'surprised' },
  ], {
    speakers: {
      black: { styleId: 21 },
      ami: { styleId: 14, query: { speedScale: 1.1 } },
    },
    cacheDir: './.celesta/voices',
  });
  plan = await planDialogue(lines, { fps: 30 });
}
```

キャッシュのキーにはエンジン名が含まれるため、同じ `cacheDir` に同じスタイル ID と文の VOICEVOX の音声があっても、SHAREVOX の音声として再利用されることはありません。失敗したときは同じ `NarrationError` を投げます。エンジンが起動していない場合は「could not reach the SHAREVOX Engine at http://127.0.0.1:50025」で失敗します。SHAREVOX の各音声の利用規約（クレジットの表記を含む）に従ってください。

## AudioQuery と WAV から口を動かす

別の方法で合成した WAV には、その `AudioQuery` と WAV のバイト列を渡します。WAV は `prepare()` の中で読み込んでください。

```tsx
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { LipSyncTrack } from '@celesta.studio/character';
import { lipSyncFromSharevox, timingFromSharevox } from '@celesta-plugin/sharevox';
import helloQuery from './voices/hello.json';

let hello: LipSyncTrack;
export async function prepare() {
  const wav = await readFile(join(import.meta.dirname, 'voices/hello.wav'));
  const timing = timingFromSharevox(helloQuery, wav);
  hello = lipSyncFromSharevox(timing); // または lipSyncFromSharevox(helloQuery, wav)
}
```

**@celesta-plugin/sharevox**

| API | 用途 |
| --- | --- |
| `prepareNarration(lines, options)` | SHAREVOX Engine で台本の音声を合成してキャッシュし、`planDialogue()` に渡せる台詞を返します。話者の `baseUrl` の既定値は `SHAREVOX_DEFAULT_URL`（`http://127.0.0.1:50025`）です。 |
| `timingFromSharevox(query, wav, options?)` | すべてのモーラ・音素・間・アクセント句について、WAV の先頭からの秒数を `timingFromVoicevox` と同じ形で返します。無音の直後のモーラは、WAV の声が始まる位置から始まります。WAV の長さが `AudioQuery` と合わない場合はエラーを投げます。 |
| `lipSyncFromSharevox(query, wav, options?)` | `AudioQuery` とその WAV（バイト列または `decodeWav` の結果）を、WAV の先頭を時刻 0 とする `LipSyncTrack` に変換します。 |
| `lipSyncFromSharevox(timing)` | 計算済みのタイミングから同じトラックを作ります。WAV とオプションは `timingFromSharevox` に渡してください。 |

タイミングのオプションは VOICEVOX と同じ `frameRate`（93.75 Hz。SHAREVOX も同じ値です）と `interrogativeUpspeak` です。タイミングは `@celesta.studio/character` の `SpeechTiming` で、すべての境界がエンジンのものなら `exact: true`、声の始まりに合わせてモーラの開始を動かした場合は `exact: false` です。`AudioQuery` の `pauseLength` と `pauseLengthScale` は、SHAREVOX と同じく無視します。

ほかに `NarrationError`、`NarratedLine`、`NarrationAsset`、`NarrationProsody`、`NarrationStage`、`SharevoxNarrationLine`、`PrepareSharevoxNarrationOptions`、`SharevoxVoice`、`SharevoxVoiceSettings`、`SharevoxQuerySettings`、`SharevoxAudioQuery`、`SharevoxTiming`、`SharevoxTimingOptions`、`SharevoxLipSyncOptions` もエクスポートします。`LipSyncTrack` は `@celesta.studio/character` からインポートします。
