//! MD004: 順序なしリストの書式。

use super::{add_error_detail_if, fix, string_or, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD004", "ul-style"],
    description: "Unordered list style",
    tags: &["bullet", "ul"],
    uses_tokens: true,
    run,
};

fn marker_to_style(marker: &str) -> &'static str {
    match marker {
        "-" => "dash",
        "+" => "plus",
        _ => "asterisk",
    }
}

fn style_to_marker(style: &str) -> &'static str {
    match style {
        "dash" => "-",
        "plus" => "+",
        _ => "*",
    }
}

fn different_item_style(style: &str) -> &'static str {
    match style {
        "dash" => "plus",
        "plus" => "asterisk",
        _ => "dash",
    }
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let style = string_or(params.cfg("style"), "consistent");
    let valid = ["asterisk", "consistent", "dash", "plus", "sublist"];
    let mut expected_style: String = if valid.contains(&style.as_str()) {
        style.clone()
    } else {
        "dash".to_string()
    };
    let mut nesting_styles: Vec<Option<&'static str>> = Vec::new();
    for &list in params.filter(&[T::ListUnordered]).iter() {
        let mut nesting = 0usize;
        if style == "sublist" {
            let mut parent = list;
            while let Some(p) = doc.parent_of_type(parent, &[T::ListOrdered, T::ListUnordered]) {
                nesting += 1;
                parent = p;
            }
        }
        let markers = doc.descendants(&[list], &[&[T::ListItemPrefix], &[T::ListItemMarker]]);
        for marker in markers {
            let item_style = marker_to_style(doc.text(marker));
            if style == "sublist" {
                if nesting_styles.len() <= nesting {
                    nesting_styles.resize(nesting + 1, None);
                }
                if nesting_styles[nesting].is_none() {
                    let previous = if nesting == 0 {
                        None
                    } else {
                        nesting_styles[nesting - 1]
                    };
                    nesting_styles[nesting] = Some(if previous == Some(item_style) {
                        different_item_style(item_style)
                    } else {
                        item_style
                    });
                }
                expected_style = nesting_styles[nesting].unwrap().to_string();
            } else if expected_style == "consistent" {
                expected_style = item_style.to_string();
            }
            let token = doc.get(marker);
            let column = token.start_column as usize;
            let length = (token.end_column - token.start_column) as usize;
            add_error_detail_if(
                errors,
                token.start_line as usize,
                &expected_style,
                item_style,
                None,
                None,
                Some([column, length]),
                Some(fix(
                    None,
                    Some(column),
                    Some(length as i64),
                    Some(style_to_marker(&expected_style)),
                )),
            );
        }
    }
}
