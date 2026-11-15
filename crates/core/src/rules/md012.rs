//! MD012: 連続した空行。

use super::{add_error_detail_if, add_range_to_set, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use std::collections::BTreeSet;

pub const RULE: Rule = Rule {
    names: &["MD012", "no-multiple-blanks"],
    description: "Multiple consecutive blank lines",
    tags: &["whitespace", "blank_lines"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let maximum = js::number_or(params.cfg("maximum"), 1.0);
    let mut code_lines: BTreeSet<i64> = BTreeSet::new();
    for &block in params.filter(&[T::CodeFenced, T::CodeIndented]).iter() {
        let t = doc.get(block);
        add_range_to_set(&mut code_lines, t.start_line as i64, t.end_line as i64);
    }
    let mut count: i64 = 0;
    for (index, line) in params.lines.iter().enumerate() {
        let in_code = code_lines.contains(&(index as i64 + 1));
        count = if in_code || !js::trim(line).is_empty() {
            0
        } else {
            count + 1
        };
        if maximum < count as f64 {
            add_error_detail_if(
                errors,
                index + 1,
                &js::number_to_string(maximum),
                &count.to_string(),
                None,
                None,
                None,
                Some(fix(None, None, Some(-1), None)),
            );
        }
    }
}
