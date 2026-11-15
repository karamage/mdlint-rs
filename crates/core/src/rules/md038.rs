//! MD038: コードスパン内の空白。

use super::{add_error_context, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD038", "no-space-in-code"],
    description: "Spaces inside code span elements",
    tags: &["whitespace", "code"],
    uses_tokens: true,
    run,
};

lazy_regex!(start_re, r"^(\s+)(\S)");
lazy_regex!(end_re, r"(\S)(\s+)$");

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    for &code in params.filter(&[T::CodeText]).iter() {
        let datas = doc.descendants(&[code], &[&[T::CodeTextData]]);
        if datas.is_empty() {
            continue;
        }
        let paddings = doc.descendants(&[code], &[&[T::CodeTextPadding]]);
        let start_padding = paddings.first().copied();
        let start_data = datas[0];
        let (start_spaces_len, start_char) = match start_re().captures(doc.text(start_data)) {
            Some(c) => (js::len(&c[1]) as i64, c[2].to_string()),
            None => (0, String::new()),
        };
        let start_backtick = start_char == "`";
        let start_count = start_spaces_len - i64::from(start_backtick && start_padding.is_none());
        let start_spaces = start_count > 0;
        let end_padding = paddings.last().copied();
        let end_data = *datas.last().unwrap();
        let (end_char, end_spaces_len) = match end_re().captures(doc.text(end_data)) {
            Some(c) => (c[1].to_string(), js::len(&c[2]) as i64),
            None => (String::new(), 0),
        };
        let end_backtick = end_char == "`";
        let end_count = end_spaces_len - i64::from(end_backtick && end_padding.is_none());
        let end_spaces = end_count > 0;
        let remove_padding = start_spaces
            && end_spaces
            && start_padding.is_some()
            && end_padding.is_some()
            && !start_backtick
            && !end_backtick;
        let context = doc.text(code);
        if start_spaces {
            let token = if remove_padding {
                start_padding.unwrap()
            } else {
                start_data
            };
            let column = doc.get(token).start_column as usize;
            let length = start_count
                + if remove_padding {
                    js::len(doc.text(start_padding.unwrap())) as i64
                } else {
                    0
                };
            add_error_context(
                errors,
                doc.get(start_data).start_line as usize,
                context,
                true,
                false,
                Some([column, length as usize]),
                Some(fix(None, Some(column), Some(length), None)),
            );
        }
        if end_spaces {
            let token = if remove_padding {
                end_padding.unwrap()
            } else {
                end_data
            };
            let end_column = doc.get(token).end_column as i64;
            let length = end_count
                + if remove_padding {
                    js::len(doc.text(end_padding.unwrap())) as i64
                } else {
                    0
                };
            add_error_context(
                errors,
                doc.get(end_data).end_line as usize,
                context,
                false,
                true,
                Some([(end_column - length) as usize, length as usize]),
                Some(fix(
                    None,
                    Some((end_column - length) as usize),
                    Some(length),
                    None,
                )),
            );
        }
    }
}
