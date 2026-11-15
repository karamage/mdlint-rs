//! MD037: 強調記号の内側の空白。

use super::{add_error, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD037", "no-space-in-emphasis"],
    description: "Spaces inside emphasis markers",
    tags: &["whitespace", "emphasis"],
    uses_tokens: true,
    run,
};

lazy_regex!(start_space_re, r"^\s+\S");
lazy_regex!(end_space_re, r"\S\s+$");

const MARKERS: [&str; 6] = ["_", "__", "___", "*", "**", "***"];

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let tokens = doc.filter_by_predicate(
        &doc.roots(),
        |id| doc.children(id).iter().any(|&c| doc.kind(c) == T::Data),
        None::<fn(Id) -> Option<Vec<Id>>>,
    );
    for token in tokens {
        let mut by_marker: [Vec<Id>; 6] = Default::default();
        for child in doc.children(token) {
            if doc.kind(child) != T::Data {
                continue;
            }
            let text = doc.text(child);
            if js::len(text) <= 3 && !doc.get(child).in_html_flow {
                if let Some(i) = MARKERS.iter().position(|&m| m == text) {
                    by_marker[i].push(child);
                }
            }
        }
        for (marker, emphasis) in MARKERS.iter().zip(&by_marker) {
            let mut i = 0;
            while i + 1 < emphasis.len() {
                let start = doc.get(emphasis[i]);
                let start_line = params.lines[start.start_line as usize - 1];
                let slice = js::slice_from(start_line, start.end_column as usize - 1);
                if let Some(m) = start_space_re().find(slice) {
                    let space = m.as_str();
                    let column = start.end_column as usize;
                    let count = js::len(space) - 1;
                    add_error(
                        errors,
                        start.start_line as usize,
                        None,
                        Some(format!("{marker}{space}")),
                        Some([column, count]),
                        Some(fix(None, Some(column), Some(count as i64), None)),
                    );
                }
                let end = doc.get(emphasis[i + 1]);
                let end_line = params.lines[end.start_line as usize - 1];
                let slice = js::slice(end_line, 0, end.start_column as usize - 1);
                if let Some(m) = end_space_re().find(slice) {
                    let space = m.as_str();
                    let count = js::len(space) - 1;
                    let column = end.start_column as usize - count;
                    add_error(
                        errors,
                        end.start_line as usize,
                        None,
                        Some(format!("{space}{marker}")),
                        Some([column, count]),
                        Some(fix(None, Some(column), Some(count as i64), None)),
                    );
                }
                i += 2;
            }
        }
    }
}
