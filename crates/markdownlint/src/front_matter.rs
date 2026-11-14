//! front matter の検出。
//!
//! 上流の既定の正規表現と同じ範囲を返す:
//! `((^---[^\S\r\n  ]*$[\s\S]+?^---\s*)|(^\+\+\+…$[\s\S]+?^(\+\+\+|\.\.\.)\s*)|(^\{…$[\s\S]+?^\}\s*))(\r\n|\r|\n|$)`

/// JavaScript の `\s` に一致する文字かどうか。
#[inline]
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// 先頭の front matter の長さ（バイト）を返す。なければ 0。
///
/// `content` の改行は `\n` に正規化済みであること。
pub fn front_matter_len(content: &str) -> usize {
    let (open, closers): (&str, &[&str]) = if content.starts_with("---") {
        ("---", &["---"])
    } else if content.starts_with("+++") {
        ("+++", &["+++", "..."])
    } else if content.starts_with('{') {
        ("{", &["}"])
    } else {
        return 0;
    };
    // 開始行は、開始記号と行内空白だけからなる。
    let first_line_end = content.find('\n').unwrap_or(content.len());
    if !content[open.len()..first_line_end]
        .chars()
        .all(|c| is_js_space(c) && !is_line_terminator(c))
    {
        return 0;
    }
    if content[open.len()..first_line_end]
        .chars()
        .any(is_line_terminator)
    {
        return 0;
    }
    let mut line_start = first_line_end + 1;
    while line_start <= content.len() {
        let rest = &content[line_start..];
        for closer in closers {
            if let Some(after) = rest.strip_prefix(closer) {
                // `\s*` は改行もまたいで貪欲に進み、最後は改行か入力末尾で終わる必要がある。
                let run = after
                    .char_indices()
                    .find(|(_, c)| !is_js_space(*c))
                    .map_or(after.len(), |(i, _)| i);
                let base = line_start + closer.len();
                if run == after.len() {
                    return content.len();
                }
                if let Some(newline) = after[..run].rfind('\n') {
                    return base + newline + 1;
                }
            }
        }
        match rest.find('\n') {
            Some(i) => line_start += i + 1,
            None => break,
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::front_matter_len;

    #[test]
    fn yaml() {
        assert_eq!(front_matter_len("---\na: b\n---\n# T\n"), 13);
        assert_eq!(front_matter_len("---\na: b\n---\n\n\n# T\n"), 15);
        assert_eq!(front_matter_len("---\na: b\n--- x\n"), 0);
        assert_eq!(front_matter_len("---\na: b\n---"), 12);
        assert_eq!(front_matter_len("----\na\n---\n"), 0);
    }

    #[test]
    fn toml_and_json() {
        assert_eq!(front_matter_len("+++\na = 1\n+++\ntext"), 14);
        assert_eq!(front_matter_len("{\n\"a\": 1\n}\ntext"), 11);
    }
}
