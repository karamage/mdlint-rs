//! MD018: ATX 見出しの `#` の後ろに空白がない。

use super::{add_error_context, add_range_to_set, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use std::collections::BTreeSet;

pub const RULE: Rule = Rule {
    names: &["MD018", "no-missing-space-atx"],
    description: "No space after hash on atx style heading",
    tags: &["headings", "atx", "spaces"],
    uses_tokens: true,
    run,
};

lazy_regex!(missing_space_re, r"^#+[^# \t]");
lazy_regex!(trailing_hash_re, r"#\s*$");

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
        if !ignore_lines.contains(&(index as i64 + 1))
            && missing_space_re().is_match(line)
            && !trailing_hash_re().is_match(line)
            && !line.starts_with("#\u{FE0F}\u{20E3}")
        {
            let hash_count = line.bytes().take_while(|&b| b == b'#').count();
            add_error_context(
                errors,
                index + 1,
                js::trim(line),
                false,
                false,
                Some([1, hash_count + 1]),
                Some(fix(None, Some(hash_count + 1), None, Some(" "))),
            );
        }
    }
}
