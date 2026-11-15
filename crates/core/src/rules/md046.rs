//! MD046: コードブロックの書式。

use super::{add_error_detail_if, string_or, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD046", "code-block-style"],
    description: "Code block style",
    tags: &["code"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let style_of = |kind: T| {
        if kind == T::CodeFenced {
            "fenced"
        } else {
            "indented"
        }
    };
    let mut expected = string_or(params.cfg("style"), "consistent");
    for &token in params.filter(&[T::CodeFenced, T::CodeIndented]).iter() {
        let actual = style_of(doc.kind(token));
        if expected == "consistent" {
            expected = actual.to_string();
        }
        add_error_detail_if(
            errors,
            doc.get(token).start_line as usize,
            &expected,
            actual,
            None,
            None,
            None,
            None,
        );
    }
}
