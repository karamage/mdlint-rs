//! MD035: 水平線の書式。

use super::{add_error_detail_if, string_or, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD035", "hr-style"],
    description: "Horizontal rule style",
    tags: &["hr"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let mut style = js::trim(&string_or(params.cfg("style"), "consistent")).to_string();
    for &token in params.filter(&[T::ThematicBreak]).iter() {
        let text = doc.text(token);
        if style == "consistent" {
            style = text.to_string();
        }
        add_error_detail_if(
            errors,
            doc.get(token).start_line as usize,
            &style,
            text,
            None,
            None,
            None,
            None,
        );
    }
}
