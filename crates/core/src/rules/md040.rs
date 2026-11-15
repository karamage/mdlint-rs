//! MD040: フェンス付きコードブロックに言語を指定する。

use super::{add_error, add_error_context, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use serde_json::Value;

pub const RULE: Rule = Rule {
    names: &["MD040", "fenced-code-language"],
    description: "Fenced code blocks should have a language specified",
    tags: &["code", "language"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let allowed: &[Value] = match params.cfg("allowed_languages") {
        Some(Value::Array(items)) => items,
        _ => &[],
    };
    let language_only = js::truthy(params.cfg("language_only"));
    for &code in params.filter(&[T::CodeFenced]).iter() {
        let Some(fence) = doc.descendant(code, &[&[T::CodeFencedFence]]) else {
            continue;
        };
        let line = doc.get(fence).start_line as usize;
        let text = doc.text(fence);
        let info = doc
            .descendant(fence, &[&[T::CodeFencedFenceInfo]])
            .map(|i| doc.text(i))
            .unwrap_or("");
        if info.is_empty() {
            add_error_context(errors, line, text, false, false, None, None);
        } else if !allowed.is_empty() && !allowed.iter().any(|v| v.as_str() == Some(info)) {
            add_error(
                errors,
                line,
                Some(format!("\"{info}\" is not allowed")),
                None,
                None,
                None,
            );
        }
        if language_only
            && doc
                .descendant(fence, &[&[T::CodeFencedFenceMeta]])
                .is_some()
        {
            add_error(
                errors,
                line,
                Some(format!(
                    "Info string contains more than language: \"{text}\""
                )),
                None,
                None,
                None,
            );
        }
    }
}
