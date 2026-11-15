//! MD024: 同じ内容の見出しが複数ある。

use super::{add_error_context, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD024", "no-duplicate-heading"],
    description: "Multiple headings with the same content",
    tags: &["headings"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let siblings_only = js::truthy(params.cfg("siblings_only"));
    // 添字は見出しの階層（0 番は未使用）。
    let mut known: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
    let mut last_level = 1usize;
    let mut current = 1usize;
    for &heading in params.filter(&[T::AtxHeading, T::SetextHeading]).iter() {
        let text = doc.heading_text(heading);
        if siblings_only {
            let new_level = doc.heading_level(heading);
            while last_level < new_level {
                last_level += 1;
                if known.len() <= last_level {
                    known.resize(last_level + 1, Vec::new());
                }
                known[last_level] = Vec::new();
            }
            while last_level > new_level {
                known[last_level] = Vec::new();
                last_level -= 1;
            }
            current = new_level;
        }
        if known[current].contains(&text) {
            add_error_context(
                errors,
                doc.get(heading).start_line as usize,
                js::trim(&text),
                false,
                false,
                None,
                None,
            );
        } else {
            known[current].push(text);
        }
    }
}
