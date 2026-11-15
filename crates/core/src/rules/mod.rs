//! 組み込みルール。
//!
//! 各ルールは `mdXXX.rs` に置き、上流の lib/rules.mjs と同じ順序で `RULES` に登録する
//! （順序は結果のソートとビット位置を決める。MD019 と MD021 の間に MD020 が入る点に注意）。
//! 詳細は docs/HANDOFF.md を参照。

use crate::engine::{ErrorInfo, FixInfo, Params};
use crate::helpers;
use std::collections::BTreeSet;

mod md001;
mod md003;
mod md004;
mod md005;
mod md007;
mod md009;
mod md010;
mod md011;
mod md012;
mod md013;
mod md014;
mod md018;
mod md019_md021;
mod md020;
mod md022;
mod md023;
mod md024;
mod md025;
mod md026;
mod md027;
mod md028;
mod md029;
mod md030;
mod md031;
mod md032;
mod md033;
mod md034;
mod md035;
mod md036;
mod md037;
mod md038;
mod md039;
mod md040;
mod md041;
mod md042;
mod md043;
mod md044;
mod md045;
mod md046;
mod md047;
mod md048;
mod md049_md050;
mod md051;
mod md052;
mod md053;
mod md054;
mod md055;
mod md056;
mod md058;
mod md059;
mod md060;

/// ルールの定義。
pub struct Rule {
    pub names: &'static [&'static str],
    pub description: &'static str,
    pub tags: &'static [&'static str],
    /// micromark の token を使うか（上流の `parser: "micromark"`）。
    pub uses_tokens: bool,
    pub run: fn(&Params, &mut Vec<ErrorInfo>),
}

/// 上流と同じ順序のルール一覧。
pub static RULES: &[Rule] = &[
    md001::RULE,
    md003::RULE,
    md004::RULE,
    md005::RULE,
    md007::RULE,
    md009::RULE,
    md010::RULE,
    md011::RULE,
    md012::RULE,
    md013::RULE,
    md014::RULE,
    md018::RULE,
    md019_md021::MD019,
    md020::RULE,
    md019_md021::MD021,
    md022::RULE,
    md023::RULE,
    md024::RULE,
    md025::RULE,
    md026::RULE,
    md027::RULE,
    md028::RULE,
    md029::RULE,
    md030::RULE,
    md031::RULE,
    md032::RULE,
    md033::RULE,
    md034::RULE,
    md035::RULE,
    md036::RULE,
    md037::RULE,
    md038::RULE,
    md039::RULE,
    md040::RULE,
    md041::RULE,
    md042::RULE,
    md043::RULE,
    md044::RULE,
    md045::RULE,
    md046::RULE,
    md047::RULE,
    md048::RULE,
    md049_md050::MD049,
    md049_md050::MD050,
    md051::RULE,
    md052::RULE,
    md053::RULE,
    md054::RULE,
    md055::RULE,
    md056::RULE,
    md058::RULE,
    md059::RULE,
    md060::RULE,
];

/// 行内の `fix` を組み立てる省略記法。
pub fn fix(
    line_number: Option<usize>,
    edit_column: Option<usize>,
    delete_count: Option<i64>,
    insert_text: Option<&str>,
) -> FixInfo {
    FixInfo {
        line_number,
        edit_column,
        delete_count,
        insert_text: insert_text.map(str::to_string),
    }
}

/// `addError`。
pub fn add_error(
    errors: &mut Vec<ErrorInfo>,
    line_number: usize,
    detail: Option<String>,
    context: Option<String>,
    range: Option<[usize; 2]>,
    fix: Option<FixInfo>,
) {
    errors.push(ErrorInfo {
        line_number,
        detail,
        context,
        range,
        fix,
    });
}

/// `addErrorDetailIf`。expected・actual は JS の文字列化済みの値で比べる。
pub fn add_error_detail_if(
    errors: &mut Vec<ErrorInfo>,
    line_number: usize,
    expected: &str,
    actual: &str,
    detail: Option<&str>,
    context: Option<String>,
    range: Option<[usize; 2]>,
    fix: Option<FixInfo>,
) {
    if expected != actual {
        let suffix = match detail {
            Some(d) if !d.is_empty() => format!("; {d}"),
            _ => String::new(),
        };
        add_error(
            errors,
            line_number,
            Some(format!("Expected: {expected}; Actual: {actual}{suffix}")),
            context,
            range,
            fix,
        );
    }
}

/// `addErrorContext`。
pub fn add_error_context(
    errors: &mut Vec<ErrorInfo>,
    line_number: usize,
    context: &str,
    start: bool,
    end: bool,
    range: Option<[usize; 2]>,
    fix: Option<FixInfo>,
) {
    let normalized = context.replace("\r\n", "\n").replace('\r', "\n");
    add_error(
        errors,
        line_number,
        None,
        Some(helpers::ellipsify(&normalized, start, end)),
        range,
        fix,
    );
}

/// `addRangeToSet`（`start..=end`）。
pub fn add_range_to_set(set: &mut BTreeSet<i64>, start: i64, end: i64) {
    for i in start..=end {
        set.insert(i);
    }
}

/// 位置の範囲（開始行・開始列・終了行・終了列）。token も同じ形に変換して使う。
pub type Span = (i64, i64, i64, i64);

/// token の範囲。
pub fn span_of(token: &crate::parse::Token) -> Span {
    (
        token.start_line as i64,
        token.start_column as i64,
        token.end_line as i64,
        token.end_column as i64,
    )
}

fn position_lte(line_a: i64, col_a: i64, line_b: i64, col_b: i64) -> bool {
    line_a < line_b || (line_a == line_b && col_a <= col_b)
}

/// `hasOverlap`。
pub fn has_overlap(a: Span, b: Span) -> bool {
    let lte = position_lte(a.0, a.1, b.0, b.1);
    let (first, second) = if lte { (a, b) } else { (b, a) };
    position_lte(second.0, second.1, first.2, first.3)
}

/// 文字列設定値（`String(config.x || fallback)`）。
pub fn string_or(value: Option<&serde_json::Value>, fallback: &str) -> String {
    if crate::js::truthy(value) {
        crate::js::to_string(value.unwrap())
    } else {
        fallback.to_string()
    }
}

/// `text.replace(nextLinesRe, "")`（最初の改行以降を切り落とす）。
pub fn first_line(text: &str) -> &str {
    match text.find(['\r', '\n']) {
        Some(i) => &text[..i],
        None => text,
    }
}
