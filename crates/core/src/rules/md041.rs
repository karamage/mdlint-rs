//! MD041: ファイルの先頭行は最上位の見出しにする。

use super::{add_error_context, Rule};
use crate::doc::is_non_content;
use crate::engine::{ErrorInfo, Params};
use crate::helpers::front_matter_has_title;
use crate::js;
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD041", "first-line-heading", "first-line-h1"],
    description: "First line in a file should be a top-level heading",
    tags: &["headings"],
    uses_tokens: true,
    run,
};

fn html_flow_tag_name(params: &Params, id: Id) -> Option<String> {
    let doc = params.doc;
    if doc.kind(id) != T::HtmlFlow {
        return None;
    }
    let texts = doc.filter_in(&doc.children(id), &[T::HtmlText], true);
    let first = *texts.first()?;
    doc.html_tag_info(first)
        .map(|(_, name)| js::lower(name).into_owned())
}

fn is_heading_tag(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 2 && b[0] == b'h' && (b'1'..=b'6').contains(&b[1])
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let allow_preamble = js::truthy(params.cfg("allow_preamble"));
    let level = js::number_or(params.cfg("level"), 1.0);
    if front_matter_has_title(params.front_matter_lines, params.cfg("front_matter_title")) {
        return;
    }
    let mut error_line = 0usize;
    for token in doc.roots() {
        let kind = doc.kind(token);
        if is_non_content(kind) || doc.is_html_flow_comment(token) {
            continue;
        }
        let start_line = doc.get(token).start_line as usize;
        if matches!(kind, T::AtxHeading | T::SetextHeading) {
            if doc.heading_level(token) as f64 != level {
                error_line = start_line;
            }
            break;
        }
        match html_flow_tag_name(params, token) {
            Some(tag) if is_heading_tag(&tag) => {
                if tag != format!("h{}", js::number_to_string(level)) {
                    error_line = start_line;
                }
                break;
            }
            _ => {
                if !allow_preamble {
                    error_line = start_line;
                    break;
                }
            }
        }
    }
    if error_line > 0 {
        add_error_context(
            errors,
            error_line,
            params.lines[error_line - 1],
            false,
            false,
            None,
            None,
        );
    }
}
