//! MD022: 見出しの前後に空行を置く。

use super::{add_error_detail_if, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers::is_blank_line;
use crate::js;
use crate::parse::{Id, T};
use serde_json::Value;

pub const RULE: Rule = Rule {
    names: &["MD022", "blanks-around-headings"],
    description: "Headings should be surrounded by blank lines",
    tags: &["headings", "blank_lines"],
    uses_tokens: true,
    run,
};

/// `getLinesFunction`: 見出しの階層ごとの行数。
fn lines_function(param: Option<&Value>) -> impl Fn(usize) -> f64 {
    let mut per_level = [1.0f64; 6];
    let mut array = false;
    if let Some(Value::Array(items)) = param {
        array = true;
        for (i, v) in items.iter().take(6).enumerate() {
            per_level[i] = js::number(Some(v));
        }
    }
    let single = js::number_or(param, 1.0);
    move |level| if array { per_level[level - 1] } else { single }
}

fn get_line<'a>(
    lines: &[&'a str],
    index: isize,
    front: &[&'a str],
    include_front: bool,
) -> &'a str {
    if index >= 0 && (index as usize) < lines.len() {
        return lines[index as usize];
    }
    if include_front && !front.is_empty() && index < 0 && index >= -(front.len() as isize) {
        return front[(front.len() as isize + index) as usize];
    }
    ""
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let above = lines_function(params.cfg("lines_above"));
    let below = lines_function(params.cfg("lines_below"));
    let include_front = js::truthy(params.cfg("include_front_matter"));
    let lines = params.lines;
    let front = params.front_matter_lines;
    let prefixes: Vec<Id> = params
        .filter(&[T::BlockQuotePrefix, T::LinePrefix])
        .to_vec();
    for &heading in params.filter(&[T::AtxHeading, T::SetextHeading]).iter() {
        let t = doc.get(heading);
        let (start_line, end_line) = (t.start_line as usize, t.end_line as usize);
        let line = js::trim(lines[start_line - 1]).to_string();
        let level = doc.heading_level(heading);

        let lines_above = above(level);
        if lines_above >= 0.0 {
            let mut actual = 0usize;
            while (actual as f64) < lines_above
                && is_blank_line(Some(get_line(
                    lines,
                    start_line as isize - 2 - actual as isize,
                    front,
                    include_front,
                )))
            {
                actual += 1;
            }
            let count = (lines_above - actual as f64).max(0.0) as usize;
            add_error_detail_if(
                errors,
                start_line,
                &js::number_to_string(lines_above),
                &actual.to_string(),
                Some("Above"),
                Some(line.clone()),
                None,
                Some(fix(
                    None,
                    None,
                    None,
                    Some(&doc.block_quote_prefix_text(&prefixes, start_line as u32 - 1, count)),
                )),
            );
        }
        let lines_below = below(level);
        if lines_below >= 0.0 {
            let mut actual = 0usize;
            while (actual as f64) < lines_below
                && is_blank_line(Some(get_line(
                    lines,
                    (end_line + actual) as isize,
                    front,
                    false,
                )))
            {
                actual += 1;
            }
            let count = (lines_below - actual as f64).max(0.0) as usize;
            add_error_detail_if(
                errors,
                start_line,
                &js::number_to_string(lines_below),
                &actual.to_string(),
                Some("Below"),
                Some(line),
                None,
                Some(fix(
                    Some(end_line + 1),
                    None,
                    None,
                    Some(&doc.block_quote_prefix_text(&prefixes, end_line as u32 + 1, count)),
                )),
            );
        }
    }
}
