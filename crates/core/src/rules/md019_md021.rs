//! MD019: ATX 見出しの `#` の後ろに空白が複数ある。
//! MD021: 閉じ ATX 見出しの `#` の内側に空白が複数ある。

use super::{add_error_context, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::{Id, T};

pub const MD019: Rule = Rule {
    names: &["MD019", "no-multiple-space-atx"],
    description: "Multiple spaces after hash on atx style heading",
    tags: &["headings", "atx", "spaces"],
    uses_tokens: true,
    run: run_019,
};

pub const MD021: Rule = Rule {
    names: &["MD021", "no-multiple-space-closed-atx"],
    description: "Multiple spaces inside hashes on closed atx style heading",
    tags: &["headings", "atx_closed", "spaces"],
    uses_tokens: true,
    run: run_021,
};

/// `validateHeadingSpaces`。
fn validate_heading_spaces(
    params: &Params,
    errors: &mut Vec<ErrorInfo>,
    heading: Id,
    delta: isize,
) {
    let doc = params.doc;
    let children = doc.children(heading);
    let mut index: isize = if delta > 0 {
        0
    } else {
        children.len() as isize - 1
    };
    let at = |i: isize| -> Option<Id> {
        if i < 0 {
            None
        } else {
            children.get(i as usize).copied()
        }
    };
    while let Some(child) = at(index) {
        if doc.kind(child) == T::AtxHeadingSequence {
            break;
        }
        index += delta;
    }
    let sequence = at(index);
    let whitespace = at(index + delta);
    if let (Some(sequence), Some(whitespace)) = (sequence, whitespace) {
        if doc.kind(sequence) == T::AtxHeadingSequence
            && doc.kind(whitespace) == T::Whitespace
            && js::len(doc.text(whitespace)) > 1
        {
            let w = doc.get(whitespace);
            let column = w.start_column as usize + 1;
            let length = w.end_column as usize - column;
            add_error_context(
                errors,
                doc.get(heading).start_line as usize,
                js::trim(doc.text(heading)),
                delta > 0,
                delta < 0,
                Some([column, length]),
                Some(fix(None, Some(column), Some(length as i64), None)),
            );
        }
    }
}

fn run_019(params: &Params, errors: &mut Vec<ErrorInfo>) {
    for &heading in params.filter(&[T::AtxHeading]).iter() {
        if params.doc.heading_style(heading) == "atx" {
            validate_heading_spaces(params, errors, heading, 1);
        }
    }
}

fn run_021(params: &Params, errors: &mut Vec<ErrorInfo>) {
    for &heading in params.filter(&[T::AtxHeading]).iter() {
        if params.doc.heading_style(heading) == "atx_closed" {
            validate_heading_spaces(params, errors, heading, 1);
            validate_heading_spaces(params, errors, heading, -1);
        }
    }
}
