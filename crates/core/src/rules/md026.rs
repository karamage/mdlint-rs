//! MD026: 見出し末尾の句読点。

use super::{add_error, fix, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers::{self, ALL_PUNCTUATION_NO_QUESTION};
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD026", "no-trailing-punctuation"],
    description: "Trailing punctuation in heading",
    tags: &["headings"],
    uses_tokens: true,
    run,
};

lazy_regex!(
    end_of_line_html_entity_re,
    r"&(?:#\d+|#[xX][\da-fA-F]+|[a-zA-Z]{2,31}|blk\d{2}|emsp1[34]|frac\d{2}|sup\d|there4);$"
);
lazy_regex!(
    end_of_line_gemoji_re,
    r":(?:[abmovx]|[-+]1|100|1234|(?:1st|2nd|3rd)_place_medal|8ball|clock\d{1,4}|e-mail|non-potable_water|o2|t-rex|u5272|u5408|u55b6|u6307|u6708|u6709|u6e80|u7121|u7533|u7981|u7a7a|[a-z]{2,15}2?|[a-z]{1,14}(?:_[a-z\d]{1,16})+):$"
);

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let punctuation = match params.cfg("punctuation") {
        None => ALL_PUNCTUATION_NO_QUESTION.to_string(),
        Some(v) => js::to_string(v),
    };
    let pattern = format!("\\s*[{}]+$", js::escape_regex(&punctuation));
    let Some(re) = helpers::cached_regex(&pattern, false) else {
        return;
    };
    for &heading in params
        .filter(&[T::AtxHeadingText, T::SetextHeadingText])
        .iter()
    {
        let t = doc.get(heading);
        let text = doc.text(heading);
        let Ok(Some(m)) = re.find(text) else {
            continue;
        };
        if !end_of_line_html_entity_re().is_match(text) && !end_of_line_gemoji_re().is_match(text) {
            let full = m.as_str();
            let length = js::len(full);
            let column = t.end_column as usize - length;
            add_error(
                errors,
                t.end_line as usize,
                Some(format!("Punctuation: '{full}'")),
                None,
                Some([column, length]),
                Some(fix(None, Some(column), Some(length as i64), None)),
            );
        }
    }
}
