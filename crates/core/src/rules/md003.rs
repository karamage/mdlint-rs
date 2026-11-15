//! MD003: 見出しの書式。

use super::{add_error_detail_if, string_or, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD003", "heading-style"],
    description: "Heading style",
    tags: &["headings"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let mut style = string_or(params.cfg("style"), "consistent");
    for &heading in params.filter(&[T::AtxHeading, T::SetextHeading]).iter() {
        let style_for_token = doc.heading_style(heading);
        if style == "consistent" {
            style = style_for_token.to_string();
        }
        if style_for_token != style {
            let h12 = doc.heading_level(heading) <= 2;
            let setext_with_atx = style == "setext_with_atx"
                && ((h12 && style_for_token == "setext") || (!h12 && style_for_token == "atx"));
            let setext_with_atx_closed = style == "setext_with_atx_closed"
                && ((h12 && style_for_token == "setext")
                    || (!h12 && style_for_token == "atx_closed"));
            if !setext_with_atx && !setext_with_atx_closed {
                let expected = match style.as_str() {
                    "setext_with_atx" => if h12 { "setext" } else { "atx" }.to_string(),
                    "setext_with_atx_closed" => {
                        if h12 { "setext" } else { "atx_closed" }.to_string()
                    }
                    other => other.to_string(),
                };
                add_error_detail_if(
                    errors,
                    doc.get(heading).start_line as usize,
                    &expected,
                    style_for_token,
                    None,
                    None,
                    None,
                    None,
                );
            }
        }
    }
}
