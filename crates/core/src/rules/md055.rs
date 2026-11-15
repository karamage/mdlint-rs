//! MD055: テーブルのパイプの書式。

use super::{add_error_detail_if, string_or, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD055", "table-pipe-style"],
    description: "Table pipe style",
    tags: &["table"],
    uses_tokens: true,
    run,
};

fn make_range(start: i64, end: i64) -> [usize; 2] {
    [start.max(0) as usize, (end - start + 1).max(0) as usize]
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let style = string_or(params.cfg("style"), "consistent");
    let mut expected_style = style.clone();
    let mut expected_leading =
        expected_style != "no_leading_or_trailing" && expected_style != "trailing_only";
    let mut expected_trailing =
        expected_style != "no_leading_or_trailing" && expected_style != "leading_only";
    let mut current_table: Option<Id> = None;
    // 空白を除いた先頭／末尾の token が区切りのパイプかどうか。
    let has_pipe = |cell: Id, first: bool| -> bool {
        let kids: Vec<Id> = doc
            .children(cell)
            .into_iter()
            .filter(|&c| !matches!(doc.kind(c), T::LinePrefix | T::Whitespace))
            .collect();
        let token = if first { kids.first() } else { kids.last() };
        token.is_some_and(|&t| doc.kind(t) == T::TableCellDivider)
    };
    for &row in params.filter(&[T::TableDelimiterRow, T::TableRow]).iter() {
        if style == "per_table" {
            let table = doc.parent_of_type(row, &[T::Table]);
            if table != current_table {
                expected_style = "consistent".to_string();
                current_table = table;
            }
        }
        let cells = doc.children(row);
        let (Some(&first_cell), Some(&last_cell)) = (cells.first(), cells.last()) else {
            continue;
        };
        let actual_leading = has_pipe(first_cell, true);
        let actual_trailing = has_pipe(last_cell, false);
        let actual_style = match (actual_leading, actual_trailing) {
            (true, true) => "leading_and_trailing",
            (true, false) => "leading_only",
            (false, true) => "trailing_only",
            (false, false) => "no_leading_or_trailing",
        };
        if expected_style == "consistent" {
            expected_style = actual_style.to_string();
            expected_leading = actual_leading;
            expected_trailing = actual_trailing;
        }
        let (r, f, l) = (doc.get(row), doc.get(first_cell), doc.get(last_cell));
        if actual_leading != expected_leading {
            add_error_detail_if(
                errors,
                f.start_line as usize,
                &expected_style,
                actual_style,
                Some(&format!(
                    "{} leading pipe",
                    if expected_leading {
                        "Missing"
                    } else {
                        "Unexpected"
                    }
                )),
                None,
                Some(make_range(r.start_column as i64, f.start_column as i64)),
                None,
            );
        }
        if actual_trailing != expected_trailing {
            add_error_detail_if(
                errors,
                l.end_line as usize,
                &expected_style,
                actual_style,
                Some(&format!(
                    "{} trailing pipe",
                    if expected_trailing {
                        "Missing"
                    } else {
                        "Unexpected"
                    }
                )),
                None,
                Some(make_range(l.end_column as i64 - 1, r.end_column as i64 - 1)),
                None,
            );
        }
    }
}
