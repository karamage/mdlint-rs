//! MD005: 同じ階層のリスト項目のインデントが揃っていない。

use super::{add_error, add_error_detail_if, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD005", "list-indent"],
    description: "Inconsistent indentation for list items at the same level",
    tags: &["bullet", "ul", "indentation"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    for &list in params.filter(&[T::ListOrdered, T::ListUnordered]).iter() {
        let list_token = doc.get(list);
        let expected_indent = list_token.start_column as i64 - 1;
        let mut expected_end: i64 = 0;
        let mut end_matching = false;
        for prefix in doc.children_of(list, &[T::ListItemPrefix]) {
            let token = doc.get(prefix);
            let line_number = token.start_line as usize;
            let actual_indent = token.start_column as i64 - 1;
            let range = Some([1, token.end_column as usize - 1]);
            if doc.kind(list) == T::ListUnordered {
                add_error_detail_if(
                    errors,
                    line_number,
                    &expected_indent.to_string(),
                    &actual_indent.to_string(),
                    None,
                    None,
                    range,
                    None,
                );
            } else {
                let marker_length = js::len(js::trim(doc.text(prefix))) as i64;
                let actual_end = token.start_column as i64 + marker_length - 1;
                if expected_end == 0 {
                    expected_end = actual_end;
                }
                if expected_indent != actual_indent || end_matching {
                    if expected_end == actual_end {
                        end_matching = true;
                    } else {
                        let detail = if end_matching {
                            format!("Expected: ({expected_end}); Actual: ({actual_end})")
                        } else {
                            format!("Expected: {expected_indent}; Actual: {actual_indent}")
                        };
                        let expected = if end_matching {
                            expected_end - marker_length
                        } else {
                            expected_indent
                        };
                        let actual = if end_matching {
                            actual_end - marker_length
                        } else {
                            actual_indent
                        };
                        add_error(
                            errors,
                            line_number,
                            Some(detail),
                            None,
                            range,
                            Some(fix(
                                None,
                                Some((actual.min(expected) + 1) as usize),
                                Some((actual - expected).max(0)),
                                Some(&" ".repeat((expected - actual).max(0) as usize)),
                            )),
                        );
                    }
                }
            }
        }
    }
}
