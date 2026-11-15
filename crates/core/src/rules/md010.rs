//! MD010: ハードタブ。

use super::{add_error, fix, has_overlap, Rule, Span};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use serde_json::Value;
use std::collections::HashSet;

pub const RULE: Rule = Rule {
    names: &["MD010", "no-hard-tabs"],
    description: "Hard tabs",
    tags: &["whitespace", "hard_tab"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let include_code = params.cfg("code_blocks").is_none() || js::truthy(params.cfg("code_blocks"));
    let ignore_languages: HashSet<String> = match params.cfg("ignore_code_languages") {
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| js::lower(&js::to_string(v)).into_owned())
            .collect(),
        _ => HashSet::new(),
    };
    let space_multiplier = match params.cfg("spaces_per_tab") {
        None => 1.0,
        Some(v) => {
            let n = js::number(Some(v));
            // Math.max(0, NaN) は NaN
            if n.is_nan() {
                n
            } else {
                n.max(0.0)
            }
        }
    };
    let mut exclusion: Vec<T> = Vec::new();
    if include_code {
        if !ignore_languages.is_empty() {
            exclusion.push(T::CodeFenced);
        }
    } else {
        exclusion.extend([T::CodeFenced, T::CodeIndented, T::CodeText]);
    }
    let mut code_ranges: Vec<Span> = Vec::new();
    for &token in params.filter(&exclusion).iter() {
        let t = doc.get(token);
        let fenced = t.kind == T::CodeFenced;
        if fenced && !ignore_languages.is_empty() {
            let infos = doc.descendants(
                &[token],
                &[&[T::CodeFencedFence], &[T::CodeFencedFenceInfo]],
            );
            if !infos
                .iter()
                .all(|&i| ignore_languages.contains(js::lower(doc.text(i)).as_ref()))
            {
                continue;
            }
        }
        code_ranges.push((
            t.start_line as i64 + i64::from(fenced),
            if fenced { 0 } else { t.start_column as i64 },
            t.end_line as i64 - i64::from(fenced),
            if fenced {
                9007199254740991
            } else {
                t.end_column as i64
            },
        ));
    }
    for (index, line) in params.lines.iter().enumerate() {
        let line_number = index + 1;
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] != b'\t' {
                i += 1;
                continue;
            }
            let start = i;
            while i < bytes.len() && bytes[i] == b'\t' {
                i += 1;
            }
            let column = js::utf16_index(line, start) + 1;
            let length = i - start;
            let range: Span = (
                line_number as i64,
                column as i64,
                line_number as i64,
                (column + length - 1) as i64,
            );
            if !code_ranges.iter().any(|&r| has_overlap(r, range)) {
                add_error(
                    errors,
                    line_number,
                    Some(format!("Column: {column}")),
                    None,
                    Some([column, length]),
                    Some(fix(
                        None,
                        Some(column),
                        Some(length as i64),
                        Some(&js::spaces(length as f64 * space_multiplier)),
                    )),
                );
            }
        }
    }
}
