//! MD030: リストマーカーの後ろの空白。

use super::{add_error_detail_if, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD030", "list-marker-space"],
    description: "Spaces after list markers",
    tags: &["ol", "ul", "whitespace"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let ul_single = js::number_or(params.cfg("ul_single"), 1.0);
    let ol_single = js::number_or(params.cfg("ol_single"), 1.0);
    let ul_multi = js::number_or(params.cfg("ul_multi"), 1.0);
    let ol_multi = js::number_or(params.cfg("ol_multi"), 1.0);
    for &list in params.filter(&[T::ListOrdered, T::ListUnordered]).iter() {
        let ordered = doc.kind(list) == T::ListOrdered;
        let prefixes = doc.children_of(list, &[T::ListItemPrefix]);
        let lt = doc.get(list);
        let all_single = (lt.end_line - lt.start_line + 1) as usize == prefixes.len();
        let expected = match (ordered, all_single) {
            (true, true) => ol_single,
            (true, false) => ol_multi,
            (false, true) => ul_single,
            (false, false) => ul_multi,
        };
        for prefix in prefixes {
            let pt = doc.get(prefix);
            let range = [
                pt.start_column as usize,
                (pt.end_column - pt.start_column) as usize,
            ];
            for ws in doc.children_of(prefix, &[T::ListItemPrefixWhitespace]) {
                let w = doc.get(ws);
                let actual = (w.end_column - w.start_column) as usize;
                add_error_detail_if(
                    errors,
                    w.start_line as usize,
                    &js::number_to_string(expected),
                    &actual.to_string(),
                    None,
                    None,
                    Some(range),
                    Some(fix(
                        None,
                        Some(w.start_column as usize),
                        Some(actual as i64),
                        Some(&js::spaces(expected)),
                    )),
                );
            }
        }
    }
}
