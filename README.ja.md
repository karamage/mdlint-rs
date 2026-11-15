# mdlint-rs

[English](README.md) | 日本語

[markdownlint-cli2](https://github.com/DavidAnson/markdownlint-cli2) を Rust で書き直し、高速化することを目指すプロジェクトです。

目標は、上流（JavaScript 版）と**バイト単位で同一の結果**を返すことです。
行・列・detail・context・fixInfo、および fix 後の本文まで一致させます。

## 現在の状態

開発初期で、まだ lint ツールとしては使えません。

| 項目 | 状態 |
|---|---|
| パーサ（micromark 互換の token 木） | 上流の fixture 436 件中 433 件で完全一致 |
| エンジン（インライン設定、front matter、fix の適用など） | 移植済み |
| ルール（MD001 など 53 件） | 移植済み。上流の fixture 436 件中 435 件で、lint 結果と fix 後の本文が一致（残る 1 件はパーサの directive 構文が未実装のため） |
| CLI（`crates/cli`） | 未実装 |

進捗と残タスクは [docs/HANDOFF.md](docs/HANDOFF.md) にまとめています。

## 正しさの基準

上流の JavaScript 実装を実際に実行して得た出力（golden）を基準にします。
上流の挙動は推測せず、ソースを読むか golden を再生成して確認します。

参照している上流のバージョンは次のとおりです。

| リポジトリ | バージョン |
|---|---|
| [DavidAnson/markdownlint](https://github.com/DavidAnson/markdownlint) | 0.42.1 |
| [DavidAnson/markdownlint-cli2](https://github.com/DavidAnson/markdownlint-cli2) | 0.24.1 |
| [wooorm/markdown-rs](https://github.com/wooorm/markdown-rs)（vendor 元） | 1.0.0 |

## 構成

```text
crates/micromark/   markdown-rs を vendor して micromark 互換のイベントを出すよう改造した tokenizer
crates/core/        lint エンジン本体（package: mdlint-core）
crates/cli/         CLI（package・バイナリ: mdlint-rs。未実装）
tests/fixtures/     上流のテスト用 Markdown（436 件）
tests/golden/       上流で生成した lint 結果と token 木
tools/oracle/       golden を生成するスクリプト
```

処理は次の 3 層に分かれています。

1. `crates/micromark` が Markdown を tokenize します。
2. `crates/core/src/parse/convert.rs` が、そのイベントを markdownlint のルールが期待する micromark 形式の token 木に変換します。
3. エンジンとルールが token 木を検査し、結果と fix を生成します。

列や長さは JavaScript と同じ UTF-16 単位で扱います。

## ビルドとテスト

Rust は 1.82 より新しいツールチェーンが必要です。
現状は `cargo +stable-aarch64-apple-darwin` のようにツールチェーンを明示してください。

```sh
cargo +stable-aarch64-apple-darwin build --workspace --examples
cargo +stable-aarch64-apple-darwin test -p mdlint-core
```

### パーサの適合確認

全 fixture について、token 木を上流の micromark の出力と比較します。

```sh
cargo +stable-aarch64-apple-darwin run -q -p mdlint-core --example dump_tokens -- tests/fixtures/markdownlint tests/golden/tokens
tools/tokdiff.sh <fixture>.md   # 1 ファイルだけ差分を見る（先にビルドしておく）
```

### golden の再生成

上流の `markdownlint` を clone し、`npm install --ignore-scripts` を済ませておきます。
Node 22 を使います。

```sh
node tools/oracle/dump.mjs <upstream-markdownlint-dir> tests/fixtures/markdownlint tests/golden
node tools/oracle/tokens.mjs <upstream-markdownlint-dir> file.md   # 任意のファイルの token 木
```

## ライセンス

[MIT](LICENSE)

`tests/fixtures/markdownlint/` は上流 markdownlint のテストファイルをそのまま複製したもので、MIT ライセンスです（LICENSE を同梱）。
vendor した markdown-rs を含む第三者のコードについては [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES) を参照してください。
