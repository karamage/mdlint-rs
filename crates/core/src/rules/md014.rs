//! MD014: 出力を示さずにコマンドの前へ付けたドル記号。

use super::{add_error_context, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD014", "commands-show-output"],
    description: "Dollar signs used before commands without showing output",
    tags: &["code"],
    uses_tokens: true,
    run,
};

lazy_regex!(dollar_command_re, r"^(\s*)(\$\s+)");

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    for &block in params.filter(&[T::CodeFenced, T::CodeIndented]).iter() {
        let values = doc.children_of(block, &[T::CodeFlowValue]);
        let matches: Vec<_> = values
            .iter()
            .filter_map(|&v| dollar_command_re().captures(doc.text(v)).map(|c| (v, c)))
            .collect();
        if matches.len() == values.len() {
            for (value, caps) in matches {
                let token = doc.get(value);
                let column = token.start_column as usize + js::len(&caps[1]);
                let length = js::len(&caps[2]);
                add_error_context(
                    errors,
                    token.start_line as usize,
                    doc.text(value),
                    false,
                    false,
                    Some([column, length]),
                    Some(fix(None, Some(column), Some(length as i64), None)),
                );
            }
        }
    }
}
