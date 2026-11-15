//! MD048: コードフェンスの書式。

use super::{add_error_detail_if, string_or, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD048", "code-fence-style"],
    description: "Code fence style",
    tags: &["code"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let mut expected = string_or(params.cfg("style"), "consistent");
    for &code in params.filter(&[T::CodeFenced]).iter() {
        let Some(sequence) = doc
            .descendants(
                &[code],
                &[&[T::CodeFencedFence], &[T::CodeFencedFenceSequence]],
            )
            .first()
            .copied()
        else {
            continue;
        };
        let actual = if doc.text(sequence).starts_with('~') {
            "tilde"
        } else {
            "backtick"
        };
        if expected == "consistent" {
            expected = actual.to_string();
        }
        add_error_detail_if(
            errors,
            doc.get(sequence).start_line as usize,
            &expected,
            actual,
            None,
            None,
            None,
            None,
        );
    }
}
