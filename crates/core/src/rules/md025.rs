//! MD025: 最上位の見出しが複数ある。

use super::{add_error_context, Rule};
use crate::doc::is_non_content;
use crate::engine::{ErrorInfo, Params};
use crate::helpers::front_matter_has_title;
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD025", "single-title", "single-h1"],
    description: "Multiple top-level headings in the same document",
    tags: &["headings"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let level = js::number_or(params.cfg("level"), 1.0);
    let matching: Vec<_> = params
        .filter(&[T::AtxHeading, T::SetextHeading])
        .iter()
        .copied()
        .filter(|&h| level == doc.heading_level(h) as f64 && !doc.is_docfx_tab(Some(h)))
        .collect();
    if matching.is_empty() {
        return;
    }
    let found_title =
        front_matter_has_title(params.front_matter_lines, params.cfg("front_matter_title"));
    let mut has_top = found_title;
    if !has_top {
        let roots = doc.roots();
        // `tokens.slice(0, tokens.indexOf(heading))`。最上位になければ -1（末尾を除く全部）になる。
        let end = roots
            .iter()
            .position(|&r| r == matching[0])
            .unwrap_or(roots.len().saturating_sub(1));
        has_top = roots[..end]
            .iter()
            .all(|&t| is_non_content(doc.kind(t)) || doc.is_html_flow_comment(t));
    }
    if has_top {
        for &heading in matching.iter().skip(usize::from(!found_title)) {
            add_error_context(
                errors,
                doc.get(heading).start_line as usize,
                &doc.heading_text(heading),
                false,
                false,
                None,
                None,
            );
        }
    }
}
