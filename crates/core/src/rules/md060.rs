//! MD060: テーブルの列のスタイル。

use super::{string_or, Rule};
use crate::engine::{ErrorInfo, FixInfo, Params};
use crate::js;
use crate::parse::{Id, T};
use std::collections::HashSet;
use unicode_width::UnicodeWidthStr;

pub const RULE: Rule = Rule {
    names: &["MD060", "table-column-style"],
    description: "Table column style",
    tags: &["table"],
    uses_tokens: true,
    run,
};

lazy_regex!(unordered_list_prefix_re, r"^[>\s]*[-+*]$");

// `ansi-regex` 相当の ANSI エスケープ列除去パターン（string-width の stripAnsi と同じ）。
fn ansi_re() -> &'static regex::Regex {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(concat!(
            r"\x1B\](?:P[0-9A-Fa-f]{7}|R)(?:\x07|\x1B\\|\u{9C})?",
            r"|(?:\x1B\]|\u{9D})[^\x07\x18\x1A\x1B\u{80}-\u{9F}]*(?:\x07|\x1B\\|\u{9C})",
            r"|(?:\x1B[PX^_k]|[\u{90}\u{98}\u{9E}\u{9F}])[^\x18\x1A\x1B\u{80}-\u{9F}]*(?:\x1B\\|\u{9C})",
            r"|(?:\x1B\[|\u{9B})[\x30-\x3F]*[\x20-\x2F]*[\x40-\x7E]",
            r"|\x1B(?:[\x20-\x2F]+[\x30-\x7E]|[0-9A-PR-TZcf-oq-uy=><~|}])",
        ))
        .expect("valid ansi regex")
    })
}

/// `string-width` 8.3.0 互換の表示幅計算。
///
/// ANSI エスケープ除去、制御文字・ソフトハイフンの幅 0、非修飾キーキャップ（`1\u{20E3}` 等）の
/// 幅 2、その他は `unicode-width` に委ねる。
fn string_width(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let stripped: std::borrow::Cow<'_, str> =
        if text.contains('\x1B') || text.contains('\u{9B}') || text.contains('\u{9D}') {
            ansi_re().replace_all(text, "")
        } else {
            std::borrow::Cow::Borrowed(text)
        };
    if stripped.is_empty() {
        return 0;
    }
    // 高速経路: 印字可能 ASCII のみならバイト長 = 表示幅。
    if stripped.bytes().all(|b| (0x20..=0x7E).contains(&b)) {
        return stripped.len();
    }
    // 制御文字・ソフトハイフン（Default_Ignorable）を除き、非修飾キーキャップ（[0-9#*]\u{20E3}）を補正する。
    let mut printable = String::with_capacity(stripped.len());
    let mut unqualified_keycaps = 0usize;
    let mut prev: Option<char> = None;
    for c in stripped.chars() {
        if c.is_control() || c == '\u{00AD}' {
            prev = None;
            continue;
        }
        if c == '\u{20E3}' && matches!(prev, Some('0'..='9' | '#' | '*')) {
            unqualified_keycaps += 1;
        }
        printable.push(c);
        prev = Some(c);
    }
    printable.width() + unqualified_keycaps
}

fn add_error(
    errors: &mut Vec<ErrorInfo>,
    lines: &[&str],
    line_number: usize,
    column: usize,
    detail: &str,
    fix_info: Option<FixInfo>,
) {
    let mut fix_info = fix_info;
    if let Some(f) = &fix_info {
        if f.insert_text.as_deref() == Some(" ") && f.edit_column.is_some_and(|c| c != 0) {
            let prefix = js::slice(lines[line_number - 1], 0, f.edit_column.unwrap() - 1);
            if unordered_list_prefix_re().is_match(prefix) {
                fix_info = None;
            }
        }
    }
    errors.push(ErrorInfo {
        line_number,
        detail: Some(detail.to_string()),
        context: None,
        range: Some([column, 1]),
        fix: fix_info,
    });
}

fn delete_fix(column: u32, count: usize) -> Option<FixInfo> {
    Some(FixInfo {
        edit_column: Some(column as usize),
        delete_count: Some(count as i64),
        ..Default::default()
    })
}

fn insert_fix(column: u32) -> Option<FixInfo> {
    Some(FixInfo {
        edit_column: Some(column as usize),
        insert_text: Some(" ".to_string()),
        ..Default::default()
    })
}

/// (実際の列, 表示幅で数えた列)
fn divider_columns(params: &Params, row: Id) -> Vec<(usize, usize)> {
    let doc = params.doc;
    let line = params.lines[doc.get(row).start_line as usize - 1];
    doc.filter_in(&doc.children(row), &[T::TableCellDivider], false)
        .iter()
        .map(|&d| {
            let start = doc.get(d).start_column as usize;
            (start, string_width(js::slice(line, 0, start - 1)))
        })
        .collect()
}

