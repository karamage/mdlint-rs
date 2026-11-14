# mdlint-rs 引き継ぎメモ

markdownlint-cli2（Node.js）を Rust で書き直して高速化するプロジェクトの進捗と残タスク。
最終更新: 2026-11-14

## 目標と方針

- 上流と**結果が完全一致**すること（行・列・detail・context・fixInfo・fix 後の本文）。列や長さは JavaScript と同じ UTF-16 単位で扱う。
- 正しさの基準は、上流を実際に実行して得た golden（オラクル）。目視の推測では決めない。
- パーサは markdown-rs を vendor して改造し、micromark と同じ token 木を出す。

### 参照した上流

| リポジトリ | バージョン | commit |
|---|---|---|
| DavidAnson/markdownlint | 0.42.1 | bf7bd390f813485e46d0386af8e2d7f99781272f |
| DavidAnson/markdownlint-cli2 | 0.24.1 | c01a1853c19b175aee6a09f24e2ad9b748c485ad |
| wooorm/markdown-rs（vendor 元） | 1.0.0 | 1506572f9b406431402928f3a8b3df0b4ae2d8f5 |

オラクルを動かすには、上流を上表の commit で clone し、`npm install --ignore-scripts` しておく（リポジトリには含めない）。

## ツールチェーン

- `rustc 1.82`（x86_64）がデフォルトだが古い。**`cargo +stable-aarch64-apple-darwin ...`（1.99.1）を使う**。
  - TODO: `rust-toolchain.toml` で固定する。
- Node 22 はオラクル（golden）の生成に使う。

## ディレクトリ構成

```text
Cargo.toml                  workspace（release: lto=fat, codegen-units=1, panic=abort）
crates/micromark/           markdown-rs を vendor して改造した tokenizer（package: mdlint-micromark）
crates/core/                lint エンジン本体（package: mdlint-core）
  src/parse/                markdown-rs のイベント → micromark 互換の token 木
    kind.rs                 token 種別 enum（golden に出る種別から生成）
    convert.rs              イベント変換（本プロジェクトの肝）
  src/front_matter.rs       既定の front matter 検出（上流の正規表現と同じ範囲）
  src/js.rs                 JS 互換: UTF-16、trim、Number()、正規表現の変換など
  src/doc.rs                token 検索（micromark-helpers.cjs 相当）
  src/helpers.rs            helpers.cjs 相当（isBlankLine, clearHtmlCommentText, getReferenceLinkImageData など）
  src/engine.rs             lintContent / インライン設定 / getEffectiveConfig / applyFixes
  src/rules/mod.rs          Rule 構造体と RULES（いまは空）
  examples/dump_tokens.rs   token 木を golden と比較する
  examples/raw_events.rs    markdown-rs の生イベントを表示する（デバッグ用）
crates/cli/                 CLI（package・バイナリ: mdlint-rs。まだ空）
tests/fixtures/markdownlint/  上流の test/*.md（436 件。MIT、LICENSE 同梱）
tests/golden/lint/          上流で lint した結果と fix 後の本文（JSON）
tests/golden/tokens/        上流の micromark token 木
tools/oracle/dump.mjs       golden 生成: node tools/oracle/dump.mjs <upstream markdownlint> tests/fixtures/markdownlint tests/golden
tools/oracle/tokens.mjs     任意ファイルの micromark token 木を表示
tools/tokdiff.sh            1 ファイル分の token 差分を表示（例: tools/tokdiff.sh links.md）
```

## 現状

### 完了

1. **オラクル**: 上流のテスト 436 件の golden（lint 結果・fix 後本文・token 木）を生成済み。
2. **パーサ**: token 木が **436 件中 433 件で上流と完全一致**。
   - 確認: `cargo +stable-aarch64-apple-darwin run -q -p mdlint-core --example dump_tokens -- tests/fixtures/markdownlint tests/golden/tokens`
   - 比較では、どのルールも参照しない 2 つの値を除外している（`lineEnding` の終端と、`undefinedReference` の子 data の分割位置）。
3. **エンジン**（`engine.rs`）: 移植済みだが、ルールがないので未検証。
   - 移植済みの機能: BOM 除去、改行の正規化、front matter、インライン設定（configure-file・disable/enable・capture/restore・disable-line・disable-next-line、`lastIndex` の持ち越しも再現）、getEffectiveConfig（alias・tag・severity）、結果のソート、applyFixes。
4. **helpers / doc / js** の移植。単体テストは 8 件すべて通過。

### vendor 版 markdown-rs への主な改造

micromark との差を埋めるために入れた改造。どれも上流のソースか golden で根拠を確認済み。

- 新しいイベント名: `DataUnmerged`（ラベル開始の残骸）、`DataAttention`（未対応の `*`・`_` 列）、`ListItemIndent`、`GfmFootnoteDefinitionIndent`、`UndefinedReference*`。
- `label_end.rs`: markdownlint の shim を再現し、未定義参照の合成 token を作る（`record_undefined_reference`）。
- `heading_atx.rs`: resolver を micromark の `resolveHeadingAtx` と同じ規則にした。
- `flow.rs`: 専用構文が失敗した行でも表を試す（micromark は表の本文行をどの文字でも試す）。
- `document.rs`: `Phase::After` では interrupt をリセットしない。
- `partial_non_lazy_continuation.rs`: EOF では継続とみなす。
- `gfm_autolink_literal.rs`: 閉じていない `[` の後ろでは自動リンクを作らない。
- `html_text.rs`: 改行後の接頭辞は最大 3 文字。
- `normalize_identifier.rs`: 先頭の空白を除去し、改行直後の `>` を無視する。

