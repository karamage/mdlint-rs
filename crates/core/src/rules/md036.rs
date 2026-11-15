//! MD036: 見出しの代わりに強調を使っている。

use super::{add_error_context, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers::{self, ALL_PUNCTUATION};
use crate::js;
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD036", "no-emphasis-as-heading"],
    description: "Emphasis used instead of a heading",
    tags: &["headings", "emphasis"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let punctuation = match params.cfg("punctuation") {
        None => ALL_PUNCTUATION.to_string(),
        Some(v) => js::to_string(v),
    };
    // 上流は文字クラスの中身をエスケープしない
    let Some(re) = helpers::cached_regex(&format!("[{punctuation}]$"), false) else {
        return;
    };
    let meaningful = |id: Id| {
        !(doc.kind(id) == T::HtmlText
            || (doc.kind(id) == T::Data && js::trim(doc.text(id)).is_empty()))
    };
    let paragraphs: Vec<Id> = params
        .filter_html(&[T::Paragraph])
        .iter()
        .copied()
        .filter(|&p| {
            let Some(content) = doc.parent(p) else {
                return false;
            };
            if doc.kind(content) != T::Content {
                return false;
            }
            let ok_grandparent = match doc.parent(content) {
                None => true,
                Some(g) => doc.kind(g) == T::HtmlFlow && doc.parent(g).is_none(),
            };
            ok_grandparent
                && doc
                    .children(p)
                    .into_iter()
                    .filter(|&c| meaningful(c))
                    .count()
                    == 1
        })
        .collect();
    for path in [[T::Emphasis, T::EmphasisText], [T::Strong, T::StrongText]] {
        for text_token in doc.descendants(&paragraphs, &[&[path[0]], &[path[1]]]) {
            let children = doc.children(text_token);
            if children.len() == 1
                && doc.kind(children[0]) == T::Data
                && !matches!(re.is_match(doc.text(text_token)), Ok(true))
            {
                add_error_context(
                    errors,
                    doc.get(text_token).start_line as usize,
                    doc.text(text_token),
                    false,
                    false,
                    None,
                    None,
                );
            }
        }
    }
}
