プラグインは、ほかのプラグインの上に作れます。たとえば `sharevox` プラグインは、`@celesta-plugin/voicevox` を読み込んで違う部分だけを持ち、そのことをマニフェストに書けます。

```json
{
  "id": "sharevox",
  "dependencies": {
    "voicevox": "^0.12.0"
  }
}
```

すると Celesta は、`sharevox` を使うところではどこでも `voicevox` もロックし、インストールし、確認します。このページの `sharevox` は例の名前です。

## プロジェクトでの扱い

使いたいプラグインを加えれば、それが必要とするものは Celesta が用意します。`celesta plugin add sharevox`（アプリでは **Add to this project**）が `celesta.config.json` に書くのは `sharevox` だけです。設定ファイルは、あなたが求めたものを記録するものだからです。`celesta.lock` には、`sharevox` と、それが必要とするプラグイン、さらにそれらが必要とするプラグインをロックし、すべてダウンロードします。

```text
added sharevox 0.12.0, locked 0.12.0
locked voicevox 0.12.3 (needed by sharevox)
installed sharevox 0.12.0
installed voicevox 0.12.3
```

プロジェクトで使うのは、これまでどおり各プラグインにつき 1 つのバージョンです。そのため、そのバージョンはプロジェクトの要件とロックした各プラグインの要件のすべてを満たす必要があります。Celesta は[プロジェクトのプラグインを宣言する](/ja/docs/plugin-registry/#プロジェクトのプラグインを宣言する)の規則で、それを満たすいちばん新しいバージョンを選び、満たすものがなければ、それを必要とするプラグインの古いバージョンを試します。どう選んでもうまくいかないときは、コマンドは失敗し、すべての要件とその出どころを示します。

```text
celesta: error: no version of voicevox meets every requirement: the project asks for =0.11.0, sharevox 0.12.0 asks for ^0.12.0
```

- `install` も、プロジェクトをロックし直すときは同じように、プラグインが必要とするプラグインをロックして表示します。
- `update` は、ほかのプラグインが必要とするプラグインを、名前を指定したときか、それを必要とするプラグインの新しいバージョンが別のバージョンを求めるときを除いて、ロックしたバージョンのまま残します。`celesta plugin update sharevox` が `voicevox` を動かすのは、新しい `sharevox` がそれを必要とするときだけです。名前を指定したプラグインは、それを必要とするロック済みのプラグイン（名前を指定したプラグインが逆にそれを必要とするときを除いて、そのまま残ります）の要件も含めて、要件が許す最新のバージョンになります。それが必要とするプラグインは、プロジェクトが列挙しているものでも、そのバージョンが求める分だけ動きます。そのようなプラグインの変更の行は `(needed by sharevox)` で終わります。
- `list` はそのようなプラグインに印を付けます（`voicevox 0.12.3  installed (needed by sharevox)`）。
- `info` は、最も新しいバージョンが必要とするプラグインを `dependencies:` の後に表示します。
- `remove` はプラグインを `celesta.config.json` から外し、プロジェクトが必要としなくなったプラグインをすべてロックから外します。`celesta plugin remove sharevox` は、プロジェクトやほかのロックしたプラグインがまだ必要としていなければ、`voicevox` も外します。ほかのロックしたプラグインが必要とするプラグインを外すと、設定ファイルからは外れますがロックには残り、そのことを表示します。

  ```text
  removed voicevox
  voicevox stays locked: sharevox needs it
  ```

ロックの各項目は、そのバージョンの要件を `dependencies` に記録するので、Celesta はレジストリなしでロックを確認できます。どれかの項目に要件があるロックは、ロックの `format` 2 で書かれます。要件のないロックは `format` 1 のまま、1 バイトも変わりません。プラグインがほかのプラグインを必要とできるようになる前の Celesta は、`format` 2 のロックを読めません。知らないプラグインを不要な残りものと取り違える代わりに、`… was written in lock format 2, which this Celesta … does not read; update Celesta` と言って止まります。プロジェクトを使うすべてのコンピューターで Celesta を更新してください。

プロジェクトの[自分のフォルダ](/ja/docs/plugin-registry/#プロジェクトが持ち込む依存関係)にあるプラグインは、プロジェクトのためだけでなく、それを必要とするすべてのプラグインのためにその ID を受け持ちます。そのバージョンがその ID へのすべての要件を満たす限り、必ずそのプラグインが使われます。要件のどれかを満たさないときだけ、フォルダにないものとしてレジストリのバージョンをロックします。すべての要件を満たすフォルダのプラグインがレジストリの版に置き換わることはありません。それが必要とするプラグインが見つからなければ、`celesta plugin install` は失敗してそれを示します（`no version of core meets every requirement: voicevox 0.12.5 asks for ^2` など）。`plugins.paths` にあっても何からも必要とされていないプラグインはロックされず、それが必要とするプラグインもロックされません。

## すべてのプロジェクト用

`celesta plugin install --global sharevox` や、アプリですべてのプロジェクト用にプラグインをインストールする操作は、それが必要とするプラグインもすべてのプロジェクト用にインストールし、`settings.json` に `for`（そのプラグインをインストールした理由になったプラグイン）と一緒に記録します。

```text
installed voicevox 0.12.3 for sharevox
installed sharevox 0.12.0 for every project
```

- すべてのプロジェクト用にインストール済みで、要件に合うバージョンのプラグインはそのまま残し、表示もしません。
- 後でその名前を指定してインストールしたプラグインからは `for` がなくなり、あなたが求めたものになります。
- インストールするプラグインが、ほかのグローバルなプラグインが必要とするプラグインの別のバージョンを必要とするときは、ほかのプラグインを壊す代わりに `no version of voicevox meets every requirement: …` と両方を示して失敗します。
- ほかのグローバルなプラグインが必要とするプラグインのアンインストールは断られます（`voicevox is needed by sharevox; uninstall sharevox first`）。
- `sharevox` をアンインストールすると、それのためだけにインストールしたプラグインもアンインストールします。あなたが求めたものと、ほかのグローバルなプラグインがまだ必要とするものは残ります。一緒にアンインストールするプラグインは、逆に `sharevox` を必要としていても、アンインストールを止めません。

グローバルなプラグインがほかのプラグインを必要とするかどうかは、インストールしたマニフェストから読みます。古い Celesta は `for` を無視し、設定を書き込むときに消します。その後は、そのプラグインはあなたが求めたものとして扱われます。

## アプリでの表示

- Plugins タブでは、ほかのプラグインに必要なためだけにロックしたプラグインは、**This project** に `Needed by sharevox` と表示されます。`celesta.config.json` にないので **Remove from this project** はありません。それを必要とするプラグインを外してください。設定ファイルにもあり、ほかのプラグインにも必要なプラグインは、そのことを表示したうえで **Remove** があり、上の `remove` と同じように動きます。
- ほかのプラグインのためにインストールしたプラグインは、**Global** に `Installed for sharevox` と表示されます。そのプラグインがインストールされている間は、**Uninstall** は上の理由で断られます。
- プラグインのページには、最新バージョンが必要とするプラグインが要件と一緒に **Dependencies** に表示されます。選ぶとそのプラグインのページを開きます。

## 必要なプラグインが動かないとき

プラグインが動くのは、それが必要とする各プラグインが、要件の範囲内のバージョンで動くときだけです。どこで見つかったかは問いません。そうでなければ、Celesta はそのプラグインのコードを何も動かさずに読み飛ばし、理由を Problems タブ、Plugins タブ、`celesta-exporter` と MCP サーバの出力に示します。

```text
plugins/sharevox was skipped: it needs voicevox ^0.12.0, and no plugin voicevox can run
plugins/sharevox was skipped: it needs voicevox ^0.12.0, and voicevox 0.11.0 is the one that runs
plugins/sharevox was skipped: it needs voicevox ^0.12.0, and voicevox waits for your approval; allow it in the app's Plugins tab; celesta-exporter also takes --allow-plugin voicevox
```

1 つ目は、必要なプラグインがない、オフになっている、それ自身が読み飛ばされた、のどれかの場合で、プラグインの連なりはまとめて読み飛ばされます。要件に合うバージョンをインストールするか、オンにするか、許可してください。3 つ目は許可のしかたを示します。プロジェクトのロックにあるプラグインで、ロックが必要なプラグインを要件の範囲内で固定していないとき（そのプラグインがほかのプラグインを必要とする前に書いたロックなど）は、メッセージの最後に `` ; run `celesta plugin update sharevox` `` が付きます。ロックが範囲内で固定しているときは update を示しません。必要なプラグインのほうのメッセージ（インストールされていなければ `celesta plugin install` など）に従ってください。どちらの場合も、ロックにあるプラグインでは、書き出しは始まる前に止まります（`the project's locked plugins are not installed: …`。[書き出しでロックを使えないとき](/ja/docs/plugin-registry/#書き出しでロックを使えないとき)を参照）。

## `celesta` コマンドのエラー

| メッセージ | `--json` のコード | 対処 |
| --- | --- | --- |
| `` celesta.lock is out of date: sharevox needs voicevox ^1, which it does not lock; run `celesta plugin update sharevox` `` | `lock_out_of_date` | `install --locked` か `--offline` で、ロックしたプラグインのビルドが、ロックが要件の範囲内で固定していないプラグインを必要としていました。そのプラグインがほかのプラグインを必要とする前に書いたロックで起こります。ロックはそのままです。示された update を実行し、ロックをコミットしてください。`--locked` を付けない `celesta plugin install` は、代わりにプロジェクトを自動でロックし直します。 |
| `no version of voicevox meets every requirement: …` | `dependency_conflict` | 示されたすべての要件を満たすバージョンがありません。プロジェクトの要件を変えるか、要件が合わないプラグインを更新するか外します。最後の要件の後に `: yanked` のような理由があるときは、要件に合うはずのバージョンが選ばれなかった理由です。 |
| `sharevox depends on acme.codec, which is a media plugin; a plugin cannot depend on one` | `media_dependency` | プラグインが壊れています。メディアプラグインは依存先になれません。公開者に知らせてください。 |
| `acme.codec is a media plugin; media plugins cannot have dependencies` | `media_dependency` | プロジェクトのフォルダーにあるメディアプラグインが `dependencies` を宣言しています。マニフェストから取り除き、ビルドし直してください。 |
| `the plugins' requirements are too tangled to resolve within 10000 steps` | `resolution_too_complex` | Celesta は、互いに合うバージョンを探すのをあきらめました。ロックにあったバージョンに合わせるなどしてプロジェクトの要件を狭め、関係するプラグインの公開者に知らせてください。 |
| `voicevox is neither in the registry nor in a plugin folder of the project (needed by sharevox 0.12.0)` | `plugin_not_found` | プラグインが、見つからないプラグインを必要としています。それをプロジェクトのフォルダにビルドするか、プラグインの公開者に知らせてください。 |

## プラグインが必要とするものを宣言する

プラグインは、必要とするプラグインをマニフェストの `dependencies` に、プラグインの ID からバージョンの要件への対応として書きます。要件の意味は `plugins.dependencies` と同じです。リポジトリのプラグインでは `plugin.json` に書きます。`scripts/plugins/build.mts` がそれを確認し、`celesta-plugin.json` にコピーします。

- キーはパッケージではなく、プラグインの ID です。プラグインは `react` や `@celesta.studio/*` パッケージには依存しません。これらは Celesta と一緒にそのバージョンで入っていて、マニフェストの `celesta` の範囲がすでにカバーしています。`@celesta.studio/character` のようなキーは `@celesta.studio/character: runtime packages ship with Celesta; the manifest's celesta range covers them` として断られます。
- `builtin`、プラグイン自身の ID、メディアプラグインも依存先にはなれません。モジュールはメディアプラグインを読み込めません。
- メディアプラグインは依存関係を持てません。メディアプラグインは独立したプログラムとして動き、プラグインのモジュールを読み込めないためです。`build.mts` はそれを断り、プロジェクトのフォルダーにあるメディアプラグインのマニフェストにあると、`celesta plugin install` は `acme.codec is a media plugin; media plugins cannot have dependencies` で失敗します。
- 要件は `"0.2"` や `">=0.2.1, <0.4"` のような Cargo のバージョン要件で、`||`、ハイフンの範囲、ビルドメタデータは使えません。

`build.mts` はこのような項目を断ります。ビルド済みのマニフェストに使えない項目があると、Celesta はその項目だけを除き、理由を示して（`plugins/sharevox/celesta-plugin.json: a dependency was left out: …`）、プラグインのほかの依存関係は残します。

`build.mts` は、ほかのプラグインのモジュールをあなたのモジュールにバンドルしません。`@celesta-plugin/voicevox` は import のまま残り、Celesta がインストールされた `voicevox` に解決します。あなたのモジュールは、必要とする各プラグインの型宣言に対して型チェックされます。型宣言はまず、あなたのプラグインのフォルダと同じ階層にある、その ID の名前のプラグインフォルダ（`plugins/sharevox` に対する `plugins/voicevox`）からソースで生成し、なければ `CELESTA_PLUGIN_PATH` のプラグインフォルダから探します。インストール済みのものを使うときは、ここで指定します。どちらにもないとき、両方の場所を示して止まります。見つかったものがメディアプラグインのときも止まります。

レジストリは、各バージョンの `dependencies` をその `index/<id>.json` で公開します。公開のときは、必要とする各プラグインが、レジストリにあり、プラグイン自身でもメディアプラグインでもなく、要件に合う公開済みのバージョンを持つときだけ、そのバージョンを受け付けます。必要とするプラグインを先に公開してください。プロジェクトのプラグインすべてが互いに合うかどうかは確認しません。それはプロジェクトによるので、Celesta がプロジェクトをロックするときに確認します。

ほかのプラグインを必要とするプラグインをプロジェクトの中で開発するときは、それをプロジェクトのフォルダにビルドし、`plugins.dependencies` に書きます。すると `celesta plugin install` がそれをフォルダから（`local` として）ロックし、それが必要とするプラグインも一緒にロックします。`plugins.paths` にあっても設定ファイルにないプラグインは、依存関係を持ち込みません。

## Celesta のリポジトリで

ここは Celesta 自身のプラグインに貢献する人向けです。Celesta のバージョンに従うファーストパーティのプラグイン（`scripts/plugins/version.mts` の `FOLLOWS_CELESTA`）は、同じようなプラグインへの依存に `"workspace"` と書きます。`build.mts` はそこに、`celesta` に書くのと同じ範囲（`>=0.12.0-alpha.2, <0.13.0` など）を書くので、プレリリースどうしが一致します。それ以外の `"workspace"` は断られます。`scripts/plugins/affected.mts` は、プラグインが必要とするプラグインの入力をそのプラグインの入力にも数えるので、`voicevox` を変えると `sharevox` もテストされます。`scripts/publish-plugins.py` は、プラグインを、それが必要とするプラグインの後に送ります。そうしないとレジストリが断るからです。
