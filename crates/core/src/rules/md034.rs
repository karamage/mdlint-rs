//! MD034: URL の直書き。

use super::{add_error_context, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD034", "no-bare-urls"],
    description: "Bare URL used",
    tags: &["links", "url"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let allowed = |id: Id| -> bool {
        if doc.kind(id) != T::LiteralAutolink || doc.get(id).in_html_flow {
            return false;
        }
        // 親がなければ siblings は undefined なので条件は成立しない（許可）
        let Some(parent) = doc.parent(id) else {
            return true;
        };
        let siblings = doc.children(parent);
        let index = siblings.iter().position(|&s| s == id).unwrap();
        // `siblings.at(index - 1)` は添字 -1 のとき末尾を指す
        let prev = siblings[(index + siblings.len() - 1) % siblings.len()];
        let next = siblings.get(index + 1).copied();
        let surrounded = next.is_some_and(|next| {
            doc.kind(prev) == T::Data
                && doc.kind(next) == T::Data
                && doc.text(prev).ends_with('<')
                && doc.text(next).starts_with('>')
        });
        !surrounded
    };
    let transform = |id: Id| -> Option<Vec<Id>> {
        let children = doc.children(id);
        let mut result = Vec::new();
        let mut i = 0;
        while i < children.len() {
            let current = children[i];
            match doc.html_tag_info(current) {
                Some((false, open_name)) => {
                    let mut count = 1;
                    for j in i + 1..children.len() {
                        if let Some((close, name)) = doc.html_tag_info(children[j]) {
                            if name == open_name {
                                if close {
                                    count -= 1;
                                    if count == 0 {
                                        i = j;
                                        break;
                                    }
                                } else {
                                    count += 1;
                                }
                            }
                        }
                    }
                }
                _ => result.push(current),
            }
            i += 1;
        }
        Some(result)
    };
    for token in doc.filter_by_predicate(&doc.roots(), allowed, Some(transform)) {
        let t = doc.get(token);
        let column = t.start_column as usize;
        let length = (t.end_column - t.start_column) as usize;
        let text = doc.text(token);
        add_error_context(
            errors,
            t.start_line as usize,
            text,
            false,
            false,
            Some([column, length]),
            Some(fix(
                None,
                Some(column),
                Some(length as i64),
                Some(&format!("<{text}>")),
            )),
        );
    }
}
