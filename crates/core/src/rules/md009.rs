//! MD009: 行末の空白。

use super::{add_error, add_range_to_set, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;
use std::collections::BTreeSet;

pub const RULE: Rule = Rule {
    names: &["MD009", "no-trailing-spaces"],
    description: "Trailing spaces",
    tags: &["whitespace"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let br_spaces = js::number_or(params.cfg("br_spaces"), 2.0);
    let include_code = params.cfg("code_blocks").is_some() && js::truthy(params.cfg("code_blocks"));
    let list_item_empty_lines = js::truthy(params.cfg("list_item_empty_lines"));
    let strict = js::truthy(params.cfg("strict"));

    let mut code_block_lines: BTreeSet<i64> = BTreeSet::new();
    if !include_code {
        for &block in params.filter(&[T::CodeFenced]).iter() {
            let t = doc.get(block);
            add_range_to_set(
                &mut code_block_lines,
                t.start_line as i64 + 1,
                t.end_line as i64 - 1,
            );
        }
        for &block in params.filter(&[T::CodeIndented]).iter() {
            let t = doc.get(block);
            add_range_to_set(
                &mut code_block_lines,
                t.start_line as i64,
                t.end_line as i64,
            );
        }
    }

    let mut list_item_lines: BTreeSet<i64> = BTreeSet::new();
    if list_item_empty_lines {
        for &list in params.filter(&[T::ListOrdered, T::ListUnordered]).iter() {
            let t = doc.get(list);
            add_range_to_set(&mut list_item_lines, t.start_line as i64, t.end_line as i64);
            let mut trailing_indent = true;
            for child in doc.children(list).into_iter().rev() {
                match doc.kind(child) {
                    T::Content => trailing_indent = false,
                    T::ListItemIndent => {
                        if trailing_indent {
                            list_item_lines.remove(&(doc.get(child).start_line as i64));
                        }
                    }
                    T::ListItemPrefix => trailing_indent = true,
                    _ => {}
                }
            }
        }
    }

    let mut paragraph_lines: BTreeSet<i64> = BTreeSet::new();
    let mut code_inline_lines: BTreeSet<i64> = BTreeSet::new();
    if strict {
        for &p in params.filter(&[T::Paragraph]).iter() {
            let t = doc.get(p);
            add_range_to_set(
                &mut paragraph_lines,
                t.start_line as i64,
                t.end_line as i64 - 1,
            );
        }
        for &c in params.filter(&[T::CodeText]).iter() {
            let t = doc.get(c);
            add_range_to_set(
                &mut code_inline_lines,
                t.start_line as i64,
                t.end_line as i64 - 1,
            );
        }
    }

    let expected = if br_spaces < 2.0 { 0.0 } else { br_spaces };
    for (index, line) in params.lines.iter().enumerate() {
        let line_number = (index + 1) as i64;
        let trailing = js::len(line) - js::len(js::trim_end(line));
        if trailing > 0
            && !code_block_lines.contains(&line_number)
            && !list_item_lines.contains(&line_number)
            && ((expected != trailing as f64)
                || (strict
                    && (!paragraph_lines.contains(&line_number)
                        || code_inline_lines.contains(&line_number))))
        {
            let column = js::len(line) - trailing + 1;
            let detail = format!(
                "Expected: {}{}; Actual: {}",
                if expected == 0.0 { "" } else { "0 or " },
                js::number_to_string(expected),
                trailing
            );
            add_error(
                errors,
                line_number as usize,
                Some(detail),
                None,
                Some([column, trailing]),
                Some(fix(None, Some(column), Some(trailing as i64), None)),
            );
        }
    }
}
