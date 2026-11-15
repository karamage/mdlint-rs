//! 組み込みルール。
//!
//! 各ルールは `mdXXX.rs` に置き、上流の lib/rules.mjs と同じ順序で `RULES` に登録する
//! （順序は結果のソートとビット位置を決める。MD019 と MD021 の間に MD020 が入る点に注意）。
//! 詳細は docs/HANDOFF.md を参照。

use crate::engine::{ErrorInfo, FixInfo, Params};
use crate::helpers;
use std::collections::BTreeSet;

mod md001;
mod md009;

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
pub static RULES: &[Rule] = &[md001::RULE, md009::RULE];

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
