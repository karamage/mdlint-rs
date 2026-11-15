//! MD039: リンクテキスト内の空白。

use super::{add_error_context, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD039", "no-space-in-links"],
    description: "Spaces inside link text",
    tags: &["whitespace", "links"],
    uses_tokens: true,
    run,
};

/// `[^\S\r\n]` に当たる文字（改行以外の JS の空白）。
fn is_inline_space(c: char) -> bool {
    js::is_space(c) && c != '\r' && c != '\n'
}

/// `/^[^\S\r\n]+/` の一致。
fn leading_space(text: &str) -> Option<&str> {
    let rest = text.trim_start_matches(is_inline_space);
    let len = text.len() - rest.len();
    (len > 0).then(|| &text[..len])
}

/// `/[^\S\r\n]+$/` の一致。
fn trailing_space(text: &str) -> Option<&str> {
    let rest = text.trim_end_matches(is_inline_space);
    (rest.len() < text.len()).then(|| &text[rest.len()..])
}

/// `text.replace(/\s+/g, " ")`。
fn collapse_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        if js::is_space(c) {
            if !in_run {
                out.push(' ');
            }
            in_run = true;
        } else {
            out.push(c);
            in_run = false;
        }
    }
    out
}

fn add_label_space_error(
    params: &Params,
    errors: &mut Vec<ErrorInfo>,
    label: Id,
    label_text: Id,
    is_start: bool,
) {
    let doc = params.doc;
    let lt = doc.get(label_text);
    let text = doc.text(label_text);
    let m = if is_start {
        leading_space(text)
    } else {
        trailing_space(text)
    };
    let range = m.map(|m| {
        let len = js::len(m);
        let column = if is_start {
            lt.start_column as usize
        } else {
            lt.end_column as usize - len
        };
        [column, len]
    });
    let line = if is_start {
        lt.start_line as usize + usize::from(m.is_none())
    } else {
        lt.end_line as usize - usize::from(m.is_none())
    };
    add_error_context(
        errors,
        line,
        &collapse_whitespace(doc.text(label)),
        is_start,
        !is_start,
        range,
        range.map(|r| fix(None, Some(r[0]), Some(r[1] as i64), None)),
    );
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let labels: Vec<Id> = params
        .filter(&[T::Label])
        .iter()
        .copied()
        .filter(|&l| doc.parent(l).is_some_and(|p| doc.kind(p) == T::Link))
        .collect();
    for label in labels {
        for label_text in doc.children_of(label, &[T::LabelText]) {
            let text = doc.text(label_text);
            if js::len(js::trim_start(text)) != js::len(text) {
                add_label_space_error(params, errors, label, label_text, true);
            }
            if js::len(js::trim_end(text)) != js::len(text) {
                add_label_space_error(params, errors, label, label_text, false);
            }
        }
    }
}
