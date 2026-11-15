//! MD045: 画像に代替テキストを付ける。

use super::{add_error, first_line, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers::html_attribute;
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD045", "no-alt-text"],
    description: "Images should have alternate text (alt text)",
    tags: &["accessibility", "images"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    for &image in params.filter(&[T::Image]).iter() {
        let label_texts = doc.descendants(&[image], &[&[T::Label], &[T::LabelText]]);
        if label_texts.iter().any(|&l| doc.text(l).is_empty()) {
            let t = doc.get(image);
            let range = (t.start_line == t.end_line).then(|| {
                [
                    t.start_column as usize,
                    (t.end_column - t.start_column) as usize,
                ]
            });
            add_error(errors, t.start_line as usize, None, None, range, None);
        }
    }
    for &html in params.filter_html(&[T::HtmlText]).iter() {
        let t = doc.get(html);
        let text = doc.text(html);
        let Some((false, name)) = doc.html_tag_info(html) else {
            continue;
        };
        if js::lower(name) == "img"
            && html_attribute(text, "alt").is_none()
            && html_attribute(text, "aria-hidden").map(|v| js::lower(v).into_owned())
                != Some("true".to_string())
        {
            add_error(
                errors,
                t.start_line as usize,
                None,
                None,
                Some([t.start_column as usize, js::len(first_line(text))]),
                None,
            );
        }
    }
}
