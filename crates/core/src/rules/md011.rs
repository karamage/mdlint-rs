//! MD011: 逆になったリンク構文。

use super::{add_error, add_range_to_set, fix, has_overlap, span_of, Rule, Span};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use std::collections::BTreeSet;

pub const RULE: Rule = Rule {
    names: &["MD011", "no-reversed-links"],
    description: "Reversed link syntax",
    tags: &["links"],
    uses_tokens: true,
    run,
};

lazy_regex!(reversed_link_re, r"(^|[^\\])\(([^()]+)\)\[([^\]^][^\]]*)\]");

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let mut ignore_lines: BTreeSet<i64> = BTreeSet::new();
    for &block in params
        .filter(&[T::CodeFenced, T::CodeIndented, T::HtmlFlow, T::MathFlow])
        .iter()
    {
        let t = doc.get(block);
        add_range_to_set(&mut ignore_lines, t.start_line as i64, t.end_line as i64);
    }
    let ignore_texts: Vec<Span> = params
        .filter(&[T::CodeText, T::MathText])
        .iter()
        .map(|&id| span_of(doc.get(id)))
        .collect();
    for (index, line) in params.lines.iter().enumerate() {
        let line_number = index + 1;
        if ignore_lines.contains(&(line_number as i64)) {
            continue;
        }
        for caps in reversed_link_re().captures_iter(line) {
            let whole = caps.get(0).unwrap();
            let pre = caps.get(1).unwrap().as_str();
            let link_text = caps.get(2).unwrap().as_str();
            let link_destination = caps.get(3).unwrap().as_str();
            if !line[whole.end()..].starts_with('(')
                && !link_text.ends_with('\\')
                && !link_destination.ends_with('\\')
            {
                let column = js::utf16_index(line, whole.start()) + js::len(pre) + 1;
                let length = js::len(whole.as_str()) - js::len(pre);
                let range: Span = (
                    line_number as i64,
                    column as i64,
                    line_number as i64,
                    (column + length - 1) as i64,
                );
                if !ignore_texts.iter().any(|&t| has_overlap(t, range)) {
                    add_error(
                        errors,
                        line_number,
                        Some(whole.as_str()[pre.len()..].to_string()),
                        None,
                        Some([column, length]),
                        Some(fix(
                            None,
                            Some(column),
                            Some(length as i64),
                            Some(&format!("[{link_text}]({link_destination})")),
                        )),
                    );
                }
            }
        }
    }
}
