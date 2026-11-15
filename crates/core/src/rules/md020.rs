//! MD020: 閉じ ATX 見出しの `#` の内側に空白がない。

use super::{add_error_context, add_range_to_set, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use std::collections::BTreeSet;

pub const RULE: Rule = Rule {
    names: &["MD020", "no-missing-space-closed-atx"],
    description: "No space inside hashes on closed atx style heading",
    tags: &["headings", "atx_closed", "spaces"],
    uses_tokens: true,
    run,
};

lazy_regex!(
    closed_atx_re,
    r"^(#+)([ \t]*)([^# \t\\]|[^# \t][^#]*?[^# \t\\])([ \t]*)((?:\\#)?)(#+)(\s*)$"
);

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
    for (index, line) in params.lines.iter().enumerate() {
        if ignore_lines.contains(&(index as i64 + 1)) {
            continue;
        }
        let Some(caps) = closed_atx_re().captures(line) else {
            continue;
        };
        let left_hash = &caps[1];
        let left_space = caps[2].len();
        let content = &caps[3];
        let right_space = caps[4].len();
        let right_escape = &caps[5];
        let right_hash = &caps[6];
        let trail_space = js::len(&caps[7]);
        let left = left_space == 0;
        let right = right_space == 0 || !right_escape.is_empty();
        let escape_replacement = if right_escape.is_empty() {
            String::new()
        } else {
            format!("{right_escape} ")
        };
        if left || right {
            let range = if left {
                [1, left_hash.len() + 1]
            } else {
                [
                    js::len(line) - trail_space - right_hash.len(),
                    right_hash.len() + 1,
                ]
            };
            add_error_context(
                errors,
                index + 1,
                js::trim(line),
                left,
                right,
                Some(range),
                Some(fix(
                    None,
                    Some(1),
                    Some(js::len(line) as i64),
                    Some(&format!(
                        "{left_hash} {content} {escape_replacement}{right_hash}"
                    )),
                )),
            );
        }
    }
}
