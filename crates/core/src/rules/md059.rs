//! MD059: リンクテキストは内容を表す語にする。

use super::{add_error_context, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use serde_json::Value;
use std::collections::HashSet;

pub const RULE: Rule = Rule {
    names: &["MD059", "descriptive-link-text"],
    description: "Link text should be descriptive",
    tags: &["accessibility", "links"],
    uses_tokens: true,
    run,
};

/// `str.replace(/[\W_]+/g, " ").replace(/\s+/g, " ").toLowerCase().trim()`。
/// JS の `\W` は ASCII の単語文字（英数字と `_`）以外なので、非 ASCII の文字も区切りになる。
fn normalize(text: &str) -> String {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let prohibited: HashSet<String> = match params.cfg("prohibited_texts") {
        Some(Value::Array(items)) => items.iter().map(|v| normalize(&js::to_string(v))).collect(),
        _ => ["click here", "here", "link", "more"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
    };
    if prohibited.is_empty() {
        return;
    }
    for &link in params.filter(&[T::Link]).iter() {
        for label_text in doc.descendants(&[link], &[&[T::Label], &[T::LabelText]]) {
            let has_code_or_html = doc
                .children(label_text)
                .iter()
                .any(|&c| matches!(doc.kind(c), T::CodeText | T::HtmlText));
            if !has_code_or_html && prohibited.contains(&normalize(doc.text(label_text))) {
                let t = doc.get(label_text);
                let range = (t.start_line == t.end_line).then(|| {
                    [
                        t.start_column as usize,
                        (t.end_column - t.start_column) as usize,
                    ]
                });
                add_error_context(
                    errors,
                    t.start_line as usize,
                    doc.text(doc.parent(label_text).unwrap()),
                    false,
                    false,
                    range,
                    None,
                );
            }
        }
    }
}
