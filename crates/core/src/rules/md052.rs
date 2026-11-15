//! MD052: 参照リンク・画像のラベルが定義されていること。

use super::{add_error, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use serde_json::Value;

pub const RULE: Rule = Rule {
    names: &["MD052", "reference-links-images"],
    description: "Reference links and images should use a label that is defined",
    tags: &["images", "links"],
    uses_tokens: false,
    run,
};

pub(super) fn string_set(value: Option<&Value>, default: &[&str]) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items.iter().map(js::to_string).collect(),
        _ => default.iter().map(|s| s.to_string()).collect(),
    }
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let shortcut_syntax = js::truthy(params.cfg("shortcut_syntax"));
    let ignored = string_set(params.cfg("ignored_labels"), &["x"]);
    let data = params.reference_data();
    let mut entries: Vec<&(String, Vec<[usize; 3]>)> = data.references.entries.iter().collect();
    if shortcut_syntax {
        entries.extend(data.shortcuts.entries.iter());
    }
    for (label, datas) in entries {
        if !data.definitions.contains_key(label) && !ignored.contains(label) {
            for &[line_index, index, length] in datas {
                let context = js::slice(params.lines[line_index], index, index + length);
                add_error(
                    errors,
                    line_index + 1,
                    Some(format!(
                        "Missing link or image reference definition: \"{label}\""
                    )),
                    Some(context.to_string()),
                    Some([index + 1, js::len(context)]),
                    None,
                );
            }
        }
    }
}
