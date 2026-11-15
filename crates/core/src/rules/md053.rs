//! MD053: リンク・画像の参照定義が使われていること。

use super::md052::string_set;
use super::{add_error, fix, Rule};
use crate::engine::{ErrorInfo, FixInfo, Params};
use crate::helpers::ellipsify;
use crate::js;

pub const RULE: Rule = Rule {
    names: &["MD053", "link-image-reference-definitions"],
    description: "Link and image reference definitions should be needed",
    tags: &["images", "links"],
    uses_tokens: false,
    run,
};

lazy_regex!(definition_re, r"^ {0,3}\[([^\]]*[^\\])\]:");

fn run(params: &Params, errors: &mut Vec<ErrorInfo>) {
    let ignored = string_set(params.cfg("ignored_definitions"), &["//"]);
    let data = params.reference_data();
    let single_line = |line: &str| !js::trim(&definition_re().replace(line, "")).is_empty();
    let delete = || -> Option<FixInfo> { Some(fix(None, None, Some(-1), None)) };
    for (label, (line_index, _)) in &data.definitions.entries {
        if !ignored.contains(label)
            && !data.references.contains_key(label)
            && !data.shortcuts.contains_key(label)
        {
            let line = params.lines[*line_index];
            add_error(
                errors,
                line_index + 1,
                Some(format!(
                    "Unused link or image reference definition: \"{label}\""
                )),
                Some(ellipsify(line, false, false)),
                Some([1, js::len(line)]),
                if single_line(line) { delete() } else { None },
            );
        }
    }
    for (label, line_index) in &data.duplicate_definitions {
        if !ignored.contains(label) {
            let line = params.lines[*line_index];
            add_error(
                errors,
                line_index + 1,
                Some(format!(
                    "Duplicate link or image reference definition: \"{label}\""
                )),
                Some(ellipsify(line, false, false)),
                Some([1, js::len(line)]),
                if single_line(line) { delete() } else { None },
            );
        }
    }
}
