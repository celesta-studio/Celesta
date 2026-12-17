プロジェクトは、Celesta のプラグインレジストリにあるプラグインも指定できます。`celesta` コマンドがそれを探してバージョンを選び、プロジェクトの `celesta.lock` に記録して、Celesta が管理するフォルダにダウンロードします。プラグインのフォルダを手で置く必要はなく、別のコンピューターでも同じバージョンのプラグインが使われます。

レジストリは新しい機能です。公式レジストリは `https://registry.celesta.studio` で、Celesta はレジストリの署名付きファイルを Celesta に組み込まれた鍵で確認します。レジストリにつながらないときは、レジストリが必要なコマンドが `celesta: error: could not fetch …` で失敗します。`remove`、`list`、`audit`、`gc` と、プラグインをダウンロード済みのロックに対する `install` はそのときも動きます（そのとき `audit` は、前に取得したアドバイザリーの一覧とプラグインの情報で確認します）。このページの `acme.charts` などのプラグイン名は例です。

デスクトップアプリでも、Plugins タブから同じことができます（[アプリでの操作](#アプリでの操作)を参照）。信頼したプロジェクトのプレビューと書き出しは、ロックしたバージョンのプラグインで動きます。`celesta-exporter` と MCP サーバもロックを読みます。

## アプリでの操作

デスクトップアプリは `celesta plugin` と同じことを同じルールで行うので、どちらで準備したプロジェクトも、もう一方でそのまま使えます。

**プラグインを探す**：Plugins タブのツールバーの **Find plugins…** か、**File** メニューの **Find Plugins…** を選ぶと、Assets の代わりにプラグインのページが開きます。左側にはレジストリのプラグインが最新バージョンとともに並び、検索欄に入力すると ID か説明で絞り込めます。プラグインを選ぶと、右側に詳細が表示されます。種類と公開者、対応するターゲット、入手元、このコンピューターにすでにあるもの、セキュリティアドバイザリー、そして各バージョンの状態（Published、Deprecated、Yanked、Withdrawn、Blocked）とダウンロードサイズです。

検索欄の横の **Include pre-releases** は、ページが提示するバージョンを決めます。実行している Celesta 自身がプレリリースのときはオン、そうでなければオフになります。安定版の Celesta を使っている人が、知らないうちにプレリリースをインストールしてしまうことはありません。現在、公式のプラグインはどれもプレリリースです。この設定はアプリを終了するまで保たれ、すでに書かれた要件が許す範囲は変えません。

**インストール・追加・固定**：詳細の下のボタンは、プラグインによって変わります。

- **Install** は、メディアプラグイン（コーデック）をすべてのプロジェクト向けにインストールします。`celesta plugin install --global` と同じです。**Pin to this project** は、そのバージョンを開いているプロジェクトにもロックします（`add --pin` と同じ）。
- **Add to this project** は、それ以外のプラグインを `plugins.dependencies` と `celesta.lock` に追加してダウンロードします。`celesta plugin add` と同じです。提示されたバージョンについて、`^0.10.0-alpha.3` のように `^<バージョン>` の要件を書きます。
- すでに提示されたバージョンがインストールされていればボタンは **Installed**、古いバージョンがインストールされていれば **Update to** になります。プロジェクトがロックしているプラグインでは、**Update to** はプロジェクトの要件が許す最新のバージョンを提示します。要件の外にしか新しいバージョンがないときはボタンが無効になり、`celesta.config.json asks for ^0.2` のように理由が表示されます。提示できるバージョンがないときはボタンが無効になり、理由が表示されます。このコンピューター向けのビルドがない、別の Celesta が必要、Include pre-releases がオフでプレリリースしかない、のいずれかです。
- プロジェクト向けのボタンには、`celesta.config.json` があり、信頼済みのプロジェクトが必要です。ない場合は無効になり、`Add plugins to a project with celesta.config.json` と表示されます。`celesta.config.json` のないフォルダに追加したプラグインは動かないため、Celesta がこのファイルを勝手に作ることはありません。

処理中は、ボタンが **Installing…** になり、その下にダウンロードしたバイト数が表示されます。ページを閉じても処理は続き、Plugins タブの行に進み具合が出ます。終わると、Celesta はプラグインを探し直してプロジェクトを開き直します。完了のメッセージは出ません。変わった行がその知らせです。失敗したときは、ボタンの下に原因が表示され、詳細は Problems タブで確認できます。

**更新と削除**：レジストリに新しいバージョンがあると、Plugins タブの行に **Update to** が表示されます。ロックしたプラグインは、`celesta plugin update` と同じくプロジェクトの要件の範囲内で更新され、プロジェクトが読み込み直されて、プレビューにすぐ新しいバージョンが反映されます。行の **⋯** メニューには、`celesta plugin remove` と同じ **Remove from this project** と、すべてのプロジェクト向けにインストールしたプラグイン用の **Uninstall** があります。

**ダウンロードしていないプラグインがあるプロジェクトを開いたとき**：プロジェクトを信頼すると、Celesta は `celesta.lock` を確認します。ロックしたプラグインがこのコンピューターになければ、`Download 2 plugins for “film”?` と尋ね、プラグインごとにバージョンとサイズを表示します。**Download** で取得してプロジェクトを読み込み直し、**Not Now** ならそのまま開きます。この質問は、アプリを起動するたびにプロジェクトごとに 1 回だけです。Not Now を選んだあとも、足りないプラグインは Problems に表示され、**This project** の見出しに **Download** が残ります。

**Celesta をアップグレードしたあと**：公式のプラグインは Celesta のマイナーバージョンに合わせて作られるため、古い Celesta で作ったロックには、もう読み込めないバージョンが載っています。そのとき Celesta は `“film” was locked with Celesta 0.9` と伝え、**Update Plugins** を提案します。これは、読み込めないプラグインだけを解決し直してロックを書き換えます。0.11 へアップグレードしたあとの `^0.10.0-alpha.3` のように、プラグインの要件が動作するバージョンを 1 つも許さないときは、実行する前にプラグインごとに知らせます。たとえば `Changes vrm in celesta.config.json from ^0.10.0-alpha.3 to ^0.11.0` のようにです。**Update Plugins** を選ぶと、この変更を認めたことになります。途中で失敗したら、`celesta.config.json` と `celesta.lock` は元の状態に戻ります。ロックがない、または古いプロジェクトや、Not Now を選んだあとのために、**This project** の見出しにも **Update Plugins…** があります。更新の途中で、どのバージョンも満たせない要件が見つかったときは、`Update this project’s plugins?` と尋ね、書き換える前にその変更を一覧にします。見せていない変更を `celesta.config.json` に加えることはありません。

**コンポジションが未インストールのプラグインをインポートしているとき**：プレビューは `no plugin "code" is installed: …` で失敗します。プロジェクトの `celesta.config.json` がそのプラグインを宣言していれば、メッセージの続きに、足りない理由とインストール方法が書かれます。プロジェクトにまだ `celesta.lock` がない、またはロックがまだそのプラグインをロックしていないときは、**This project** の見出しの **Update Plugins…** を選びます。ロックには載っているのに、このコンピューターに実行可能なインストールがないときは、プロジェクトを信頼して **Download** を選びます（実行できない理由は Problems に表示されます）。どの場合も、プロジェクトのフォルダで `celesta plugin install` を実行する方法も示されます。プロジェクトが宣言していないプラグインなら、代わりに `(looked in CELESTA_PLUGIN_PATH)` と表示されます。**Find plugins…** でプロジェクトに追加するか、プラグインフォルダに置いてください。

**Blocked・Deprecated・Yanked**：セキュリティアドバイザリーに載ったプラグインは動きません。Celesta は `acme.charts 1.2.3 was stopped` という通知でアドバイザリーを伝え、修正版があれば **Update to**、なければ **Show in Problems** のボタンを出します。**Update to** は、Include pre-releases がオフでも、プレリリースの修正版まで更新します。修正版がプロジェクトの要件の外にあるときは、上と同じく、書き換える前に尋ねます。Celesta に同梱のプラグインのときは、Celesta を更新するよう伝えます。更新するまで、行には Blocked と表示されます。Deprecated のプラグイン（レジストリが置き換え先を示していればそれも）と、Yanked のバージョン（引き続き動きます）は、Problems タブに警告として表示されます。アドバイザリーの一覧が 7 日より古いときも同様です。

新しいバージョンの確認は、全員に共通の一覧 1 つだけを、プロジェクトを開くときと 1 日に 1 回読んで行います。そのため、どのプラグインを使っているかがレジストリに伝わることはありません。プラグイン個別の情報は、詳細の表示・更新・ダウンロードなど、それを必要とする操作をしたときだけ取得します。

## `celesta` コマンド

デスクトップ版のパッケージでは、このコマンドは `Celesta-export` と同じフォルダに `Celesta-cli` という名前で入っています（Windows では `Celesta-cli.exe`、macOS では `Celesta.app/Contents/MacOS/Celesta-cli`）。大文字と小文字を区別しないファイルシステムでは、`celesta` と `Celesta` が同じ名前になってしまうためです。ソースからのビルドと Linux イメージでは `celesta` という名前です。このページとコマンド自身のメッセージでは `celesta` と書きます。

```sh
celesta plugin --help
```

各コマンドは、現在のフォルダのプロジェクトを対象にします。現在のフォルダから上にたどって最初に `celesta.config.json` があるフォルダで、どこにもなければ現在のフォルダです。別のフォルダは `--project <folder>` で指定します。結果は標準出力に、警告とエラーは `celesta: warning: …` と `celesta: error: …` の形で標準エラー出力に出ます。終了コードは、成功すると 0、失敗すると 1、引数が正しくないと 2 です。

## プロジェクトのプラグインを宣言する

`celesta.config.json` の `plugins.dependencies` には、プラグインの `id` ごとにバージョンの要件を書きます。意味は Cargo と同じで、`"1.2"` は 1.2.0 以降の 1.x（`^1.2`）、`"0.2"` は 0.2.x、`"=1.2.3"` は 1.2.3 だけを許します。`plugins.targets` には、プロジェクトが動く必要のあるシステムを `macos-aarch64`、`windows-x86_64`、`windows-aarch64`、`linux-x86_64`、`linux-aarch64`、`any` から書きます。省略すると最初の 5 つです。

```json
{
  "plugins": {
    "dependencies": {
      "acme.charts": "1.2"
    },
    "targets": ["macos-aarch64", "windows-x86_64", "linux-x86_64"]
  }
}
```

`plugins.dependencies` は `celesta plugin add` と `remove` が書き込みます。ファイルのほかのキーは、順番も含めてそのまま残ります。Celesta は要件ごとに、要件に合い、動いている Celesta で使え、取り下げ（yank）されておらず、セキュリティアドバイザリーの対象にもなっていない、すべてのターゲット向けのビルド（または `any` 向けのビルド）があるいちばん新しいバージョンを選びます。すべてのターゲット向けのビルドがあるバージョンがなければ、このコンピューター向けのビルドがあるいちばん新しいバージョンを選び、足りないターゲットを警告します。

`0.10.0-alpha.3` のようなプレリリースが要件に一致するのは、`@0.10.0-alpha.3` のように同じバージョンのプレリリースを明示的に指定した場合だけです。そのため、バージョン要件を省略した `add` や `install --global` ではプレリリースは選ばれません。プレリリースである点以外は要件を満たすバージョンしか存在しないプラグインでは、エラーメッセージに指定すべきバージョンが表示されます。

```text
celesta: error: no version of acme.codec satisfies *: only pre-releases match; ask for acme.codec@0.10.0-alpha.3
```

`celesta.config.json` のないエントリには、レジストリの依存関係はありません。すべてのプロジェクト用にインストールしたプラグインだけを使います。

## プロジェクトが持ち込む依存関係

依存関係には、プロジェクトの[自分のフォルダ](/ja/docs/plugins/#プロジェクトに同梱するプラグイン)にあるプラグインも使えます。たとえば、コンポジションと同じフォルダでビルドするプラグインです。

```json
{
  "plugins": {
    "dependencies": {
      "code": "0.12.0",
      "flag": "0.1.0"
    },
    "paths": ["./plugins"]
  }
}
```

`celesta plugin install` や `update`（アプリでは **Update Plugins…**）がプロジェクトをロックするとき、まず `plugins.paths` のマニフェストだけを読みます。そこにあるプラグインのバージョンが要件に合えば、レジストリを使わずにそのフォルダからロックします。この例では `flag` は `plugins/flag` から、`code` はレジストリからロックされます。レジストリに同じ ID のプラグインがあっても、そのバージョンがその ID へのすべての要件（[それを必要とするプラグイン](/ja/docs/plugin-dependencies/)の要件を含みます）を満たす限り、プロジェクト自身のプラグインが使われます。どちらにもない依存関係は失敗し、フォルダに何があるかを示します（`flag is not in the registry, and plugins/flag holds version 0.2.0, which ^0.1.0 does not allow`）。

このプラグインにはダウンロードするものがありません。また、そのフォルダはコミットしないビルド結果のこともあるので、プロジェクトを開いたり書き出したりする前に、コンピューターごとにビルドしてください。プロジェクトのプラグインであることに変わりはないので、ほかのプロジェクトのプラグインと同じく、アプリでは承認を待ちます。`celesta-exporter` と MCP サーバは `--plugin-dir` なしでそのフォルダから見つけ、アプリで承認したあと、または `--allow-plugin <id>` を渡したときに実行します。プラグインのバージョンを変えたら、もう一度 `celesta plugin install` を実行して新しいバージョンをロックします。クローンした直後でビルド前のときのように、`plugins.paths` のフォルダがまだ存在しない場合は、そこにプラグインがないものとして扱うので、`celesta plugin install` はレジストリの依存関係をそのままインストールします。ロックがすでにそのフォルダから取っているプラグインは、レジストリに切り替わらず、そのフォルダからのロックのまま残ります。フォルダをビルドしてからもう一度実行すると、そのプラグインがロックされます。

## `celesta.lock`

コマンドは `celesta.config.json` と同じフォルダに `celesta.lock` を書きます。各プラグインの正確なバージョン、取得元のレジストリ、ターゲットごとのビルドのハッシュ、解決したときの Celesta のバージョンが記録されます。プロジェクトのフォルダからロックしたプラグインは `local` に、フォルダと正確なバージョンだけが記録されます（ハッシュはありません）。各項目には、そのバージョンが必要とするプラグインがあれば、それも記録されます（[ほかのプラグインを必要とするプラグイン](/ja/docs/plugin-dependencies/)を参照）。プロジェクトと一緒にコミットし、手で編集しないでください。同じロックからは、同じ Celesta のマイナーバージョン（たとえば 0.9.x）を使うどのコンピューターでも同じプラグインが使われます。

Celesta は、ロックしたバージョンを、`--plugin-dir` と `CELESTA_PLUGIN_PATH` のフォルダのすぐ後、[探す順](/ja/docs/plugins/#プラグインをインストールする)にあるほかのどのフォルダよりも先に、ダウンロード用のフォルダから探します。Celesta に同梱のフォルダよりも先です。ダウンロードしたプラグインは承認の確認なしに動きますが、ファイルがインストールしたときのままである間だけです。`celesta`、`celesta-exporter`、MCP サーバは、アプリでプロジェクトを信頼したかどうかにかかわらず、プロジェクトのロックを読みます。

## コマンド

| コマンド | 内容 |
| --- | --- |
| `celesta plugin search <text>` | ID か説明にその文字列を含むレジストリのプラグインを、最新バージョンと説明と一緒に一覧表示します。 |
| `celesta plugin info <id>` | プラグインの公開者と役割、最も新しいバージョンのライセンス（宣言がなければ `license: not declared`）とそのバージョンが必要とするプラグイン（`dependencies:` の後に 1 行ずつ）、各バージョンの対応する Celesta のバージョン・ターゲット・状態（`published`、`deprecated`、`yanked`、`withdrawn`、`blocked (<advisory>)`）、このプロジェクトがロックしているか、すべてのプロジェクト用にインストールされているかを表示します。 |
| `celesta plugin add <id>[@<req>]` | プラグインを `plugins.dependencies` に加えてロックし、ダウンロードします。要件を省略すると、プロジェクトのほかの要件、ロック、プロジェクト自身のフォルダーにあるプラグインと合う最新のバージョンを選び、`"1.2.3"`（1.2.3 以降の 1.x）のように書きます。途中で失敗したときは、`celesta.config.json` と `celesta.lock` は元のままです。 |
| `celesta plugin remove <id>` | プラグインを `plugins.dependencies` と `celesta.lock` から外し、そのプラグインだけが必要としていたプラグインもロックから外します。ネットワークは使いません。ほかのロックしたプラグインがまだ必要とするプラグインは、ロックに残ります。ダウンロードしたものは `gc` まで残ります。 |
| `celesta plugin install` | `celesta.lock` にあるものをダウンロードします。ロックが `celesta.config.json` と合わないとき（まだない、または要件が変わった）は、先にプロジェクトをロックし直し、まだ合うロック済みのバージョンはそのまま残して、`wrote celesta.lock` と表示します。 |
| `celesta plugin install --locked` | ロックにあるものをそのままダウンロードします。ロックを変える必要があれば、変えずに失敗します。 |
| `celesta plugin install --offline` | ダウンロード済みのものだけを使います。ないものがあれば、最初のプラグインを示して失敗します。 |
| `celesta plugin install --global <id>[@<req>]` | メディアプラグインを、それが必要とするプラグインと一緒に、すべてのプロジェクト用にインストールします（[レジストリのメディアプラグイン](#レジストリのメディアプラグイン)を参照）。 |
| `celesta plugin update [<id>]` | すべてのプラグイン、または指定したプラグイン（プロジェクトが書いているもの、またはほかのプラグインが必要とするためにロックにあるもの）について、要件が許すいちばん新しいバージョンを選んでロックを書き直し、`acme.charts 1.2.3 -> 1.3.0` のように変更を表示します。 |
| `celesta plugin list` | このプロジェクトがロックしているプラグインと、すべてのプロジェクト用にインストールしたプラグインを、`installed`、`not installed`、`no build for <target>`、`blocked (<advisory>)` のどれかと、該当すれば `yanked` や `deprecated` の印、ほかのプラグインのためにあるものには `(needed by <ids>)` を付けて一覧表示します。 |
| `celesta plugin audit` | ロックしているプラグインとグローバルにインストールしたプラグインを、セキュリティアドバイザリーとレジストリに照らして確認します。レジストリの保存先にある検証済みで有効なプラグインの実行ファイルを起動し、起動時の応答も確認します。問題がなければ `no problems found` と表示します（レジストリの掲載情報を確認できなかったときは `no problems found in what could be checked`）。ブロックされたプラグイン、配布が終了したプラグイン、起動できないプラグインがあれば失敗します。 |
| `celesta plugin gc` | どのプロジェクトも使っていないダウンロード済みのバージョンを削除します（[ダウンロードを片付ける](#ダウンロードを片付ける)を参照）。`--dry-run` を付けると、削除するものを表示するだけです。 |

```sh
celesta plugin search chart
celesta plugin info acme.charts
celesta plugin add acme.charts@1.2
celesta plugin remove acme.charts
celesta plugin install
celesta plugin install --locked
celesta plugin install --offline
celesta plugin install --global acme.codec
celesta plugin update acme.charts
celesta plugin list
celesta plugin audit
celesta plugin gc --dry-run
```

`add` は、書き込んだものとダウンロードしたものを表示します。

```text
added acme.charts 1.2, locked 1.2.3
installed acme.charts 1.2.3
```

CI では `celesta plugin install --locked` を実行してください。コミットしたロックのとおりにインストールし、ロックが `celesta.config.json` と合わないとき、動いている Celesta で読めないバージョンがあるとき、ロックしたプラグインのビルドが必要とするプラグインをロックが含まないときは失敗するので、コミットしたものと違うバージョンでビルドされることはありません。

### スクリプト向けの JSON 出力

`plugin list`、`plugin install`（`--locked`、`--offline`、`--global` を含む）、`plugin audit` に `--json` を付けると、標準出力に JSON オブジェクトを 1 つ出力します。フィールドは `schemaVersion: 1`、`command`、`status`（`ok` または `error`）、`plugins` 配列です。各プラグインには `scope`（`project` または `global`）、`id`、`version`、`status` があります。警告は引き続き標準エラー出力に出ます。

- **List**：`installed`（インストール済み）、`missing`（未インストール）、`no_build`（対象ビルドなし）、`blocked`（ブロック済み）のいずれかです。`yanked` と `deprecated` のフラグがあり、ブロックされたバージョンには `advisory` もあります。ほかのプラグインのためにあるプラグインには、それらの ID の配列 `neededBy` があります。
- **Install**：成功時は `installed`（新規インストール）、`already_installed`（すでにインストール済み）、または `skipped`（`reason: "no_build"`）です。プロジェクトへのインストールでは `lockfile`（`written`、`satisfied`、`unchanged`）も返します。インストールが失敗した場合（終了コード 1）に `lockfile: "written"` があるときは、`celesta.lock` がすでに保存されています。失敗時は、バージョンが分かる場合に対象のプラグインを返します。`--global` では、指定したプラグインの前に、それが必要とするプラグインがそれぞれ `installed` または `kept`（インストール済みのバージョンがすでに要件に合う）として並び、ほかのプラグインのためにインストールしたものには `neededBy` があります。
- **Audit**：`ok`、`warning`、`skipped`、`blocked`、`withdrawn`（撤回済み）、`launch_failed`（起動失敗）のいずれかです。各項目に `listingChecked`、`launchChecked`、`findings` があり、検出事項には固定の `code`、ブロックの場合は `advisory` も含まれます。`launchChecked: false` は、プラグインが無効になっているなどの理由で起動を確認しなかったことを示します。`plugin_launch_failed` には起動時のエラー（取得できた場合はプラグインの標準エラー出力を含む）と、対処方法を示す `hint` が含まれます。List と Audit の `advisoriesAvailable` は、キャッシュも含めて検証済みアドバイザリー一覧を利用できたかを示します。

終了コードは変わりません。**0** は成功（失敗扱いではない検出事項や未確認の項目がある場合も含む）、**1** は失敗、**2** は使い方の誤りです。失敗時は `error.message` の文面ではなく `error.code` で判定してください。たとえば `plugin_missing` はオフラインでのインストールに必要なプラグインが未ダウンロード、`plugin_blocked` はアドバイザリーによるインストールの拒否、`audit_failed` は監査を失敗扱いにする検出事項があったことを示します。[ほかのプラグインを必要とするプラグイン](/ja/docs/plugin-dependencies/)に関するコードは、その節にあります。引数の解析に失敗した場合は `invalid_arguments` を返し、`command` はありません。

## レジストリのメディアプラグイン

メディアプラグイン（デコーダー・エンコーダー・マルチプレクサー）はすべてのプロジェクトで使うものなので、`--global` で一度だけインストールします。Celesta はそれを `settings.json` に記録し、ユーザーのプラグインフォルダのすぐ後に探します。

```sh
celesta plugin install --global acme.codec
```

`add` はメディアプラグインを受け付けず、`--global` を使うよう案内します。メディアプラグインのバージョンを 1 つのプロジェクトにロックしたいときは、`--pin` を付けて加えます。

```sh
celesta plugin add acme.codec --pin
```

ピン留めで決まるのは、プロジェクトでその ID のどのバージョンを使うかだけです。どのエンコーダーやマルチプレクサーが既定になるかは、引き続き[動画を書き出すコンポーネント](/ja/docs/media-plugins/#動画を書き出すコンポーネント)のとおりです。ある 1 つのシステム向けのプラグインをピン留めしたときなど、このコンピューター向けのビルドがないロック済みのバージョンは、ロックの問題になりません。`install` はそれを読み飛ばし（`skipped acme.codec 1.0.0: no build for linux-x86_64`）、`celesta-exporter` と MCP サーバは `celesta: skipped a plugin: the project locks acme.codec 1.0.0, which has no build for linux-x86_64; another copy of acme.codec is used if one is installed` と警告して、すべてのプロジェクト用にインストールしたものか、同じ ID の別のプラグインを使います。

## セキュリティアドバイザリー・非推奨・取り下げ

レジストリは、署名したセキュリティアドバイザリーの一覧を公開しています。一覧にあるバージョンのプラグインは、どこで見つかったものでも動きません。デスクトップアプリでも、`celesta-exporter` でも、MCP サーバでも同じです。`search`、`info`、`add`、`install`（`--offline` のときを除く）、`update`、`list`、`audit` は、実行のたびに一覧を一度取得し、最大 3 秒待って、届かなければ前に取得した一覧を使います。前に取得した一覧はオフラインでも有効です。一覧をまだ取得していないときと、最新の一覧が 7 日より古いときは警告します。

```text
celesta: warning: the security advisory list is 9 days old; plugins under newer advisories may run
```

オンラインでこれらのコマンドのどれかを実行すると、新しい一覧を取得します。

公開者はバージョンを非推奨（deprecate）にすることがあります。非推奨のバージョンもインストールされますが、警告が出て、代わりがあればその名前も示されます（`acme.charts 1.2.3 is deprecated: … (use acme.graphs instead)`）。取り下げ（yank）されたバージョンは二度と選ばれませんが、それを指すロックではそのまま残り、ダウンロードもされます。そのときは `acme.charts 1.2.3 is locked and has been yanked` と警告します。レジストリから撤回（withdrawn）されたバージョンはインストールできません。アドバイザリーでブロックされたバージョンは、ダウンロード済みでもインストールすることも使うこともできません。`install` は理由を示して失敗するので（`` acme.charts 1.2.3 is blocked by advisory CELESTA-2026-0009; run `celesta plugin update acme.charts` ``）、`celesta plugin update <id>` で別のバージョンを選んでください。

## 書き出しでロックを使えないとき

`celesta-exporter` と MCP サーバは、エントリのプロジェクトの `celesta.lock` を読みますが、変更もダウンロードもしません。プロジェクトが宣言したプラグインをロックから用意できないと、書き出しは始まる前に失敗します。`--json` ではエラーコード `plugins_unsatisfied` になり、メッセージには実行するコマンドが示されます。

| メッセージ | 対処 |
| --- | --- |
| `` the project declares registry plugins but has no celesta.lock; run `celesta plugin install` `` | `celesta plugin install` を実行し、書き込まれたロックをコミットします。 |
| `` celesta.lock does not match celesta.config.json for acme.charts; run `celesta plugin install` `` | 要件が変わったか、ロックしたプラグインが必要とするプラグインが要件の範囲内でロックされていないか、プロジェクトのどこにも必要とされなくなったプラグインがロックにあります。`celesta plugin install` を実行します。 |
| `` the project's locked plugins are not installed: acme.charts 1.2.3 (it is not installed); run `celesta plugin install` `` | ロックしたバージョンがこのコンピューターにダウンロードされていないか、そのファイルが変わっています（`its installed files differ from the lock`）。`celesta plugin install` を実行します。理由が `it is blocked by advisory …` のときは代わりに `celesta plugin update <id>` を、`it does not load with Celesta …` のときは `celesta plugin update` を実行します。 |
| `` the project's locked plugins are not installed: flag 0.1.0 (there is no plugin in plugins/flag); run `celesta plugin install` `` | ロックがプロジェクトのフォルダから取るプラグインが、そのフォルダにありません。そこにビルドします。理由が `plugins/flag holds version 0.2.0; …` のときは、フォルダにロックと違うバージョンがあるので、`celesta plugin install` を実行してロックし直します。 |
| `` the project's locked plugins are not installed: sharevox 0.12.0 (… was skipped: it needs voicevox ^0.12.0, and no plugin voicevox can run; run `celesta plugin update sharevox`); run `celesta plugin install` `` | ロックしたプラグインが、必要とするプラグインが動かないために動けません（[必要なプラグインが動かないとき](/ja/docs/plugin-dependencies/#必要なプラグインが動かないとき)を参照）。`celesta plugin install` を実行します。メッセージが `celesta plugin update` を示すとき（ロックが必要なプラグインを要件の範囲内で固定していないとき）はそれを実行し、必要なプラグインが承認を待っているときは許可します。 |
| `` <project>/celesta.config.json: plugins.dependencies entry "acme.charts": … ``（または `celesta.config.json` を示すほかのメッセージ） | ファイルが正しい JSON でないか、`plugins` の要件やターゲットが正しくありません。メッセージが示すところを直します。 |
| `` the project's celesta.lock could not be read: … `` | ロックが正しい JSON でないか、新しい Celesta がこの Celesta の読めないロック形式で書いています（`… does not read; update Celesta`）。ほかのプラグインを必要とするプラグインがあるロックを、それより前の Celesta で読んだときなどです。手で編集せず、バージョン管理から元に戻すか、メッセージのとおり Celesta を更新します。 |
| `` celesta.lock was resolved with Celesta 0.9.0, and this is Celesta 0.10.0; acme.charts cannot load with it. Run `celesta plugin update` to resolve them again `` | 別のマイナーバージョンの Celesta で作ったロックです。`celesta plugin update` でこの Celesta 向けのバージョンを選んでロックを書き直し、コミットします。 |

ロックした ID のプラグインが `--plugin-dir` や `CELESTA_PLUGIN_PATH` のフォルダにあれば、ロックしたバージョンの代わりにそちらが使われます。ロックしたバージョンが動けなかったとき（ダウンロードされていないなど）も書き出しは失敗せず、指定されたプラグインで続行し、ロックしたバージョンを使わなかった理由を警告します。作っているプラグインのビルドを、それをロックしたプロジェクトで試すときは、この方法を使います。

ロックしたバージョンを [Plugins タブ](/ja/docs/plugins/#plugins-タブ)でオフにしたときは、ほかのオフにしたプラグインと同様に次の候補へ譲ります。書き出しは失敗せず、`celesta: skipped a plugin: the project locks acme.charts 1.2.3, which is turned off in your settings; another copy of acme.charts is used if one is installed` と警告して、検索順で次に見つかる同じ ID のプラグインを使います。ロックしたバージョンをまた使うには、オンに戻してください。

## ダウンロードを片付ける

ダウンロードしたバージョンは、`celesta plugin gc` で削除するまで、Celesta のダウンロード用のフォルダに残ります。ユーザーのプラグインフォルダと同じ階層にある `registry` です（`%APPDATA%\Celesta\registry`、`~/Library/Application Support/Celesta/registry`、`$XDG_DATA_HOME/celesta/registry`）。Celesta は、プラグインをロックしたりインストールしたりしたプロジェクトを覚えています。`gc` は、覚えているプロジェクトのロックにあるバージョン、現在のプロジェクトのロックにあるバージョン、すべてのプロジェクト用にインストールしたバージョンを残します。`celesta.lock` がなくなったプロジェクトは忘れ、1 時間以上前に途中で終わったダウンロードは削除します。

```text
removed acme.charts 1.0.0
removed 2 unfinished downloads
```

覚えているプロジェクトのロックを読めないとき、`gc` は何も削除せず、そのロックを示します。そのロックを直すか削除するか、エラーに示される一覧（ダウンロード用のフォルダの `.projects.json`）からそのプロジェクトを外してください。

# エージェントスキル

プラグインは [Agent Skills](https://agentskills.io) を同梱できます。`SKILL.md` を置いたフォルダで、Claude Code や Codex などのコーディングエージェントに、そのプラグインの使い方を教えます。Celesta は、プロジェクトの `celesta.lock` にあるプラグインのスキルをプロジェクトのエージェント用フォルダにコピーするので、エージェントはプロジェクトのそばでスキルを見つけられます。たとえば `@celesta-plugin/voicevox` には `celesta-voicevox` スキルが付いています。ほかのプラグインが必要とするためにロックに入ったプラグイン（[ほかのプラグインを必要とするプラグイン](/ja/docs/plugin-dependencies/)）のスキルも、同じようにコピーします。

```sh
celesta skills sync          # ロックしたプラグインのスキルをプロジェクトにコピーする
celesta skills sync --dry-run
celesta skills list
```

コピー先は、`celesta.config.json` があるフォルダの `.claude/skills/<name>/` と `.agents/skills/<name>/` です。`celesta plugin add`、`remove`、`install`（`--global` を除く）、`update` は、成功したあとに自動で同期します。プラグインタブの **Add to this project**、**Download**、**Update to**、**Update Plugins**、**Remove from this project** も同じです。ただし書き込むのは、プロジェクトにすでにあるフォルダだけです。`.claude/` も `.agents/` もないプロジェクトには何も書きません。`celesta skills sync` は、どちらもなければ `.claude/skills/` を作ります。プロジェクトで自動同期をやめるには、`celesta.config.json` に `"agentSkills": false` を書きます。`celesta skills sync` は、実行を頼んだときには動きます。

```text
added celesta-voicevox (voicevox 0.11.0) to .claude/skills
updated celesta-voicevox (voicevox 0.12.0) in .claude/skills
removed celesta-voicevox from .claude/skills
```

コピーしたフォルダには `.celesta-skill.json` が入り、プラグイン、バージョン、コピーしたファイルのハッシュ、スキルの名前を記録します。このファイルがあるフォルダが Celesta のものとして扱われるので、スキルと一緒にコミットしてください。同期のルールは次のとおりです。

- スキルと同じ名前で、マーカーのないフォルダは Celesta のものではありません。警告を出してスキップするので、自分のスキルや、`npx skills add` で入れた `celesta` スキルはそのまま残ります。
- マーカーが別のスキルの名前を記録しているフォルダも Celesta のものではありません。自分用に `.claude/skills/celesta-voicevox` を `.claude/skills/my-voice` にコピーしても、同期は `--force` を付けても `my-voice` に触れません。
- 書き換えたコピー（ハッシュが合わなくなったもの）は、プラグインの新しいバージョンが出ても、プラグインを外しても、警告を出してスキップします。`celesta skills sync --force` で置き換えるか削除します。
- 書き換えていないコピーは、プラグインのバージョンやファイルが変わると置き換え、プラグインがロックから外れると削除します。
- `~/.claude` へのシンボリックリンクになっている `.claude` のように、プロジェクトの外を指すエージェントフォルダは、警告（`.claude/skills leads outside the project; skipped`）を出してスキップします。同期はそこに書き込むことも、そこから削除することもなく、`celesta skills list` にも表示しません。
- 2 つのプラグインが同じ名前のスキルを持つときは、レジストリのプラグインがプロジェクト自身のプラグイン（`plugins.paths` のもの）より優先され、同じ種類どうしでは ID の並びで先のものが使われます。もう一方は警告を出してスキップします。
- このコンピューターにダウンロードされていないプラグイン、セキュリティアドバイザリで止められたプラグイン、フォルダが見つからないプラグイン、フォルダに別の ID のプラグインが入っているプラグインは、プロジェクトにあるコピーをそのまま残し、同期がそのことを知らせます。プラグインタブでプラグインをオフにしても、スキルは削除されません。
- ロックを読めないと `celesta skills sync` は失敗します。プラグインのコマンドのあとでは、失敗はすべて `could not sync agent skills: …` という警告になり、コマンドの終了ステータスは変わりません。アプリでは、警告を Problems タブの「Agent skills」に表示します。

`celesta skills list` は、ロックしたプラグインの各スキルについて、フォルダごとの状態（`current`、`outdated`、`modified`、`not synced`、`skipped`）を表示します。`.claude/` も `.agents/` もないプロジェクトでは、`celesta skills sync` のコピー先になる `.claude/skills` について、各スキルを `not synced` と表示します。メディアプラグインのように全プロジェクト向けにインストールしたプラグインはプロジェクトに属さないので、スキルを持ちません。

MCP サーバの `read_docs` ツールも、これらのスキルを返します。`project` にプロジェクトのフォルダかその中のファイルを渡すと（省略するとサーバの作業ディレクトリ）、Celesta に付属のトピックのあとに、プロジェクトがロックしたプラグインのスキルごとのトピックが並びます。トピック名はスキルの名前（`celesta-voicevox`）で、スキルのほかの Markdown ファイルは `celesta-voicevox/references/lip-sync.md` のように指定します。Celesta に付属のトピックと同じ名前のスキルは `plugin:<name>` と表示されます。内容はプロジェクトのコピーではなくプラグイン自身のフォルダから読むので、`.claude/` も `.agents/` もないプロジェクトのエージェントでも読めます。
