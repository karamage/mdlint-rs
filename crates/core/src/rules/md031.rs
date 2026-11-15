//! MD031: フェンス付きコードブロックの前後に空行を置く。

use super::{add_error_context, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers::is_blank_line;
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD031", "blanks-around-fences"],
    description: "Fenced code blocks should be surrounded by blank lines",
    tags: &["code", "blank_lines"],
    uses_tokens: true,
    run,
};

lazy_regex!(code_fence_prefix_re, r"^(.*?)[`~]");

fn add_fence_error(params: &Params, errors: &mut Vec<ErrorInfo>, line_number: usize, top: bool) {
    let line = params.lines[line_number - 1];
    let fix_info = code_fence_prefix_re().captures(line).map(|caps| {
        let mut replaced = String::new();
        for c in caps[1].chars() {
            if c == '>' {
                replaced.push('>');
            } else {
                // JS の replace は UTF-16 単位で置き換える
                replaced.push_str(&" ".repeat(c.len_utf16()));
            }
        }
        fix(
            Some(line_number + usize::from(!top)),
            None,
            None,
            Some(&format!("{}\n", js::trim(&replaced))),
        )
    });
    add_error_context(
        errors,
        line_number,
        js::trim(line),
        false,
        false,
        None,
        fix_info,
    );
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let include_list_items = js::default_true(params.cfg("list_items"));
    for &block in params.filter(&[T::CodeFenced]).iter() {
        if include_list_items
            || doc
                .parent_of_type(block, &[T::ListOrdered, T::ListUnordered])
                .is_none()
        {
            let t = doc.get(block);
            let (start, end) = (t.start_line as isize, t.end_line as isize);
            if !is_blank_line(params.line(start - 2)) {
                add_fence_error(params, errors, start as usize, true);
            }
            if !is_blank_line(params.line(end)) && !is_blank_line(params.line(end - 1)) {
                add_fence_error(params, errors, end as usize, false);
            }
        }
    }
}
