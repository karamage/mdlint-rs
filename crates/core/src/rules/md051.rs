//! MD051: リンクのフラグメントが有効であること。

use super::{add_error, fix, Rule};
use crate::engine::{ErrorInfo, FixInfo, Params};
use crate::helpers::{self, html_attribute, OrderedMap};
use crate::js;
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD051", "link-fragments"],
    description: "Link fragments should be valid",
    tags: &["links"],
    uses_tokens: true,
    run,
};

lazy_regex!(anchor_re, r"\{(#[a-z\d]+(?:[-_]+[a-z\d]+)*)\}");
lazy_regex!(line_fragment_re, r"^#(?:L\d+(?:C\d+)?-L\d+(?:C\d+)?|L\d+)$");

fn remove_re() -> &'static regex::Regex {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"[^\p{L}\p{M}\p{N}\p{Pc}\- ]").unwrap())
}

/// `convertHeadingToHTMLFragment`。
fn heading_fragment(params: &Params, heading_text: Id) -> String {
    let doc = params.doc;
    let included = |id: Id| {
        matches!(
            doc.kind(id),
            T::CharacterEscapeValue | T::CodeTextData | T::Data | T::MathTextData
        )
    };
    let tokens = doc.filter_by_predicate(
        &doc.children(heading_text),
        included,
        Some(|id: Id| {
            if matches!(doc.kind(id), T::Image | T::Reference | T::Resource) {
                Some(Vec::new())
            } else {
                None
            }
        }),
    );
    let inline: String = tokens.iter().map(|&t| doc.text(t)).collect();
    let lowered = js::lower(&inline).into_owned();
    let cleaned = remove_re().replace_all(&lowered, "").replace(' ', "-");
    format!("#{}", js::encode_uri_component(&cleaned))
}

/// `unescapeStringTokenText`。
fn unescape_text(params: &Params, token: Id) -> String {
    let doc = params.doc;
    doc.filter_in(
        &doc.children(token),
        &[T::CharacterEscapeValue, T::Data],
        false,
    )
    .iter()
    .map(|&t| doc.text(t))
    .collect()
}

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let ignore_case = js::truthy(params.cfg("ignore_case"));
    let ignored_pattern = match params.cfg("ignored_pattern") {
        Some(v) if js::truthy(Some(v)) => js::to_string(v),
        _ => String::new(),
    };
    let ignored_re = helpers::cached_regex(
        if ignored_pattern.is_empty() {
            "^$"
        } else {
            &ignored_pattern
        },
        false,
    );
    let mut fragments: OrderedMap<i64> = OrderedMap::default();
    fragments.insert("#top".to_string(), 0);

    for &heading in params
        .filter(&[T::AtxHeadingText, T::SetextHeadingText])
        .iter()
    {
        let fragment = heading_fragment(params, heading);
        if fragment != "#" {
            let count = fragments.get(&fragment).copied().unwrap_or(0);
            if count != 0 {
                fragments.insert(format!("{fragment}-{count}"), 0);
            }
            fragments.insert(fragment, count + 1);
            for caps in anchor_re().captures_iter(doc.text(heading)) {
                let anchor = caps[1].to_string();
                if !fragments.contains_key(&anchor) {
                    fragments.insert(anchor, 1);
                }
            }
        }
    }

    for &token in params.filter_html(&[T::HtmlText]).iter() {
        let Some((false, name)) = doc.html_tag_info(token) else {
            continue;
        };
        let text = doc.text(token);
        let anchor = html_attribute(text, "id").or_else(|| {
            if js::lower(name) == "a" {
                html_attribute(text, "name")
            } else {
                None
            }
        });
        if let Some(anchor) = anchor {
            fragments.insert(format!("#{anchor}"), 0);
        }
    }

    for (parent_type, definition_type) in [
        (T::Link, T::ResourceDestinationString),
        (T::Definition, T::DefinitionDestinationString),
    ] {
        let links: Vec<Id> = params
            .filter(&[parent_type])
            .iter()
            .copied()
            .filter(|&link| {
                let in_docfx_heading = doc.parent(link).is_some_and(|p| {
                    doc.kind(p) == T::AtxHeadingText && doc.is_docfx_tab(doc.parent(p))
                });
                !in_docfx_heading
            })
            .collect();
        for link in links {
            for definition in doc.filter_in(&doc.children(link), &[definition_type], false) {
                let d = doc.get(definition);
                let text = unescape_text(params, definition);
                let slice_one = js::slice_from(&text, 1);
                let encoded = format!("#{}", js::encode_uri_component(slice_one));
                let ignored = ignored_re
                    .as_ref()
                    .is_some_and(|re| helpers::regex_test(re, slice_one));
                if js::len(&text) > 1
                    && text.starts_with('#')
                    && !fragments.contains_key(&encoded)
                    && !line_fragment_re().is_match(&encoded)
                    && !ignored
                {
                    let lt = doc.get(link);
                    let mut context = None;
                    let mut range = None;
                    let mut fix_info: Option<FixInfo> = None;
                    if lt.start_line == lt.end_line {
                        context = Some(doc.text(link).to_string());
                        range = Some([
                            lt.start_column as usize,
                            (lt.end_column - lt.start_column) as usize,
                        ]);
                        fix_info = Some(fix(
                            None,
                            Some(d.start_column as usize),
                            Some((d.end_column - d.start_column) as i64),
                            None,
                        ));
                    }
                    let text_lower = js::lower(&text).into_owned();
                    let mixed = fragments
                        .keys()
                        .find(|k| text_lower == js::lower(k).as_ref());
                    if let Some(mixed) = mixed {
                        if let Some(f) = fix_info.as_mut() {
                            f.insert_text = Some(mixed.clone());
                        }
                        if !ignore_case && *mixed != text {
                            add_error(
                                errors,
                                lt.start_line as usize,
                                Some(format!("Expected: {mixed}; Actual: {text}")),
                                context,
                                range,
                                fix_info,
                            );
                        }
                    } else {
                        add_error(errors, lt.start_line as usize, None, context, range, None);
                    }
                }
            }
        }
    }
}
