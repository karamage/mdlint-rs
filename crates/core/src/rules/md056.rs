//! MD056: テーブルの列数。

use super::{add_error_detail_if, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD056", "table-column-count"],
    description: "Table column count",
    tags: &["table"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let mut expected = 0usize;
    let mut current_table: Option<Id> = None;
    for &row in params.filter(&[T::TableDelimiterRow, T::TableRow]).iter() {
        let table = doc.parent_of_type(row, &[T::Table]);
        if current_table != table {
            expected = 0;
            current_table = table;
        }
        let cells = doc.children_of(row, &[T::TableData, T::TableDelimiter, T::TableHeader]);
        let actual = cells.len();
        if expected == 0 {
            expected = actual;
        }
        let r = doc.get(row);
        let mut detail = None;
        let mut range = None;
        if actual < expected {
            detail = Some("Too few cells, row will be missing data");
            range = Some([r.end_column as usize - 1, 1]);
        } else if expected < actual {
            detail = Some("Too many cells, extra data will be missing");
            let start = doc.get(cells[expected]).start_column as i64;
            range = Some([
                start as usize,
                (r.end_column as i64 - 1 - start + 1).max(0) as usize,
            ]);
        }
        add_error_detail_if(
            errors,
            r.end_line as usize,
            &expected.to_string(),
            &actual.to_string(),
            detail,
            None,
            range,
            None,
        );
    }
}
