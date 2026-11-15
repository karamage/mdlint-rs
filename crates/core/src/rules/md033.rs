//! MD033: インライン HTML。

use super::{add_error, first_line, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use serde_json::Value;

pub const RULE: Rule = Rule {
    names: &["MD033", "no-inline-html"],
    description: "Inline HTML",
    tags: &["html"],
    uses_tokens: true,
    run,
};

fn lower_array(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| js::lower(&js::to_string(v)).into_owned())
            .collect(),
        _ => Vec::new(),
    }
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let allowed = lower_array(params.cfg("allowed_elements"));
    let table_allowed = if js::truthy(params.cfg("table_allowed_elements")) {
        lower_array(params.cfg("table_allowed_elements"))
    } else {
        lower_array(params.cfg("allowed_elements"))
    };
    for &token in params.filter_html(&[T::HtmlText]).iter() {
        let Some((close, name)) = doc.html_tag_info(token) else {
            continue;
        };
        if close {
            continue;
        }
        let element = js::lower(name).into_owned();
        let in_table = doc.parent_of_type(token, &[T::Table]).is_some();
        if (in_table || !allowed.contains(&element))
            && (!in_table || !table_allowed.contains(&element))
        {
            let t = doc.get(token);
            add_error(
                errors,
                t.start_line as usize,
                Some(format!("Element: {name}")),
                None,
                Some([
                    t.start_column as usize,
                    js::len(first_line(doc.text(token))),
                ]),
                None,
            );
        }
    }
}
