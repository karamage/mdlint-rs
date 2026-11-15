//! MD054: リンクと画像の書式。

use super::{add_error_context, first_line, fix, Rule};
use crate::engine::{ErrorInfo, FixInfo, Params};
use crate::helpers::normalize_link_label_text;
use crate::js;
use crate::parse::T;

pub const RULE: Rule = Rule {
    names: &["MD054", "link-image-style"],
    description: "Link and image style",
    tags: &["images", "links"],
    uses_tokens: true,
    run,
};

/// `text.replace(backslashEscapeRe, "$1")`（ASCII 記号の前のバックスラッシュを除く）。
fn remove_backslash_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(|n| n.is_ascii_punctuation()) {
            out.push(chars.next().unwrap());
        } else {
            out.push(c);
        }
    }
    out
}

/// `new URL(destination)` が成功し、`[ <>]` を含まないか。
fn autolink_able(destination: &str) -> bool {
    url::Url::parse(destination).is_ok() && !destination.contains([' ', '<', '>'])
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let autolink = js::default_true(params.cfg("autolink"));
    let inline = js::default_true(params.cfg("inline"));
    let full = js::default_true(params.cfg("full"));
    let collapsed = js::default_true(params.cfg("collapsed"));
    let shortcut = js::default_true(params.cfg("shortcut"));
    let url_inline = js::default_true(params.cfg("url_inline"));
    if autolink && inline && full && collapsed && shortcut && url_inline {
        return;
    }
    let definitions = &params.reference_data().definitions;
    for &link in params.filter(&[T::Autolink, T::Image, T::Link]).iter() {
        let t = doc.get(link);
        let image = t.kind == T::Image;
        let label: String;
        let mut destination: String;
        let is_error;
        if t.kind == T::Autolink {
            destination = doc
                .descendant(link, &[&[T::AutolinkEmail, T::AutolinkProtocol]])
                .map(|d| doc.text(d).to_string())
                .unwrap_or_default();
            label = destination.clone();
            is_error = !autolink && !destination.is_empty();
        } else {
            label = doc
                .descendant(link, &[&[T::Label], &[T::LabelText]])
                .map(|l| doc.text(l).to_string())
                .unwrap_or_default();
            destination = doc
                .descendant(
                    link,
                    &[
                        &[T::Resource],
                        &[T::ResourceDestination],
                        &[T::ResourceDestinationLiteral, T::ResourceDestinationRaw],
                        &[T::ResourceDestinationString],
                    ],
                )
                .map(|d| doc.text(d).to_string())
                .unwrap_or_default();
            if !destination.is_empty() {
                let title = doc
                    .descendant(
                        link,
                        &[
                            &[T::Resource],
                            &[T::ResourceTitle],
                            &[T::ResourceTitleString],
                        ],
                    )
                    .map(|d| doc.text(d))
                    .unwrap_or("");
                is_error = !inline
                    || (!url_inline
                        && autolink
                        && !image
                        && title.is_empty()
                        && label == destination
                        && autolink_able(&destination));
            } else {
                let is_shortcut = doc.descendant(link, &[&[T::Reference]]).is_none();
                let reference_string = doc
                    .descendant(link, &[&[T::Reference], &[T::ReferenceString]])
                    .map(|d| doc.text(d));
                let is_collapsed = reference_string.is_none();
                let key = match reference_string {
                    Some(s) if !s.is_empty() => s,
                    _ => label.as_str(),
                };
                destination = definitions
                    .get(&normalize_link_label_text(key))
                    .map(|d| d.1.clone())
                    .unwrap_or_default();
                is_error = !destination.is_empty()
                    && if is_shortcut {
                        !shortcut
                    } else if is_collapsed {
                        !collapsed
                    } else {
                        !full
                    };
            }
        }
        if !is_error {
            continue;
        }
        let mut range = None;
        let mut fix_info: Option<FixInfo> = None;
        if t.start_line == t.end_line {
            let r = [
                t.start_column as usize,
                (t.end_column - t.start_column) as usize,
            ];
            range = Some(r);
            let can_inline = inline && !label.is_empty();
            let can_autolink = autolink && !image && autolink_able(&destination);
            let mut insert: Option<String> = None;
            if can_inline && (url_inline || !can_autolink) {
                let prefix = if image { "!" } else { "" };
                let mut escaped_label = String::new();
                for c in label.chars() {
                    if c == '[' || c == ']' {
                        escaped_label.push('\\');
                    }
                    escaped_label.push(c);
                }
                let mut escaped_destination = String::new();
                for c in destination.chars() {
                    if c == '(' || c == ')' {
                        escaped_destination.push('\\');
                    }
                    escaped_destination.push(c);
                }
                insert = Some(format!("{prefix}[{escaped_label}]({escaped_destination})"));
            } else if can_autolink {
                insert = Some(format!("<{}>", remove_backslash_escapes(&destination)));
            }
            if let Some(text) = insert.filter(|s| !s.is_empty()) {
                fix_info = Some(fix(None, Some(r[0]), Some(r[1] as i64), Some(&text)));
            }
        }
        add_error_context(
            errors,
            t.start_line as usize,
            first_line(doc.text(link)),
            false,
            false,
            range,
            fix_info,
        );
    }
}
