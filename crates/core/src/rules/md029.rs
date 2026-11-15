//! MD029: 順序付きリストの番号。

use super::{add_error_detail_if, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::{Id, T};
use serde_json::Value;

pub const RULE: Rule = Rule {
    names: &["MD029", "ol-prefix"],
    description: "Ordered list item prefix",
    tags: &["ol"],
    uses_tokens: true,
    run,
};

struct Value_ {
    start_column: usize,
    end_column: usize,
    text: String,
    number: f64,
}

fn item_value(params: &Params, prefix: Id) -> Value_ {
    let doc = params.doc;
    let value = doc
        .descendant(prefix, &[&[T::ListItemValue]])
        .expect("listItemValue");
    let t = doc.get(value);
    let text = doc.text(value).to_string();
    Value_ {
        start_column: t.start_column as usize,
        end_column: t.end_column as usize,
        number: js::number(Some(&Value::String(text.clone()))),
        text,
    }
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    // String(undefined) は "undefined"
    let style = params
        .cfg("style")
        .map_or("undefined".to_string(), js::to_string);
    for &list in params.filter(&[T::ListOrdered]).iter() {
        let prefixes = doc.descendants(&[list], &[&[T::ListItemPrefix]]);
        let mut expected: f64 = 1.0;
        let mut incrementing = false;
        let mut right_aligned = false;
        let mut zero_prefixed = false;
        if !prefixes.is_empty() {
            let first_end = doc.get(prefixes[0]).end_column;
            right_aligned = prefixes.iter().all(|&p| doc.get(p).end_column == first_end);
            if prefixes.len() > 1 {
                let first = item_value(params, prefixes[0]);
                let second = item_value(params, prefixes[1]);
                if second.number != 1.0 || first.number == 0.0 {
                    incrementing = true;
                    if first.number == 0.0 {
                        expected = 0.0;
                    }
                }
                zero_prefixed = first.text.starts_with('0');
            }
        }
        let (list_style, example) = match style.as_str() {
            "one" => ("one", "1/1/1"),
            "ordered" => ("ordered", "1/2/3"),
            "zero" => ("zero", "0/0/0"),
            _ if incrementing => ("ordered", "1/2/3"),
            _ => ("one", "1/1/1"),
        };
        if list_style == "zero" {
            expected = 0.0;
        } else if list_style == "one" {
            expected = 1.0;
        }
        for &prefix in &prefixes {
            let expected_text = js::number_to_string(expected);
            let value = item_value(params, prefix);
            let length = value.end_column - value.start_column;
            let insert = if right_aligned {
                let pad = length.saturating_sub(js::len(&expected_text));
                let ch = if zero_prefixed { "0" } else { " " };
                format!("{}{}", ch.repeat(pad), expected_text)
            } else {
                expected_text
            };
            let t = doc.get(prefix);
            add_error_detail_if(
                errors,
                t.start_line as usize,
                &js::number_to_string(expected),
                &js::number_to_string(value.number),
                Some(&format!("Style: {example}")),
                None,
                Some([
                    t.start_column as usize,
                    (t.end_column - t.start_column) as usize,
                ]),
                Some(fix(
                    None,
                    Some(value.start_column),
                    Some(length as i64),
                    Some(&insert),
                )),
            );
            if list_style == "ordered" {
                expected += 1.0;
            }
        }
    }
}
