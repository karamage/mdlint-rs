//! 上流の helpers.cjs の移植。

use crate::doc::Doc;
use crate::js;
use crate::parse::{Id, T};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// 句読点（半角・全角）。
pub const ALL_PUNCTUATION: &str = ".,;:!?。，；：！？";

/// 疑問符を除いた句読点。
pub const ALL_PUNCTUATION_NO_QUESTION: &str = ".,;:!。，；：！";

/// 空行（HTML コメントと `>` だけの行を含む）かどうか（`isBlankLine`）。
pub fn is_blank_line(line: Option<&str>) -> bool {
    let Some(line) = line else {
        return true;
    };
    if line.is_empty() || js::trim(line).is_empty() {
        return true;
    }
    let mut s = line.to_string();
    loop {
        let start = s.find("<!--");
        let end = s.find("-->");
        match (start, end) {
            (start, Some(end)) if start.map_or(true, |start| end < start) => {
                s = s[end + 3..].to_string();
            }
            (Some(start), Some(end)) => {
                s = format!("{}{}", &s[..start], &s[end + 3..]);
            }
            (Some(start), None) => {
                s.truncate(start);
            }
            _ => break,
        }
    }
    js::trim(&s.replace('>', "")).is_empty()
}

/// HTML コメントの中身を `.` で塗りつぶす（`clearHtmlCommentText`）。
///
/// 行・列の情報は保つ（UTF-16 の長さを変えない）。
pub fn clear_html_comment_text(text: &str) -> String {
    if !text.contains("<!--") {
        return text.to_string();
    }
    let mut text = text.to_string();
    let mut i = 0;
    while let Some(found) = text[i..].find("<!--") {
        i += found;
        let Some(j) = text[i + 2..].find("-->").map(|j| j + i + 2) else {
            // 閉じていないコメントは本文として扱う。
            break;
        };
        if j > i + 4 {
            let content = &text[i + 4..j];
            let last_lf = text[..i].rfind('\n').map_or(0, |p| p + 1);
            let pre_text = &text[last_lf..i];
            let is_block = js::trim(pre_text).is_empty();
            let could_be_table = pre_text.trim_start_matches(' ').starts_with('|');
            let spans_table_cells = could_be_table && content.contains('\n');
            let is_valid = is_block
                || !(spans_table_cells
                    || content.starts_with('>')
                    || content.starts_with("->")
                    || content.ends_with('-')
                    || content.contains("--"));
            if is_valid {
                let mut cleared = String::with_capacity(content.len());
                for c in content.chars() {
                    if c == ' ' || c == '\r' || c == '\n' {
                        cleared.push(c);
                    } else {
                        for _ in 0..c.len_utf16() {
                            cleared.push('.');
                        }
                    }
                }
                // 改行の直前の空白も塗りつぶす（末尾空白として扱われないように）。
                let cleared = fill_trailing_spaces(&cleared);
                let new_j = i + 4 + cleared.len();
                text = format!("{}{}{}", &text[..i + 4], cleared, &text[j..]);
                i = new_j + 3;
                continue;
            }
        }
        i = j + 3;
    }
    text
}

fn fill_trailing_spaces(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = bytes.to_vec();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\r' || bytes[index] == b'\n' {
            let mut k = index;
            while k > 0 && bytes[k - 1] == b' ' {
                k -= 1;
                out[k] = b'.';
            }
        }
        index += 1;
    }
    String::from_utf8(out).expect("ascii edit")
}

/// 長い文脈を省略する（`ellipsify`）。
pub fn ellipsify(text: &str, start: bool, end: bool) -> String {
    if js::len(text) <= 30 {
        text.to_string()
    } else if start && end {
        format!("{}...{}", js::slice(text, 0, 15), js::slice_last(text, 15))
    } else if end {
        format!("...{}", js::slice_last(text, 30))
    } else {
        format!("{}...", js::slice(text, 0, 30))
    }
}

/// ユーザー指定の正規表現をコンパイルしてキャッシュする。
pub fn cached_regex(pattern: &str, ignore_case: bool) -> Option<Arc<fancy_regex::Regex>> {
    static CACHE: OnceLock<Mutex<HashMap<(String, bool), Option<Arc<fancy_regex::Regex>>>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .entry((pattern.to_string(), ignore_case))
        .or_insert_with(|| js::regex(pattern, ignore_case).ok().map(Arc::new))
        .clone()
}

