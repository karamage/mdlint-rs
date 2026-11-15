//! MD028: 引用内の空行。

use super::{add_error, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD028", "no-blanks-blockquote"],
    description: "Blank line inside blockquote",
    tags: &["blockquote", "whitespace"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    for &token in params.filter(&[T::BlockQuote]).iter() {
        let mut error_lines: Vec<usize> = Vec::new();
        let siblings = doc.siblings(token);
        let index = siblings.iter().position(|&s| s == token).unwrap();
        for &sibling in &siblings[index + 1..] {
            let kind = doc.kind(sibling);
            if kind == T::LineEndingBlank {
                error_lines.push(doc.get(sibling).start_line as usize);
            } else if matches!(kind, T::LineEnding | T::ListItemIndent | T::LinePrefix) {
                // 無視する
            } else if kind == T::BlockQuote {
                for &line in &error_lines {
                    add_error(errors, line, None, None, None, None);
                }
                break;
            } else {
                break;
            }
        }
    }
}
