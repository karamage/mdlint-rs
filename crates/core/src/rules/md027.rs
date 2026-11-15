//! MD027: 引用記号の後ろに空白が複数ある。

use super::{add_error_context, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD027", "no-multiple-space-blockquote"],
    description: "Multiple spaces after blockquote symbol",
    tags: &["blockquote", "whitespace", "indentation"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let include_list_items = js::default_true(params.cfg("list_items"));
    let list_types = [T::ListOrdered, T::ListUnordered];
    for &id in params.filter(&[T::LinePrefix]).iter() {
        let token = doc.get(id);
        let code_indented =
            token.parent != crate::parse::NONE && doc.kind(token.parent) == T::CodeIndented;
        let siblings = doc.siblings(id);
        let index = siblings.iter().position(|&s| s == id).unwrap();
        let prev_is_prefix = index > 0 && doc.kind(siblings[index - 1]) == T::BlockQuotePrefix;
        let next_is_list = siblings
            .get(index + 1)
            .is_some_and(|&s| list_types.contains(&doc.kind(s)));
        if !code_indented
            && prev_is_prefix
            && (include_list_items
                || (!next_is_list && doc.parent_of_type(id, &list_types).is_none()))
        {
            let length = js::len(doc.text(id));
            add_error_context(
                errors,
                token.start_line as usize,
                params.lines[token.start_line as usize - 1],
                false,
                false,
                Some([token.start_column as usize, length]),
                Some(fix(
                    None,
                    Some(token.start_column as usize),
                    Some(length as i64),
                    None,
                )),
            );
        }
    }
}
