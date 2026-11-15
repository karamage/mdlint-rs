//! MD023: 見出しは行頭から始める。

use super::{add_error_context, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD023", "heading-start-left"],
    description: "Headings must start at the beginning of the line",
    tags: &["headings", "spaces"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let headings = params.filter(&[T::AtxHeading, T::LinePrefix, T::SetextHeading]);
    for i in 0..headings.len().saturating_sub(1) {
        let (a, b) = (doc.get(headings[i]), doc.get(headings[i + 1]));
        if a.kind == T::LinePrefix && b.kind != T::LinePrefix && a.start_line == b.start_line {
            let length = (a.end_column - a.start_column) as usize;
            add_error_context(
                errors,
                a.start_line as usize,
                params.lines[a.start_line as usize - 1],
                true,
                false,
                Some([a.start_column as usize, length]),
                Some(fix(
                    None,
                    Some(a.start_column as usize),
                    Some(length as i64),
                    None,
                )),
            );
        }
    }
}
