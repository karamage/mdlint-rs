//! MD032: リストの前後に空行を置く。

use super::{add_error_context, fix, Rule};
use crate::doc::is_non_content;
use crate::engine::{ErrorInfo, Params};
use crate::helpers::is_blank_line;
use crate::js;
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD032", "blanks-around-lists"],
    description: "Lists should be surrounded by blank lines",
    tags: &["bullet", "ul", "ol", "blank_lines"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let is_list = |id: Id| matches!(doc.kind(id), T::ListOrdered | T::ListUnordered);
    let prefixes: Vec<Id> = params
        .filter(&[T::BlockQuotePrefix, T::LinePrefix])
        .to_vec();
    let top_level = doc.filter_by_predicate(
        &doc.roots(),
        is_list,
        Some(|id: Id| {
            if is_list(id) || doc.kind(id) == T::HtmlFlow {
                Some(Vec::new())
            } else {
                None
            }
        }),
    );
    for list in top_level {
        let first = doc.get(list).start_line as isize;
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
        let flattened = doc.filter_by_predicate(
            &doc.children(list),
            |id| !is_non_content(doc.kind(id)),
            Some(|id: Id| {
                if is_non_content(doc.kind(id)) {
                    Some(Vec::new())
                } else {
                    None
                }
            }),
        );
        let last = flattened.last().copied().unwrap_or(list);
        let last_line = doc.get(last).end_line as isize;
        if !is_blank_line(params.line(last_line)) {
            add_error_context(
                errors,
                last_line as usize,
                js::trim(params.line(last_line - 1).unwrap_or("")),
                false,
                false,
                None,
                Some(fix(
                    Some(last_line as usize + 1),
                    None,
                    None,
                    Some(&doc.block_quote_prefix_text(&prefixes, last_line as u32, 1)),
                )),
            );
        }
    }
}
