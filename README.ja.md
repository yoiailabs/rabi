# Phantom

コーディングの作業ごとに、名前とメモを付けられる独立した場所を用意します。今のディレクトリを離れずに、名前を指定してコマンドを実行できます。内部には Git ワークツリーを使います。エージェントの起動、PR の作成、マージは Phantom の役割ではありません。

[English](README.md) · [コマンドリファレンス](docs/commands.md) · [エージェント用スキル](skills/phantom/SKILL.md)

## ソースからビルド

この新しい実装は**未リリース**です。公開済みの rabi や旧 Phantom とは別のツールです。macOS または Linux で Git 2.44 以降と Rust（`rust-toolchain.toml` で指定）を用意し、このリポジトリで次を実行します。

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
phantom help
```

## 作業ごとにワークスペースを作る

コミットがあるリポジトリで実行します。

```sh
phantom create login --note 'Investigate a timeout after sign-in'
phantom exec login -- git status --short
phantom note login --append 'Only reproducible after token refresh'
phantom list
phantom show login
phantom path login
```

`create` は絶対パスを出力します。`exec` は `--` 以降の引数、標準入出力・標準エラー、終了コードをそのまま渡します。ファイルは分かれますが、認証情報やプロセスは隔離されません。信頼できるコマンドだけを実行してください。

メモの最初の空でない行が `list` に表示されます。`phantom note login` で全文を読み、`phantom note login 'New purpose'` で書き換えます。`phantom note login -` ならパイプでも入力できます。メモはローカルに保存され、コミットには入りません。ワークスペース内なら `phantom note .` のように `.` で指定できます。全件を機械可読形式で取得するには `phantom list --json` を使います。

## 作成元のブランチを選ぶ

通常はローカルに記録されたデフォルトブランチを使います。リモートのブランチ情報は自動更新しません。部分クローンでは、作成時に Git が不足しているファイルなどをダウンロードする場合があります。

`develop` ブランチがある場合、次のように今回だけ作成元を変えたり、このリポジトリで今後作るワークスペースの既定値を変えたりできます。

```sh
phantom config get base
phantom create preview --base develop
phantom config set base develop
phantom config unset base
phantom remove preview
```

## 片付ける

必要なメモを手元に残してから、対象ワークスペースの外で実行します。

```sh
phantom remove login --dry-run
phantom remove login
```

削除するのはディレクトリとメモです。**ブランチとコミットは残ります**。変更、未追跡ファイル、`.env` などの無視ファイルがある場合や `phantom exec` の実行中は削除しません。[削除条件と対処法](docs/commands.md#removal)も参照してください。

## エージェント用スキル

```sh
phantom skill show
phantom skill install
```

CLI の使い方をまとめた同梱の説明書を `~/.agents/skills/phantom/SKILL.md` に書き出します。別のスキルディレクトリを使う場合は `phantom skill install --dir "$HOME/.claude/skills"` のように指定します。エージェントへのログイン、GitHub アカウント、追加のダウンロードは不要です。

## rabi からの移行

`phantom` は rabi の記録を取り込んだり、書き換えたり、削除したりしません。以前のタスクには対応する [rabi のバージョン](https://github.com/yoiailabs/rabi/tree/v8.2.4)を使ってください。
[変更履歴](CHANGELOG.md) · [開発ガイド](CONTRIBUTING.md) · [MIT ライセンス](LICENSE)
