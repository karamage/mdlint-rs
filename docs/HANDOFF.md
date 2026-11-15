# mdlint-rs 引き継ぎメモ

markdownlint-cli2（Node.js）を Rust で書き直して高速化するプロジェクトの進捗と残タスク。
最終更新: 2026-11-15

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
  src/rules/mod.rs          Rule 構造体、RULES（53 ルール、上流と同じ順序）、add_error 系の共通ヘルパ
  src/rules/mdXXX.rs        各ルール（MD019/MD021 と MD049/MD050 は共通関数のため 1 ファイル）
  tests/scenarios.rs        golden との突き合わせ（lint 結果と fix 後の本文）。rule_order_matches_upstream で登録順も検証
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
3. **エンジン**（`engine.rs`）: 移植済み。ルールと合わせて golden で検証済み（下記 5）。
   - 移植済みの機能: BOM 除去、改行の正規化、front matter、インライン設定（configure-file・disable/enable・capture/restore・disable-line・disable-next-line、`lastIndex` の持ち越しも再現）、getEffectiveConfig（alias・tag・severity）、結果のソート、applyFixes。
4. **helpers / doc / js** の移植。単体テストは 8 件すべて通過。
5. **全 53 ルールの移植と golden 突き合わせ**: `cargo +stable-aarch64-apple-darwin test -p mdlint-core --test scenarios -- --nocapture` で **436 件中 435 件が一致**（lint 結果と fix 後の本文の両方）。
   - 一致しない 1 件は `blanks-around-tables.md`。directive 構文が未実装のためで、`KNOWN_PARSER_GAPS` に登録してある。directive を実装して一致したらテストが失敗するので、その一覧から外す。
   - `MDLINT_RULE=MD044` で 1 ルールに絞れる。`MDLINT_VERBOSE=1` で差分を表示する。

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

### 1. golden の穴を埋める

golden は既定設定で取っているが、上流の fixture が `markdownlint-configure-file` で設定を埋め込んでいるため、設定依存の経路もおおむね検証できている（測定: 全 53 ルールに golden の違反があり、件数が最も少ないのは MD028=7・MD047=7・MD023=8・MD040=9。`strict`・`stern`・`per_table`・`aligned_delimiter`・`start_indented`・`lines_above`・`allowed_languages`・`language_only`・`ignored_pattern`・`shortcut_syntax`・`prohibited_texts` はどれも 1 件以上の fixture が使う）。
残る穴は次のとおり。
- fixture に現れない設定の組み合わせ（上流の `test/*.json` や、設定の型が不正な場合）。
- CJK・絵文字を含む自前 fixture（UTF-16 の列、MD060 の幅、MD044 の `\b`）。上流の fixture にはほとんどない。
- `blanks-around-tables.md` が `KNOWN_PARSER_GAPS` でテストから丸ごと除外されているため、そのファイルでの他ルールの結果も未検証。
オラクル（`tools/oracle/dump.mjs`）に設定付きの実行や自前 fixture を足して golden を作り、`scenarios.rs` に加える。

### 2. 近似で済ませている箇所（golden で差が出たら正確に直す）

- MD044: `names` の並べ替えに使う `localeCompare` は、小文字優先の単純な比較で近似している（`locale_compare`）。ICU の照合順序とは異なりうる。
- MD060: `string-width` は `unicode-width` で近似している。上流は書記素クラスタ単位で、RGI 絵文字・ハングル字母の結合に専用規則がある。
- MD054: `new URL()` は `url` crate で判定している。
- MD043: `%` 指定の見出しが `prefixedHeadingPartsRe` に一致しないとき、上流は TypeError で落ちる。こちらは不一致として扱う。
- `js::translate_regex` は文字クラス内の `\S`・`\W`・`\D` を変換しない（Rust の Unicode 版のまま）。組み込みのパターンでは使わないようにしてある（MD039 は手書きの走査）。ユーザー指定のパターン（MD026・MD036・MD043・MD044・MD051）では起こりうる。
- `js::regex`（fancy-regex 用）は、`(?-u:\b)` を解釈できないので ASCII の単語境界を先読み・後読みへ置き換えている。`regex` crate 側（`js::builtin`）はそのまま。

### 3. directive 構文（残り 3 件の token 差分。lint の不一致は blanks-around-tables.md の 1 件）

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

## 知見メモ

- micromark の `resolveAll` の順序: text 初期化子（data の結合）が先、attention と labelEnd はその後。ただし成立した強調やリンクラベルの内側では `insideSpan`（attention → data の結合）が再帰的に走る。そのため、未対応の `*` が data として結合されるのは span の内側だけ（`convert.rs` の `merge_span_data`）。
- micromark は `labelEnd` が成立した時点でラベル開始のイベントを消すが、markdown-rs は残す。shim を再現するときは成立済みのラベルを飛ばす必要がある。
- コンテナ（list / blockQuote / footnote）の閉じ方: 末尾の改行はコンテナの外へ出し、先頭の `lineEndingBlank` は `lineEnding` にする（`fix_container_exits`）。
- markdown-rs は行頭の空白を構文の中に含めるが、micromark は手前の `linePrefix` にする（`hoist_leading`）。
