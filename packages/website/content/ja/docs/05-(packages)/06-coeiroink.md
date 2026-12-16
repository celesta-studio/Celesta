`@celesta-plugin/coeiroink` は、ローカルの COEIROINK v2 で台本を音声合成して音声をキャッシュし、台詞ごとのリップシンクと、モーラ・音素・間の時刻を返します。会話のコンポーネントと `LipSyncTrack` は `@celesta.studio/character` にあります。

> [!NOTE]
> **プラグインを追加する**
> `@celesta-plugin/coeiroink` は Celesta の[プラグインレジストリ](/ja/docs/plugin-registry/)にある公式プラグインです。`celesta` コマンドでプロジェクトに追加すると、`celesta.config.json` に宣言し、`celesta.lock` にバージョンを固定してダウンロードします。
>
> ```sh
> celesta plugin add coeiroink
> ```
>
> プラグインのバージョンは Celesta 本体に連動しています。プレリリース版の Celesta を使う場合は、`celesta plugin add coeiroink@0.12.0-alpha.1` のようにプレリリースバージョンを明示してください。レジストリには Celesta 0.12.0 から登録されています。まだリリースされていない変更を試すときは、リポジトリのチェックアウト先で `node scripts/plugins/build.mts externals/coeiroink` を実行してビルドし、`Celesta-export` に `--plugin-dir externals/dist` を渡すか、そのフォルダを `CELESTA_PLUGIN_PATH` に追加してください。

ブラウザのプレイグラウンドには対応していません。

## COEIROINK と VOICEVOX の違い

COEIROINK v2 は VOICEVOX の API（`/audio_query`・`/synthesis`）を提供しないため、[@celesta-plugin/voicevox](/ja/docs/voicevox/) では合成できません。このプラグインは COEIROINK 独自の API を使います。COEIROINK v2（エンジン 2.14.0）で確かめました。

- エンジンは文を読み取ったあと、音声と、各モーラが WAV のどの範囲にあたるかを一緒に予測します。リップシンクとモーラの時刻はこの範囲から求めるため、話速・音高・抑揚・音量・処理方式・出力のサンプリングレートによらず、WAV とサンプル単位で一致します（`exact: true`）。
- COEIROINK アプリは、声の前後と間の無音を、音量をもとに一定の長さまで切り詰めます。これをすると声が予測した時刻からずれるため、このプラグインはエンジンが予測した無音をそのまま残します。どの台詞も、予測された短い無音（0.1〜0.25 秒ほど）で始まって終わり、間も予測された長さになります。そのため、同じ文をアプリで合成した場合より少し長く聞こえることがあります。`prePhonemeLength` と `postPhonemeLength` はこの無音に加えて無音を足します。`pauseLength` はありません。
- 声は、スタイル ID だけでなく、話者の `speakerUuid` と `styleId` の組で指定します。
- 既定のポートは 50032 です（VOICEVOX は 50021）。

VOICEVOX に似た API をポート 50031 で提供していた COEIROINK v1 は確かめていません。

## 台本から音声を合成する

`prepare()` の中で `prepareNarration(lines, options)` を呼ぶと、COEIROINK が各台詞を読み上げます。最初にプレビューする前に COEIROINK アプリを起動してください。Celesta はエンジンのインストールや起動を行いません。声の `speakerUuid` と `styleId` は、エンジンの `GET /v1/speakers` で調べられます。

```sh
curl http://127.0.0.1:50032/v1/speakers
```

```tsx
import { planDialogue } from '@celesta.studio/character';
import { prepareNarration } from '@celesta-plugin/coeiroink';

export async function prepare() {
  const lines = await prepareNarration([
    { id: 'intro', speaker: 'tsukuyomi', text: 'こんにちは、今日はいい天気ですね。' },
    { id: 'reply', speaker: 'tsukuyomi', text: '本当ですか？', expression: 'surprised', voice: { settings: { pitchScale: 0.05 } } },
  ], {
    speakers: {
      tsukuyomi: { speakerUuid: '3c37646f-3881-5374-2a83-149267990abc', styleId: 0, settings: { speedScale: 1.1 } },
    },
    cacheDir: './.celesta/voices',
  });
  plan = await planDialogue(lines, { fps: 30 });
}
```

