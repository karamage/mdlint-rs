//! MD042: 空のリンク。

use super::{add_error_context, Rule};
use crate::engine::{ErrorInfo, Params};
use crate::helpers::normalize_link_label_text;
use crate::js;
use crate::parse::{Id, T};

pub const RULE: Rule = Rule {
    names: &["MD042", "no-empty-links"],
    description: "No empty links",
    tags: &["links"],
    uses_tokens: true,
    run,
};

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let doc = params.doc;
    let definitions = &params.reference_data().definitions;
    let is_hash_definition = |token: Id| -> bool {
        definitions
            .get(&normalize_link_label_text(doc.text(token)))
            .is_some_and(|d| d.1 == "#")
    };
    for &link in params.filter(&[T::Link]).iter() {
        let label_text = doc.descendants(&[link], &[&[T::Label], &[T::LabelText]]);
        let reference = doc.descendants(&[link], &[&[T::Reference]]);
        let resource = doc.descendants(&[link], &[&[T::Resource]]);
        let reference_string = doc.descendants(&reference, &[&[T::ReferenceString]]);
        let destination = doc.descendants(
            &resource,
            &[
                &[T::ResourceDestination],
                &[T::ResourceDestinationLiteral, T::ResourceDestinationRaw],
                &[T::ResourceDestinationString],
            ],
        );
        let has_label_text = !label_text.is_empty();
        let has_reference = !reference.is_empty();
        let has_resource = !resource.is_empty();
        let has_reference_string = !reference_string.is_empty();
        let has_destination = !destination.is_empty();
        let error = if has_label_text
            && ((!has_reference && !has_resource) || (has_reference && !has_reference_string))
        {
            is_hash_definition(label_text[0])
        } else if has_reference_string && !has_destination {
            is_hash_definition(reference_string[0])
        } else if !has_reference_string && has_destination {
            js::trim(doc.text(destination[0])) == "#"
        } else {
            !has_reference_string && !has_destination
        };
        if error {
            let t = doc.get(link);
            add_error_context(
                errors,
                t.start_line as usize,
                doc.text(link),
                false,
                false,
                Some([
                    t.start_column as usize,
                    (t.end_column - t.start_column) as usize,
                ]),
                None,
            );
        }
    }
}