/// fancy-regex で一致を調べる（エラーは不一致として扱う）。
pub fn regex_test(re: &fancy_regex::Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

/// front matter に title があるか（`frontMatterHasTitle`）。
pub fn front_matter_has_title(front_matter_lines: &[&str], pattern: Option<&Value>) -> bool {
    let ignore = pattern.is_some() && !js::truthy(pattern);
    if ignore {
        return false;
    }
    let source = if js::truthy(pattern) {
        js::to_string(pattern.expect("truthy"))
    } else {
        "^\\s*\"?title\"?\\s*[:=]".to_string()
    };
    match cached_regex(&source, true) {
        Some(re) => front_matter_lines.iter().any(|line| regex_test(&re, line)),
        None => false,
    }
}

/// リンクラベルの正規化（`normalizeLinkLabelText`）。
pub fn normalize_link_label_text(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut in_space = false;
    for c in js::trim(&lower).chars() {
        if js::is_space(c) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

/// 挿入順を保つ簡単なマップ。
#[derive(Debug, Default, Clone)]
pub struct OrderedMap<V> {
    pub entries: Vec<(String, V)>,
    index: HashMap<String, usize>,
}

impl<V> OrderedMap<V> {
    pub fn get(&self, key: &str) -> Option<&V> {
        self.index.get(key).map(|&i| &self.entries[i].1)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.index.contains_key(key)
    }

    pub fn get_or_insert_with(&mut self, key: String, f: impl FnOnce() -> V) -> &mut V {
        let i = match self.index.get(&key) {
            Some(&i) => i,
            None => {
                self.entries.push((key.clone(), f()));
                self.index.insert(key, self.entries.len() - 1);
                self.entries.len() - 1
            }
        };
        &mut self.entries[i].1
    }

    pub fn insert(&mut self, key: String, value: V) {
        match self.index.get(&key) {
            Some(&i) => self.entries[i].1 = value,
            None => {
                self.entries.push((key.clone(), value));
                self.index.insert(key, self.entries.len() - 1);
            }
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.entries.iter().map(|(k, _)| k)
    }
}

/// 参照リンク・画像の情報（`getReferenceLinkImageData`）。
#[derive(Debug, Default)]
pub struct ReferenceData {
    /// ラベル → [行番号(0 始まり), 列(0 始まり), 長さ] の並び。
    pub references: OrderedMap<Vec<[usize; 3]>>,
    pub shortcuts: OrderedMap<Vec<[usize; 3]>>,
    /// ラベル → (行番号(0 始まり), 宛先)。
    pub definitions: OrderedMap<(usize, String)>,
    pub duplicate_definitions: Vec<(String, usize)>,
    pub definition_line_indices: Vec<usize>,
}

pub fn reference_link_image_data(doc: &Doc) -> ReferenceData {
    let mut data = ReferenceData::default();
    let get_text = |id: Option<Id>| -> String {
        let mut s = String::new();
        if let Some(id) = id {
            for child in doc.tokens.children(id) {
                if doc.kind(child) != T::BlockQuotePrefix {
                    s.push_str(doc.text(child));
                }
            }
        }
        s
    };
    let mut add = |data: &mut ReferenceData, id: Id, label: &str, shortcut: bool| {
        let t = doc.get(id);
        let datum = [
            t.start_line as usize - 1,
            t.start_column as usize - 1,
            js::len(doc.text(id)),
        ];
        let reference = normalize_link_label_text(label);
        let dictionary = if shortcut {
            &mut data.shortcuts
        } else {
            &mut data.references
        };
        dictionary
            .get_or_insert_with(reference, Vec::new)
            .push(datum);
    };
    let tokens = doc.filter(
        &[
            T::Definition,
            T::GfmFootnoteDefinition,
            T::DefinitionLabelString,
            T::GfmFootnoteDefinitionLabelString,
            T::GfmFootnoteCall,
            T::Image,
            T::Link,
            T::UndefinedReferenceCollapsed,
            T::UndefinedReferenceFull,
            T::UndefinedReferenceShortcut,
        ],
        false,
    );
    for id in tokens {
        let t = doc.get(id);
        match t.kind {
            T::Definition | T::GfmFootnoteDefinition => {
                for line in t.start_line..=t.end_line {
                    data.definition_line_indices.push(line as usize - 1);
                }
            }
            T::DefinitionLabelString | T::GfmFootnoteDefinitionLabelString => {
                let prefix = if t.kind == T::GfmFootnoteDefinitionLabelString {
                    "^"
                } else {
                    ""
                };
                let reference = normalize_link_label_text(&format!("{prefix}{}", doc.text(id)));
                if data.definitions.contains_key(&reference) {
                    data.duplicate_definitions
                        .push((reference, t.start_line as usize - 1));
                } else {
                    let destination = doc
                        .parent_of_type(id, &[T::Definition])
                        .and_then(|parent| {
                            doc.descendant(
                                parent,
                                &[
                                    &[T::DefinitionDestination],
                                    &[T::DefinitionDestinationRaw],
                                    &[T::DefinitionDestinationString],
                                ],
                            )
                        })
                        .map_or("", |d| doc.text(d));
                    data.definitions.insert(
                        reference,
                        (t.start_line as usize - 1, destination.to_string()),
                    );
                }
            }
            T::GfmFootnoteCall | T::Image | T::Link => {
                let children = doc.children(id);
                let mut is_shortcut = children.len() == 1;
                let is_full_or_collapsed =
                    children.len() == 2 && !children.iter().any(|&c| doc.kind(c) == T::Resource);
                let label_text = doc.descendant(id, &[&[T::Label], &[T::LabelText]]);
                let reference_string =
                    doc.descendant(id, &[&[T::Reference], &[T::ReferenceString]]);
                let mut label = get_text(label_text);
                if !is_shortcut && !is_full_or_collapsed {
                    let marker = children
                        .iter()
                        .find(|&&c| doc.kind(c) == T::GfmFootnoteCallMarker);
                    let string = children
                        .iter()
                        .find(|&&c| doc.kind(c) == T::GfmFootnoteCallString);
                    let parts: Vec<Id> = children
                        .iter()
                        .copied()
                        .filter(|&c| {
                            matches!(
                                doc.kind(c),
                                T::GfmFootnoteCallMarker | T::GfmFootnoteCallString
                            )
                        })
                        .collect();
                    if let (Some(_), Some(_)) = (marker, string) {
                        if parts.len() >= 2 {
                            label = format!("{}{}", doc.text(parts[0]), doc.text(parts[1]));
                            is_shortcut = true;
                        }
                    }
                }
                if is_shortcut || is_full_or_collapsed {
                    let reference = get_text(reference_string);
                    let label = if reference.is_empty() {
                        label
                    } else {
                        reference
                    };
                    add(&mut data, id, &label, is_shortcut);
                }
            }
            T::UndefinedReferenceCollapsed
            | T::UndefinedReferenceFull
            | T::UndefinedReferenceShortcut => {
                let inner = doc.descendant(id, &[&[T::UndefinedReference]]);
                let label: String = inner
                    .map(|inner| doc.tokens.children(inner).map(|c| doc.text(c)).collect())
                    .unwrap_or_default();
                add(
                    &mut data,
                    id,
                    &label,
                    t.kind == T::UndefinedReferenceShortcut,
                );
            }
            _ => {}
        }
    }
    data
}

/// `getHtmlAttributeRe(name)` の一致（属性値を返す）。
///
/// `\s{name}\s*=\s*['"]?([^'"\s>]*)`（大文字小文字を区別しない）。
pub fn html_attribute<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut search = 0;
    while let Some(found) = lower[search..].find(name) {
        let at = search + found;
        search = at + 1;
        // 直前が空白であること。
        let before = text[..at].chars().next_back();
        if !before.map_or(false, js::is_space) {
            continue;
        }
        let mut i = at + name.len();
        let skip_space = |mut i: usize| {
            while i < text.len() {
                let c = text[i..].chars().next().expect("char");
                if js::is_space(c) {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            i
        };
        i = skip_space(i);
        if bytes.get(i) != Some(&b'=') {
            continue;
        }
        i = skip_space(i + 1);
        if matches!(bytes.get(i), Some(b'\'' | b'"')) {
            i += 1;
        }
        let start = i;
        while i < text.len() {
            let c = text[i..].chars().next().expect("char");
            if c == '\'' || c == '"' || c == '>' || js::is_space(c) {
                break;
            }
            i += c.len_utf8();
        }
        return Some(&text[start..i]);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_lines() {
        assert!(is_blank_line(None));
        assert!(is_blank_line(Some("  ")));
        assert!(is_blank_line(Some("> <!-- x -->")));
        assert!(!is_blank_line(Some("a <!-- x -->")));
        // 上流は対応のない `-->` より前を捨てるので空行扱いになる。
        assert!(is_blank_line(Some("x --> ")));
    }

    #[test]
    fn clear_comments() {
        assert_eq!(
            clear_html_comment_text("a <!-- bc --> d"),
            "a <!-- .. --> d"
        );
        assert_eq!(
            clear_html_comment_text("<!--\nab  \nc\n-->"),
            "<!--\n....\n.\n-->"
        );
        assert_eq!(
            clear_html_comment_text("x <!-- a--b --> y"),
            "x <!-- a--b --> y"
        );
    }

    #[test]
    fn attributes() {
        assert_eq!(html_attribute("<img alt=\"x\">", "alt"), Some("x"));
        assert_eq!(html_attribute("<img ALT = 'y z'>", "alt"), Some("y"));
        assert_eq!(html_attribute("<img src=a>", "alt"), None);
    }
}