台詞・オプション・キャッシュは [VOICEVOX の prepareNarration](/ja/docs/voicevox/#台本から音声を合成する) と同じように働きます。キャッシュ済みの台詞はエンジンを使わずにディスクから読み込み、台詞の `voice` は話者の設定を項目ごとに上書きし、`refresh` と `revision` で台詞を合成し直せます。各台詞は `cacheDir` の `<key>.wav` と `<key>.json` になり、JSON には WAV を合成したときの情報（`narration.synthesis`）が残ります。キャッシュのキーにはエンジン名が含まれるため、ほかのエンジンの音声を COEIROINK の音声として再利用することはありません。COEIROINK の各音声の利用規約（クレジットの表記を含む）に従ってください。

話者には次の項目を指定します。

| 項目 | 意味 |
| --- | --- |
| `speakerUuid`・`styleId` | 声。`GET /v1/speakers` で調べます。必須です。 |
| `baseUrl` | エンジン。既定値は `COEIROINK_DEFAULT_URL`（`http://127.0.0.1:50032`）です。 |
| `settings` | `speedScale`（1）、`pitchScale`（0）、`intonationScale`（1）、`volumeScale`（1）、`prePhonemeLength`（0）、`postPhonemeLength`（0）、`outputSamplingRate`（44100）、`processingAlgorithm`（`'td-psola'`・`'world'`・`'resampling'`。指定しなければエンジンの既定値）。 |
| `revision` | 任意の文字列。キャッシュからは見えない、エンジンの辞書の編集や音声モデルの更新のあとに変えてください。 |

`pauseLength` と切り詰めの設定（`startTrimBuffer`・`endTrimBuffer`・`pauseStartTrimBuffer`・`pauseEndTrimBuffer`）は、声が予測した時刻からずれるため、リクエストの前にエラーにします。間を長くするには台詞の `gap` を使うか、`speedScale` で台詞をゆっくりにしてください。

失敗したときは、台詞・話者・段階を示す `NarrationError` を投げます。段階は `config`、`prosody`（`/v1/estimate_prosody`）、`predict`（`/v1/predict_with_duration`）、`process`（`/v1/process`）、`write` のいずれかです。エンジンが起動していない場合は「could not reach the COEIROINK engine at http://127.0.0.1:50032」で失敗します。新しく合成した WAV は、長さを予測と照らし合わせます。処理の仕方が違うエンジンでは、口や字幕がずれた台詞を返さず、`process` で失敗します。

## タイミングとリップシンク

`line.narration.synthesis` には、読み、予測したモーラの長さ、予測した WAV のサンプリングレート、前後に足した無音が入っています。`timingFromCoeiroink(synthesis)` は、各モーラ・音素・間・アクセント句が WAV のどこにあるかを返し、`lipSyncFromCoeiroink(synthesis)` は、`prepareNarration` が `line.lipSync` に設定するのと同じ `LipSyncTrack` を返します。

```tsx
import { timingFromCoeiroink } from '@celesta-plugin/coeiroink';

const timing = timingFromCoeiroink(lines[0].narration!.synthesis);
timing.pauses[0].start; // WAV の先頭からの秒数
```

**@celesta-plugin/coeiroink**

| API | 用途 |
| --- | --- |
| `prepareNarration(lines, options)` | COEIROINK v2 で台本の音声を合成してキャッシュし、`planDialogue()` に渡せる台詞を返します。 |
| `timingFromCoeiroink(synthesis)` | すべてのモーラ・音素・間・アクセント句について、WAV の先頭からの秒数を返します。COEIROINK では間がひとつのアクセント句として返りますが、ここでは直前のアクセント句の `pause` になります。モーラの長さがその読みのものでない場合はエラーを投げます。 |
| `lipSyncFromCoeiroink(synthesis)` | 合成の情報を、WAV の先頭を時刻 0 とする `LipSyncTrack` に変換します。 |
| `lipSyncFromCoeiroink(timing)` | 計算済みのタイミングから同じトラックを作ります。 |

タイミングは `@celesta.studio/character` の `SpeechTiming` で、`exact: true` です。音素は VOICEVOX と同じ名前（'k'、'o'、'N'、'cl'、'pau'、声の前後の無音は 'sil'）で、モーラの `text` は COEIROINK が返すひらがな（'こ'）です。

ほかに `COEIROINK_DEFAULT_URL`、`NarrationError`、`NarratedLine`、`NarrationAsset`、`NarrationStage`、`CoeiroinkNarrationLine`、`PrepareCoeiroinkNarrationOptions`、`CoeiroinkVoice`、`CoeiroinkVoiceSettings`、`CoeiroinkSettings`、`CoeiroinkSynthesis`、`CoeiroinkMoraDuration`、`CoeiroinkPhonemeDuration`、`CoeiroinkProsodyDetail`、`CoeiroinkProsodyMora`、`CoeiroinkWavRange`、`CoeiroinkTiming`、`CoeiroinkTimedMora`、`CoeiroinkTimedAccentPhrase` もエクスポートします。`LipSyncTrack` は `@celesta.studio/character` からインポートします。
