//! MD047: ファイルは 1 つの改行で終える。

use super::{add_error, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers::is_blank_line;
use crate::js;

pub const RULE: Rule = Rule {
    names: &["MD047", "single-trailing-newline"],
    description: "Files should end with a single newline character",
    tags: &["blank_lines"],
    uses_tokens: false,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let last_number = params.lines.len();
    let last = params.lines[last_number - 1];
    if !is_blank_line(Some(last)) {
        let len = js::len(last);
        add_error(
            errors,
            last_number,
            None,
            None,
            Some([len, 1]),
            Some(fix(None, Some(len + 1), None, Some("\n"))),
        );
    }
}
