macOS と Windows のデスクトップアプリは、新しい Celesta がリリースされると知らせます。リリースページを自分で見に行く必要はありません。

## 確認するタイミング

- 最初のウィンドウが開いたあと。多くても 1 日に 1 回です。
- **Celesta → Check for Updates…** を選んだとき。

新しいリリースがあると、その版と今の版を示す通知が出ます。**View Release** を押すと、そのリリースのページが開きます。通知は 1 つの版につき 1 回です。もう一度見るには **Check for Updates…** を選びます。最新の場合や、オフラインなどで確認できなかった場合、自動の確認では何も表示しません。**Check for Updates…** は必ず結果を表示します。

プレリリースは、設定で有効にした場合（下記）か、プレリリース版を使っている場合にだけ知らせます。

## 送る情報

Celesta は GitHub に Celesta のリリースの一覧を問い合わせます。

```text
https://api.github.com/repos/celesta-studio/Celesta/releases?per_page=30
```

リクエストには `User-Agent: Celesta/<バージョン>` というヘッダーが付きます。アカウント、トークン、Cookie、利用者を識別する情報は送りません。GitHub には、ほかのリクエストと同じく IP アドレスが伝わります。何もダウンロードしません。

最後に確認した日時と、最後に知らせた版は、`settings.json` と同じフォルダの `update-check.json` に記録します。

## 確認を止める

Celesta の設定フォルダにある `settings.json` に `updates` を追加します。設定フォルダは、Windows では `%APPDATA%\Celesta`、macOS では `~/Library/Application Support/Celesta` です。

```json
{
  "updates": {
    "check": false,
    "prerelease": false
  }
}
```

| キー | 既定値 | 意味 |
| --- | --- | --- |
| `check` | `true` | `false` にすると自動の確認を止めます。**Check for Updates…** を選ばない限り、更新の確認のための通信をしません。 |
| `prerelease` | `false` | `true` にするとプレリリースも知らせます。 |

ファイルのほかのキーはそのまま残してください。設定は次に Celesta を起動したときに反映されます。

## 確認しないビルド

確認するのは macOS と Windows のリリース用パッケージだけです。ソースからビルドした Celesta、`cargo install` でインストールしたもの、Linux のコマンドライン用アーカイブ、Linux のコンテナイメージは自分では確認せず、**Check for Updates…** を選ぶとその旨を表示します。これらはインストールしたときと同じ方法で更新してください。