fn check_style_aligned(params: &Params, rows: &[Id], detail: &str) -> Vec<ErrorInfo> {
    let doc = params.doc;
    let mut errors = Vec::new();
    let Some(&header) = rows.first() else {
        return errors;
    };
    let header_columns = divider_columns(params, header);
    for &row in &rows[1..] {
        let mut remaining: HashSet<usize> = header_columns.iter().map(|c| c.1).collect();
        for (actual, effective) in divider_columns(params, row) {
            if !remaining.is_empty() && !remaining.remove(&effective) {
                add_error(
                    &mut errors,
                    params.lines,
                    doc.get(row).start_line as usize,
                    actual,
                    detail,
                    None,
                );
            }
        }
    }
    errors
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let lines = params.lines;
    let style = string_or(params.cfg("style"), "any");
    let aligned_allowed = style == "any" || style == "aligned";
    let compact_allowed = style == "any" || style == "compact";
    let tight_allowed = style == "any" || style == "tight";
    let aligned_delimiter = js::truthy(params.cfg("aligned_delimiter"));
    for &table in params.filter(&[T::Table]).iter() {
        let rows = doc.filter_in(
            &doc.children(table),
            &[T::TableDelimiterRow, T::TableRow],
            false,
        );
        let mut if_aligned: Vec<ErrorInfo> = Vec::new();
        if aligned_allowed {
            if_aligned.extend(check_style_aligned(
                params,
                &rows,
                "Table pipe does not align with header for style \"aligned\"",
            ));
        }
        let mut if_compact: Vec<ErrorInfo> = Vec::new();
        let mut if_tight: Vec<ErrorInfo> = Vec::new();
        if (compact_allowed || tight_allowed) && !(aligned_allowed && if_aligned.is_empty()) {
            if aligned_delimiter {
                let infos = check_style_aligned(
                    params,
                    &rows[..rows.len().min(2)],
                    "Table pipe does not align with header for option \"aligned_delimiter\"",
                );
                if_compact.extend(infos.iter().cloned());
                if_tight.extend(infos);
            }
            for &row in &rows {
                let row_end = doc.get(row).end_column;
                let tokens = doc.filter_in(
                    &doc.children(row),
                    &[T::TableCellDivider, T::TableContent, T::Whitespace],
                    false,
                );
                for (i, &id) in tokens.iter().enumerate() {
                    let t = doc.get(id);
                    if t.kind != T::TableCellDivider {
                        continue;
                    }
                    let (start_column, start_line) =
                        (t.start_column as usize, t.start_line as usize);
                    if i > 0 {
                        let prev = tokens[i - 1];
                        let p = doc.get(prev);
                        if p.kind == T::Whitespace {
                            let len = js::len(doc.text(prev));
                            if len != 1 {
                                add_error(
                                    &mut if_compact,
                                    lines,
                                    start_line,
                                    start_column,
                                    "Table pipe has extra space to the left for style \"compact\"",
                                    delete_fix(p.start_column, len - 1),
                                );
                            }
                            add_error(
                                &mut if_tight,
                                lines,
                                start_line,
                                start_column,
                                "Table pipe has space to the left for style \"tight\"",
                                delete_fix(p.start_column, len),
                            );
                        } else {
                            add_error(
                                &mut if_compact,
                                lines,
                                start_line,
                                start_column,
                                "Table pipe is missing space to the left for style \"compact\"",
                                insert_fix(p.end_column),
                            );
                        }
                    }
                    if let Some(&next) = tokens.get(i + 1) {
                        let n = doc.get(next);
                        if n.kind == T::Whitespace {
                            if n.end_column != row_end {
                                let len = js::len(doc.text(next));
                                if len != 1 {
                                    add_error(
                                        &mut if_compact,
                                        lines,
                                        start_line,
                                        start_column,
                                        "Table pipe has extra space to the right for style \"compact\"",
                                        delete_fix(n.start_column, len - 1),
                                    );
                                }
                                add_error(
                                    &mut if_tight,
                                    lines,
                                    start_line,
                                    start_column,
                                    "Table pipe has space to the right for style \"tight\"",
                                    delete_fix(n.start_column, len),
                                );
                            }
                        } else {
                            add_error(
                                &mut if_compact,
                                lines,
                                start_line,
                                start_column,
                                "Table pipe is missing space to the right for style \"compact\"",
                                insert_fix(n.start_column),
                            );
                        }
                    }
                }
            }
        }
        let mut chosen = if_aligned;
        if compact_allowed && (!aligned_allowed || if_compact.len() < chosen.len()) {
            chosen = if_compact;
        }
        if tight_allowed
            && (if_tight.len() < chosen.len() || (!aligned_allowed && !compact_allowed))
        {
            chosen = if_tight;
        }
        errors.extend(chosen);
    }
}

#[cfg(test)]
mod tests {
    use super::string_width;

    #[test]
    fn width_matches_string_width() {
        assert_eq!(string_width("abc"), 3);
        assert_eq!(string_width("日本語"), 6);
        assert_eq!(string_width("😀"), 2);
        assert_eq!(string_width("👨‍👩‍👧‍👦"), 2);
        assert_eq!(string_width("👩‍💻"), 2);
        assert_eq!(string_width("🇯🇵"), 2);
        assert_eq!(string_width("👍🏽"), 2);
        assert_eq!(string_width("1\u{FE0F}\u{20E3}"), 2);
        assert_eq!(string_width("1\u{20E3}"), 2);
        assert_eq!(string_width("#\u{20E3}"), 2);
        assert_eq!(string_width("*\u{20E3}"), 2);
        assert_eq!(string_width("\u{1100}\u{1161}"), 2);
        assert_eq!(string_width("\u{1100}\u{1161}\u{11A8}"), 2);
        assert_eq!(string_width("\u{1100}\u{1100}\u{1161}"), 4);
        assert_eq!(string_width("e\u{0301}"), 1);
        assert_eq!(string_width("ｶﾞ"), 2);
        assert_eq!(string_width("a\u{200B}b"), 2);
        assert_eq!(string_width("\x1b[31mhi\x1b[0m"), 2);
        assert_eq!(string_width("❤"), 1);
        assert_eq!(string_width("❤️"), 2);
        assert_eq!(string_width("\u{00AD}"), 0);
        assert_eq!(string_width("\t"), 0);
        assert_eq!(string_width("a\tb"), 2);
        assert_eq!(string_width("🐱\u{200D}🐉"), 2);
    }
}
