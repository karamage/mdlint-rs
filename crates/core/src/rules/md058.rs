//! MD058: テーブルの前後に空行を置く。

use super::{add_error_context, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers::is_blank_line;
use crate::js;
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD058", "blanks-around-tables"],
    description: "Tables should be surrounded by blank lines",
    tags: &["table"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let prefixes: Vec<Id> = params
        .filter(&[T::BlockQuotePrefix, T::LinePrefix])
        .to_vec();
    for &table in params.filter(&[T::Table]).iter() {
        let t = doc.get(table);
        let first = t.start_line as isize;
        if !is_blank_line(params.line(first - 2)) {
            add_error_context(
                errors,
                first as usize,
                js::trim(params.line(first - 1).unwrap_or("")),
                false,
                false,
                None,
                Some(fix(
                    None,
                    None,
                    None,
                    Some(&doc.block_quote_prefix_text(&prefixes, first as u32, 1)),
                )),
            );
        }
        let last = t.end_line as isize;
        if !is_blank_line(params.line(last)) {
            add_error_context(
                errors,
                last as usize,
                js::trim(params.line(last - 1).unwrap_or("")),
                false,
                false,
                None,
                Some(fix(
                    Some(last as usize + 1),
                    None,
                    None,
                    Some(&doc.block_quote_prefix_text(&prefixes, last as u32, 1)),
                )),
            );
        }
    }
}