## 残タスク（優先順）

### 1. 全ルールの移植（最優先）

`src/rules/mdXXX.rs` を作り、`RULES` に上流と同じ順序で登録する。順序は MD001, 003, 004, 005, 007, 009〜014, 018, 019, **020, 021**, 022〜056, 058, 059, 060。

- 各ルールは `pub const RULE: Rule = Rule { names, description, tags, uses_tokens, run }` の形にする。
- `uses_tokens = false` は MD047・MD052・MD053 の 3 つだけ。
- 使える道具:
  - `Params`: `filter` / `filter_html` / `reference_data` / `cfg` / `line`
  - `Doc`: `filter_by_predicate` / `descendants` / `parent_of_type` / `heading_*` / `html_tag_info` / `block_quote_prefix_text` / `is_docfx_tab`
  - `helpers`: `is_blank_line` / `ellipsify` / `front_matter_has_title` / `html_attribute`
  - `js`: `number_or` / `truthy` / `default_true` / `len` / `slice` / `trim` / `lazy_regex!`
- 移植で守ること:
  - 行に正規表現を当てて得たバイト位置は、`js::utf16_index` で UTF-16 の列に直す。
  - `addErrorDetailIf` の expected・actual は JS の文字列化（`js::number_to_string`）で比較する。
  - `addErrorContext` の context は、`\r\n?` を `\n` にそろえてから `ellipsify` する。
  - MD044 は `parse::parse(token_text)` で再パースし、literalAutolink を除外する（上流のバグ `token.endColumn + tok.endColumn - 1` も再現する）。
  - MD060 の string-width は `unicode-width` で近似する（絵文字・東アジア文字の幅の差に注意）。
  - MD054 の `new URL()` は `url` crate で判定する。

### 2. golden との突き合わせテスト

`crates/core/tests/scenarios.rs` を作り、全 fixture で次を比較する。
- `lint_content(name, content, &Options::default())` を JSON にした結果と `tests/golden/lint/*.json` の `errors`（`ruleInformation` は除く）。serde_json の Value で比較する。
- `apply_fixes` の結果と golden の `fixed`。

不一致は golden を正として、エンジンかパーサを直す。

### 3. directive 構文（残り 3 件の token 差分）

`blanks-around-tables.md` / `micromark-directive-extension-syntax.md` / `micromark-regressions.md` が該当する。
- markdownlint は `micromark-extension-directive` の container（`:::name`）と leaf（`::name`）を有効にしている。text（インライン）は無効。
- markdown-rs には実装がないので、vendor 側に construct を追加する。container の中身はネストした flow として扱う。
- Docusaurus の admonition（`:::note`）で実際に使われる構文なので、省略しない。

### 4. CLI（crates/cli、markdownlint-cli2 互換）

上流の `markdownlint-cli2.mjs`（1275 行）を移植する。
- 引数: glob、`#` 始まりの否定、`--fix`、`--config`、`--no-globs`、stdin（`-`）など。
- 設定ファイル: `.markdownlint-cli2.{jsonc,yaml,cjs,mjs}`、`.markdownlint.{jsonc,json,yaml,yml,cjs,mjs}`、`package.json` の `markdownlint-cli2`。
  - ディレクトリ階層をたどって探索・マージする。`extends` も解決する。
  - JSONC と YAML の解析器を、インライン設定の `config_parsers` にも渡す。
- 出力: default formatter と同じ書式で stderr へ。exit code（0: 違反なし / 1: 違反あり / 2: エラー）。
- 並列化: rayon で、ファイル単位に `lint_content` を並列実行する。
- JS 依存の機能（customRules、markdownItPlugins、`.cjs`/`.mjs` の設定、外部 formatter）は移植できない。黙って無視せず明示的なエラーにして、README に書く。
- cli2 の挙動の golden も作る（上流の `test/` の fixture で exit code と出力を記録する）。

### 5. 性能測定と仕上げ

- 同じコーパス（例: mdn/content、dotnet/docs）で upstream と hyperfine で比較する。
- `rust-toolchain.toml`、README（使い方・互換性・制限・ライセンス表記: markdownlint / markdown-rs はどちらも MIT）。
- 自前の CJK・絵文字 fixture を追加して golden を取る（UTF-16 の列の検証）。
- `git init` 済みだがコミットはまだない。

## 知見メモ

- micromark の `resolveAll` の順序: text 初期化子（data の結合）が先、attention と labelEnd はその後。ただし成立した強調やリンクラベルの内側では `insideSpan`（attention → data の結合）が再帰的に走る。そのため、未対応の `*` が data として結合されるのは span の内側だけ（`convert.rs` の `merge_span_data`）。
- micromark は `labelEnd` が成立した時点でラベル開始のイベントを消すが、markdown-rs は残す。shim を再現するときは成立済みのラベルを飛ばす必要がある。
- コンテナ（list / blockQuote / footnote）の閉じ方: 末尾の改行はコンテナの外へ出し、先頭の `lineEndingBlank` は `lineEnding` にする（`fix_container_exits`）。
- markdown-rs は行頭の空白を構文の中に含めるが、micromark は手前の `linePrefix` にする（`hoist_leading`）。
