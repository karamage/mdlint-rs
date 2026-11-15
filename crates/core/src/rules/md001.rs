//! MD001: 見出しの階層は 1 つずつ増やす。

use super::{add_error_detail_if, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers::front_matter_has_title;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD001", "heading-increment"],
    description: "Heading levels should only increment by one level at a time",
    tags: &["headings"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let has_title =
        front_matter_has_title(params.front_matter_lines, params.cfg("front_matter_title"));
    // Number.MAX_SAFE_INTEGER
    let mut prev_level: usize = if has_title { 1 } else { 9007199254740991 };
    for &heading in params.filter(&[T::AtxHeading, T::SetextHeading]).iter() {
        let level = params.doc.heading_level(heading);
        if level > prev_level {
            add_error_detail_if(
                errors,
                params.doc.get(heading).start_line as usize,
                &format!("h{}", prev_level + 1),
                &format!("h{level}"),
                None,
                None,
                None,
                None,
            );
        }
        prev_level = level;
    }
}
