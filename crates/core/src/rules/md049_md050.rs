//! MD049: 強調の書式。
//! MD050: 太字の書式。

use super::{add_error, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::{Id, T};

pub const MD049: Rule = Rule {
    names: &["MD049", "emphasis-style"],
    description: "Emphasis style",
    tags: &["emphasis"],
    uses_tokens: true,
    run: run_049,
};

pub const MD050: Rule = Rule {
    names: &["MD050", "strong-style"],
    description: "Strong style",
    tags: &["emphasis"],
    uses_tokens: true,
    run: run_050,
};

fn is_intraword(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn imp(
    params: &Params,
    errors: &mut Vec<ErrorInfo>,
    kind: T,
    sequence_kind: T,
    asterisk: &str,
    underline: &str,
) {
    let doc = params.doc;
    let mut style = if js::truthy(params.cfg("style")) {
        js::to_string(params.cfg("style").unwrap())
    } else {
        "consistent".to_string()
    };
    let tokens = doc.filter_by_predicate(
        &doc.roots(),
        |id| doc.kind(id) == kind,
        Some(|id: Id| {
            if doc.kind(id) == T::HtmlFlow {
                Some(Vec::new())
            } else {
                None
            }
        }),
    );
    for token in tokens {
        let sequences = doc.descendants(&[token], &[&[sequence_kind]]);
        let (Some(&start), Some(&end)) = (sequences.first(), sequences.last()) else {
            continue;
        };
        let markup_style = if doc.text(start).starts_with('*') {
            "asterisk"
        } else {
            "underscore"
        };
        if style == "consistent" {
            style = markup_style.to_string();
        }
        if style != markup_style {
            let (st, et) = (doc.get(start), doc.get(end));
            let underscore_intraword = style == "underscore"
                && (is_intraword(
                    (st.start_column as usize)
                        .checked_sub(2)
                        .and_then(|c| js::char_at(params.lines[st.start_line as usize - 1], c)),
                ) || is_intraword(js::char_at(
                    params.lines[et.end_line as usize - 1],
                    et.end_column as usize - 1,
                )));
            if !underscore_intraword {
                for sequence in [start, end] {
                    let t = doc.get(sequence);
                    let length = js::len(doc.text(sequence));
                    add_error(
                        errors,
                        t.start_line as usize,
                        Some(format!("Expected: {style}; Actual: {markup_style}")),
                        None,
                        Some([t.start_column as usize, length]),
                        Some(fix(
                            None,
                            Some(t.start_column as usize),
                            Some(length as i64),
                            Some(if style == "asterisk" {
                                asterisk
                            } else {
                                underline
                            }),
                        )),
                    );
                }
            }
        }
    }
}

fn run_049(params: &Params, errors: &mut Vec<ErrorInfo>) {
    imp(params, errors, T::Emphasis, T::EmphasisSequence, "*", "_");
}

fn run_050(params: &Params, errors: &mut Vec<ErrorInfo>) {
    imp(params, errors, T::Strong, T::StrongSequence, "**", "__");
}
