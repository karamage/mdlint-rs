//! MD044: 固有名詞の大文字小文字。

use super::{add_error_detail_if, fix, has_overlap, Rule, Span};
use crate::doc::Doc;
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::{self, Id, T};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::HashSet;

pub const RULE: Rule = Rule {
    names: &["MD044", "proper-names"],
    description: "Proper names should have the correct capitalization",
    tags: &["spelling"],
    uses_tokens: true,
    run,
};

/// `a.localeCompare(b)` の近似（大文字小文字を無視して比べ、同じなら小文字を先にする）。
/// ICU の照合順序そのものではないので、記号や非 ASCII の並びは上流と異なりうる。
fn locale_compare(a: &str, b: &str) -> Ordering {
    let la = a.to_lowercase();
    let lb = b.to_lowercase();
    la.cmp(&lb).then_with(|| {
        for (x, y) in a.chars().zip(b.chars()) {
            if x != y {
                return if x.is_lowercase() {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
        }
        Ordering::Equal
    })
}

fn is_non_word(c: char) -> bool {
    !(c.is_ascii_alphanumeric() || c == '_')
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let mut names: Vec<String> = match params.cfg("names") {
        Some(Value::Array(items)) => items.iter().map(js::to_string).collect(),
        _ => Vec::new(),
    };
    names.sort_by(|a, b| {
        js::len(b)
            .cmp(&js::len(a))
            .then_with(|| locale_compare(a, b))
    });
    if names.is_empty() {
        return;
    }
    let include_code = js::default_true(params.cfg("code_blocks"));
    let include_html = js::default_true(params.cfg("html_elements"));
    let mut scanned = vec![T::Data];
    if include_code {
        scanned.extend([T::CodeFlowValue, T::CodeTextData]);
    }
    if include_html {
        scanned.extend([T::HtmlFlowData, T::HtmlTextData]);
    }
    let content_tokens = doc.filter_by_predicate(
        &doc.roots(),
        |id| scanned.contains(&doc.kind(id)),
        Some(|id: Id| {
            Some(
                doc.children(id)
                    .into_iter()
                    .filter(|&c| {
                        !matches!(
                            doc.kind(c),
                            T::CodeFencedFence | T::Definition | T::Reference | T::Resource
                        )
                    })
                    .collect(),
            )
        }),
    );
    let mut exclusions: Vec<Span> = Vec::new();
    let mut scanned_tokens: HashSet<Id> = HashSet::new();
    for name in &names {
        if name.is_empty() {
            // 上流は空文字列で無限ループする
            continue;
        }
        let start_pattern = if name.chars().next().is_some_and(is_non_word) {
            ""
        } else {
            "\\b_*"
        };
        let end_pattern = if name.chars().next_back().is_some_and(is_non_word) {
            ""
        } else {
            "_*\\b"
        };
        let pattern = format!("({start_pattern})({}){end_pattern}", js::escape_regex(name));
        let Ok(re) = js::regex(&pattern, true) else {
            continue;
        };
        for &token in &content_tokens {
            let t = doc.get(token);
            let text = doc.text(token);
            for caps in re.captures_iter(text).flatten() {
                let whole = caps.get(0).unwrap();
                let left = caps.get(1).unwrap().as_str();
                let matched = caps.get(2).unwrap().as_str();
                let column = t.start_column as i64
                    + js::utf16_index(text, whole.start()) as i64
                    + js::len(left) as i64;
                let length = js::len(matched) as i64;
                let line = t.start_line as i64;
                let name_range: Span = (line, column, line, column + length - 1);
                if !names.iter().any(|n| n == matched)
                    && !exclusions.iter().any(|&e| has_overlap(e, name_range))
                {
                    let mut autolink_ranges: Vec<Span> = Vec::new();
                    if scanned_tokens.insert(token) {
                        let parsed = Doc::new(parse::parse(text));
                        autolink_ranges = parsed
                            .filter(&[T::LiteralAutolink], false)
                            .iter()
                            .map(|&a| {
                                let at = parsed.get(a);
                                (
                                    line,
                                    t.start_column as i64 + at.start_column as i64 - 1,
                                    line,
                                    // 上流の `token.endColumn + tok.endColumn - 1` をそのまま再現する
                                    t.end_column as i64 + at.end_column as i64 - 1,
                                )
                            })
                            .collect();
                        exclusions.extend(autolink_ranges.iter().copied());
                    }
                    if !autolink_ranges.iter().any(|&a| has_overlap(a, name_range)) {
                        add_error_detail_if(
                            errors,
                            t.start_line as usize,
                            name,
                            matched,
                            None,
                            None,
                            Some([column as usize, length as usize]),
                            Some(fix(None, Some(column as usize), Some(length), Some(name))),
                        );
                    }
                }
                exclusions.push(name_range);
            }
        }
    }
}
