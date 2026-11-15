//! MD007: 順序なしリストのインデント。

use super::{add_error_detail_if, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::{Id, T};
use std::collections::HashMap;

pub const RULE: Rule = Rule {
    names: &["MD007", "ul-indent"],
    description: "Unordered list indentation",
    tags: &["bullet", "ul", "indentation"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let indent = js::number_or(params.cfg("indent"), 2.0);
    let start_indented = js::truthy(params.cfg("start_indented"));
    let start_indent = js::number_or(params.cfg("start_indent"), indent);
    let mut list_nesting: HashMap<Id, i64> = HashMap::new();
    let mut last_prefix: Option<Id> = None;
    for &id in params
        .filter(&[T::BlockQuotePrefix, T::ListItemPrefix, T::ListUnordered])
        .iter()
    {
        let token = doc.get(id);
        match token.kind {
            T::BlockQuotePrefix => last_prefix = Some(id),
            T::ListUnordered => {
                let mut nesting: i64 = 0;
                let mut current = id;
                while let Some(parent) =
                    doc.parent_of_type(current, &[T::BlockQuote, T::ListOrdered, T::ListUnordered])
                {
                    match doc.kind(parent) {
                        T::ListUnordered => {
                            nesting += 1;
                            current = parent;
                            continue;
                        }
                        T::ListOrdered => nesting = -1,
                        _ => {}
                    }
                    break;
                }
                if nesting >= 0 {
                    list_nesting.insert(id, nesting);
                }
            }
            _ => {
                let Some(&nesting) = list_nesting.get(&token.parent) else {
                    continue;
                };
                let base_indent = if doc
                    .parent_of_type(id, &[T::GfmFootnoteDefinition])
                    .is_some()
                {
                    4.0
                } else {
                    0.0
                };
                let expected = base_indent
                    + if start_indented { start_indent } else { 0.0 }
                    + nesting as f64 * indent;
                let adjustment = match last_prefix {
                    Some(p) if doc.get(p).end_line == token.start_line => {
                        doc.get(p).end_column as i64 - 1
                    }
                    _ => 0,
                };
                let actual = token.start_column as i64 - 1 - adjustment;
                let fix_info = fix(
                    None,
                    Some((token.start_column as i64 - actual) as usize),
                    Some((actual as f64 - expected).max(0.0) as i64),
                    Some(&js::spaces((expected - actual as f64).max(0.0))),
                );
                add_error_detail_if(
                    errors,
                    token.start_line as usize,
                    &js::number_to_string(expected),
                    &actual.to_string(),
                    None,
                    None,
                    Some([1, token.end_column as usize - 1]),
                    Some(fix_info),
                );
            }
        }
    }
}
