//! MD013: 行の長さ。

use super::{add_error_detail_if, add_range_to_set, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use std::collections::BTreeSet;

pub const RULE: Rule = Rule {
    names: &["MD013", "line-length"],
    description: "Line length",
    tags: &["line_length"],
    uses_tokens: true,
    run,
};

lazy_regex!(not_wrappable_re, r"^(?:[#>\s]*\s)?\S*$");

/// 末尾の空白以外の連続部分を `#` に置き換える（`/\S*$/` の `replaceFirst("#")`）。
fn replace_last_run(line: &str) -> String {
    let trimmed = line.trim_end_matches(|c: char| !js::is_space(c));
    format!("{trimmed}#")
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let line_length = js::number_or(params.cfg("line_length"), 80.0);
    let heading_line_length = js::number_or(params.cfg("heading_line_length"), line_length);
    let code_line_length = js::number_or(params.cfg("code_block_line_length"), line_length);
    let strict = js::truthy(params.cfg("strict"));
    let stern = js::truthy(params.cfg("stern"));
    let include_code = js::default_true(params.cfg("code_blocks"));
    let include_tables = js::default_true(params.cfg("tables"));
    let include_headings = js::default_true(params.cfg("headings"));

    let collect = |types: &[T]| -> BTreeSet<i64> {
        let mut set = BTreeSet::new();
        for &id in params.filter(types).iter() {
            let t = doc.get(id);
            add_range_to_set(&mut set, t.start_line as i64, t.end_line as i64);
        }
        set
    };
    let heading_lines = collect(&[T::AtxHeading, T::SetextHeading]);
    let code_lines = collect(&[T::CodeFenced, T::CodeIndented]);
    let table_lines = collect(&[T::Table]);
    let link_lines = collect(&[T::Autolink, T::Image, T::Link, T::LiteralAutolink]);
    let mut paragraph_data_lines: BTreeSet<i64> = BTreeSet::new();
    for &paragraph in params.filter(&[T::Paragraph]).iter() {
        for data in doc.descendants(&[paragraph], &[&[T::Data]]) {
            let t = doc.get(data);
            add_range_to_set(
                &mut paragraph_data_lines,
                t.start_line as i64,
                t.end_line as i64,
            );
        }
    }
    let link_only_lines: BTreeSet<i64> = link_lines
        .difference(&paragraph_data_lines)
        .copied()
        .collect();
    let definition_indices = &params.reference_data().definition_line_indices;

    for (index, line) in params.lines.iter().enumerate() {
        let line_number = (index + 1) as i64;
        let is_heading = heading_lines.contains(&line_number);
        let in_code = code_lines.contains(&line_number);
        let in_table = table_lines.contains(&line_number);
        let max_length = if in_code {
            code_line_length
        } else if is_heading {
            heading_line_length
        } else {
            line_length
        };
        let len = js::len(line);
        let text_len = if strict || stern {
            len
        } else {
            js::len(&replace_last_run(line))
        };
        if max_length > 0.0
            && (include_code || !in_code)
            && (include_tables || !in_table)
            && (include_headings || !is_heading)
            && !definition_indices.contains(&index)
            && (strict
                || (!(stern && not_wrappable_re().is_match(line))
                    && !link_only_lines.contains(&line_number)))
            && text_len as f64 > max_length
        {
            add_error_detail_if(
                errors,
                line_number as usize,
                &js::number_to_string(max_length),
                &len.to_string(),
                None,
                None,
                Some([
                    (max_length + 1.0) as usize,
                    (len as f64 - max_length) as usize,
                ]),
                None,
            );
        }
    }
}
