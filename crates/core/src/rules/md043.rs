//! MD043: 必須の見出し構造。

use super::{add_error, add_error_detail_if, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers;
use crate::js;
use crate::parse::T;
use serde_json::Value;

pub const RULE: Rule = Rule {
    names: &["MD043", "required-headings"],
    description: "Required heading structure",
    tags: &["headings"],
    uses_tokens: true,
    run,
};

lazy_regex!(headings_items_re, r"^(?:[*+?]|\^+|[#%]{1,6}\s+\S.*)$");
lazy_regex!(prefixed_heading_parts_re, r"^([#%]{1,6})\s+(\S.*)$");
lazy_regex!(loop_heading_re, r"^\^+$");
lazy_regex!(can_match_nothing_re, r"^(?:\*|\^+)$");

const MAXIMUM_LOOPS_ALLOWED: i64 = 1000;

fn heading_is_expected(actual: &str, expected: &str, match_case: bool) -> bool {
    if expected.starts_with('%') {
        let (Some(a), Some(e)) = (
            prefixed_heading_parts_re().captures(actual),
            prefixed_heading_parts_re().captures(expected),
        ) else {
            return false;
        };
        if a[1].len() != e[1].len() {
            return false;
        }
        return match helpers::cached_regex(&e[2], !match_case) {
            Some(re) => helpers::regex_test(&re, &a[2]),
            None => false,
        };
    }
    if match_case {
        actual == expected
    } else {
        js::lower(actual) == js::lower(expected)
    }
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let headings = params.cfg("headings");
    if !js::truthy(headings) {
        return;
    }
    let Some(Value::Array(items)) = headings else {
        return;
    };
    let required: Vec<String> = items
        .iter()
        .map(|v| {
            let s = js::to_string(v);
            if headings_items_re().is_match(&s) {
                s
            } else {
                "[Invalid syntax]".to_string()
            }
        })
        .collect();
    let match_case = js::truthy(params.cfg("match_case"));
    let mut i: usize = 0;
    let mut remaining_loops = MAXIMUM_LOOPS_ALLOWED;
    let mut allow_any_match_fallback = false;
    let mut has_error = false;

    let get_expected = |i: &mut usize, skip_loop: bool| -> String {
        loop {
            let item = required.get(*i).filter(|s| !s.is_empty());
            *i += 1;
            let expected = item.cloned().unwrap_or_else(|| "[No heading]".to_string());
            if !(skip_loop && loop_heading_re().is_match(&expected)) {
                return expected;
            }
        }
    };

    for &heading in params.filter(&[T::AtxHeading, T::SetextHeading]).iter() {
        let text = doc.heading_text(heading);
        let level = doc.heading_level(heading);
        let actual = format!("{} {}", "#".repeat(level), text);
        let start_line = doc.get(heading).start_line as usize;
        let mut expected = get_expected(&mut i, false);
        if expected.starts_with('^') {
            let current = i;
            let next_expected = get_expected(&mut i, true);
            if heading_is_expected(&actual, &next_expected, match_case) {
                expected = next_expected;
            } else {
                remaining_loops -= 1;
                let mut j = current as isize - 2;
                while j >= 0 {
                    if required[j as usize] == expected {
                        i = j as usize + 1;
                        expected = get_expected(&mut i, false);
                        break;
                    }
                    j -= 1;
                }
                if j < 0 {
                    expected = next_expected;
                }
            }
        }
        if remaining_loops < 0 {
            add_error(
                errors,
                start_line,
                Some("Too many loops".to_string()),
                Some(format!("Limit: {MAXIMUM_LOOPS_ALLOWED}")),
                None,
                None,
            );
            has_error = true;
            break;
        } else if expected == "*" {
            let next_expected = get_expected(&mut i, true);
            if !heading_is_expected(&actual, &next_expected, match_case) {
                allow_any_match_fallback = true;
                i -= 1;
            }
        } else if expected == "+" {
            allow_any_match_fallback = true;
        } else if expected == "?" {
            // 何にでも一致する
        } else if heading_is_expected(&actual, &expected, match_case) {
            allow_any_match_fallback = false;
        } else if allow_any_match_fallback {
            i -= 1;
        } else {
            add_error_detail_if(
                errors, start_line, &expected, &actual, None, None, None, None,
            );
            has_error = true;
            break;
        }
    }
    let remaining: Vec<&String> = required
        .iter()
        .skip(i)
        .filter(|h| !can_match_nothing_re().is_match(h))
        .collect();
    if !has_error && !remaining.is_empty() {
        add_error_detail_if(
            errors,
            params.lines.len(),
            remaining[0],
            "[End of file]",
            None,
            None,
            None,
            None,
        );
    }
}
