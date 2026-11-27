//! JavaScript の文字列・数値・正規表現の挙動をまねる小道具。
//!
//! 上流は JavaScript で書かれており、列番号や長さは UTF-16 単位、`trim()` や
//! 正規表現の `\s` は JavaScript 固有の文字集合を使う。結果を一致させるため、
//! ここでその差を吸収する。

use serde_json::Value;
use std::borrow::Cow;

/// JavaScript の `\s`（WhiteSpace と LineTerminator）に含まれる文字かどうか。
#[inline]
pub fn is_space(c: char) -> bool {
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

/// `String.prototype.trim()`。
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `String.prototype.trimStart()`。
pub fn trim_start(s: &str) -> &str {
    s.trim_start_matches(is_space)
}

/// `String.prototype.trimEnd()`。
pub fn trim_end(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

/// UTF-16 での長さ（`String.prototype.length`）。
#[inline]
pub fn len(s: &str) -> usize {
    if s.is_ascii() {
        s.len()
    } else {
        s.chars().map(char::len_utf16).sum()
    }
}

/// UTF-16 の位置をバイト位置へ変換する。範囲外は末尾に丸める。
///
/// サロゲートペアの途中を指す場合は、その文字の後ろへ丸める。
pub fn byte_index(s: &str, utf16: usize) -> usize {
    if s.is_ascii() {
        return utf16.min(s.len());
    }
    let mut units = 0;
    for (index, c) in s.char_indices() {
        if units >= utf16 {
            return index;
        }
        units += c.len_utf16();
    }
    s.len()
}

/// バイト位置を UTF-16 の位置へ変換する。
pub fn utf16_index(s: &str, byte: usize) -> usize {
    let byte = byte.min(s.len());
    let head = &s[..byte];
    if head.is_ascii() {
        byte
    } else {
        head.chars().map(char::len_utf16).sum()
    }
}

/// `String.prototype.slice(start, end)`（非負の引数のみ）。
pub fn slice(s: &str, start: usize, end: usize) -> &str {
    let from = byte_index(s, start);
    let to = byte_index(s, end).max(from);
    &s[from..to]
}

/// `String.prototype.slice(start)`。
pub fn slice_from(s: &str, start: usize) -> &str {
    &s[byte_index(s, start)..]
}

/// `String.prototype.slice(-count)`。
pub fn slice_last(s: &str, count: usize) -> &str {
    let total = len(s);
    slice_from(s, total.saturating_sub(count))
}

/// 指定位置（UTF-16）の 1 文字。範囲外なら `None`。
pub fn char_at(s: &str, utf16: usize) -> Option<char> {
    if s.is_ascii() {
        return s.as_bytes().get(utf16).map(|&b| b as char);
    }
    let mut units = 0;
    for c in s.chars() {
        if units == utf16 {
            return Some(c);
        }
        units += c.len_utf16();
        if units > utf16 {
            // サロゲートペアの後半を指している。
            return Some('\u{FFFD}');
        }
    }
    None
}

/// `Number(value)` の変換。
pub fn number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => string_to_number(s),
        Some(Value::Array(items)) => match items.len() {
            0 => 0.0,
            1 => number(Some(&Value::String(to_string(&items[0])))),
            _ => f64::NAN,
        },
        Some(Value::Object(_)) => f64::NAN,
    }
}

/// `Number(value ?? fallback)`。
pub fn number_or(value: Option<&Value>, fallback: f64) -> f64 {
    match value {
        None | Some(Value::Null) => fallback,
        other => number(other),
    }
}

fn string_to_number(s: &str) -> f64 {
    let t = trim(s);
    if t.is_empty() {
        return 0.0;
    }
    let lower = t.to_ascii_lowercase();
    let parse_radix = |digits: &str, radix: u32| -> f64 {
        if digits.is_empty() {
            return f64::NAN;
        }
        let mut value = 0f64;
        for c in digits.chars() {
            match c.to_digit(radix) {
                Some(d) => value = value * f64::from(radix) + f64::from(d),
                None => return f64::NAN,
            }
        }
        value
    };
    if let Some(rest) = lower.strip_prefix("0x") {
        return parse_radix(rest, 16);
    }
    if let Some(rest) = lower.strip_prefix("0o") {
        return parse_radix(rest, 8);
    }
    if let Some(rest) = lower.strip_prefix("0b") {
        return parse_radix(rest, 2);
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let valid = t
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'));
    if !valid || lower.contains("inf") || lower.contains("nan") {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// 数値の文字列化（`String(number)`）。
pub fn number_to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if n == 0.0 {
        return "0".into();
    }
    if n.fract() == 0.0 && n.abs() < 1e21 {
        return format!("{n:.0}");
    }
    // JavaScript の最短表現に近い形式（Rust の Display も最短往復表現）。
    let s = format!("{n}");
    if n.abs() >= 1e21 || n.abs() < 1e-6 {
        let e = format!("{n:e}");
        // Rust: 1.5e21 / JS: 1.5e+21
        if let Some((mantissa, exp)) = e.split_once('e') {
            let exp = if exp.starts_with('-') {
                exp.to_string()
            } else {
                format!("+{exp}")
            };
            return format!("{mantissa}e{exp}");
        }
    }
    s
}

/// `String(value)` の変換（設定値用）。
pub fn to_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => number_to_string(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => to_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// JavaScript の真偽値変換（`!!value`）。
pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => {
            let f = n.as_f64().unwrap_or(f64::NAN);
            f != 0.0 && !f.is_nan()
        }
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `(value === undefined) || !!value`（既定で有効な真偽値オプション）。
pub fn default_true(value: Option<&Value>) -> bool {
    value.is_none() || truthy(value)
}

/// `String.prototype.padEnd(n)`（空白で埋める）。
pub fn spaces(n: f64) -> String {
    if n.is_nan() || n <= 0.0 {
        String::new()
    } else {
        " ".repeat(n as usize)
    }
}

/// `String.prototype.toLowerCase()`。
pub fn lower(s: &str) -> Cow<'_, str> {
    if s.bytes().all(|b| !b.is_ascii_uppercase() && b.is_ascii()) {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.to_lowercase())
    }
}

/// JavaScript の正規表現（フラグ付き）を Rust の正規表現の文法へ変換する。
///
/// `\d` `\w` `\b` を ASCII に、`\s` と `.` を JavaScript の文字集合に置き換える。
pub fn translate_regex(pattern: &str, ignore_case: bool) -> String {
    const SPACE: &str = r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";
    let mut out = String::with_capacity(pattern.len() + 16);
    if ignore_case {
        out.push_str("(?i)");
    }
    let mut chars = pattern.chars().peekable();
    let mut in_class = false;
    let mut prev_class_escape = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let Some(next) = chars.next() else {
                    out.push_str(r"\\");
                    break;
                };
                prev_class_escape = false;
                match (next, in_class) {
                    ('d', false) => out.push_str("[0-9]"),
                    ('d', true) => {
                        out.push_str("0-9");
                        prev_class_escape = true;
                    }
                    ('D', false) | ('D', true) => {
                        out.push_str("[^0-9]");
                        prev_class_escape = in_class;
                    }
                    ('w', false) => out.push_str("[0-9A-Za-z_]"),
                    ('w', true) => {
                        out.push_str("0-9A-Za-z_");
                        prev_class_escape = true;
                    }
                    ('W', false) | ('W', true) => {
                        out.push_str("[^0-9A-Za-z_]");
                        prev_class_escape = in_class;
                    }
                    ('s', false) => {
                        out.push('[');
                        out.push_str(SPACE);
                        out.push(']');
                    }
                    ('s', true) => {
                        out.push_str(SPACE);
                        prev_class_escape = true;
                    }
                    ('S', false) | ('S', true) => {
                        out.push_str("[^");
                        out.push_str(SPACE);
                        out.push(']');
                        prev_class_escape = in_class;
                    }
                    ('b', false) => out.push_str(r"(?-u:\b)"),
                    ('b', true) => out.push_str(r"\x08"),
                    ('B', false) => out.push_str(r"(?-u:\B)"),
                    ('/', _) => out.push('/'),
                    ('u', _) if chars.peek() == Some(&'{') => {
                        out.push_str(r"\u");
                    }
                    ('u', _) => {
                        // \uXXXX → \u{XXXX}
                        let hex: String = chars.by_ref().take(4).collect();
                        out.push_str(&format!("\\u{{{hex}}}"));
                    }
                    ('c', _) => {
                        if let Some(letter) = chars.next() {
                            out.push_str(&format!("\\x{:02X}", (letter as u32) % 32));
                        }
                    }
                    ('0', _) => out.push_str(r"\x00"),
                    (other, _) => {
                        out.push('\\');
                        out.push(other);
                    }
                }
            }
            '[' if !in_class => {
                in_class = true;
                prev_class_escape = false;
                out.push('[');
                if chars.peek() == Some(&'^') {
                    out.push(chars.next().unwrap());
                }
                if chars.peek() == Some(&']') {
                    // JavaScript の `[]` は何にも一致せず、`[^]` は何にでも一致する。
                    chars.next();
                    in_class = false;
                    if out.ends_with("[^") {
                        out.truncate(out.len() - 2);
                        out.push_str(r"[\s\S]");
                    } else {
                        out.truncate(out.len() - 1);
                        out.push_str(r"[^\s\S]");
                    }
                }
            }
            '[' => {
                prev_class_escape = false;
                out.push_str(r"\[");
            }
            ']' if in_class => {
                in_class = false;
                prev_class_escape = false;
                out.push(']');
            }
            '.' if !in_class => out.push_str(r"[^\n\r\u{2028}\u{2029}]"),
            '&' | '~' | '-' if in_class => {
                // Rust の文字クラスでは `&&` `~~` `--` が集合演算になるので常にエスケープする。
                if c == '-' {
                    let next_class_escape = {
                        let mut ahead = chars.clone();
                        ahead.next() == Some('\\')
                            && matches!(ahead.next(), Some('d' | 'D' | 'w' | 'W' | 's' | 'S'))
                    };
                    // 範囲指定の `-` はそのまま（直前・直後が境界またはクラスエスケープなら字義どおり）。
                    if prev_class_escape
                        || next_class_escape
                        || out.ends_with('[')
                        || out.ends_with("[^")
                        || chars.peek() == Some(&']')
                    {
                        out.push_str(r"\-");
                    } else {
                        out.push('-');
                    }
                } else {
                    out.push('\\');
                    out.push(c);
                }
                prev_class_escape = false;
            }
            _ => {
                prev_class_escape = false;
                out.push(c);
            }
        }
    }
    out
}

/// JavaScript の正規表現をコンパイルする（後方参照・先読みなどを含んでもよい）。
pub fn regex(pattern: &str, ignore_case: bool) -> Result<fancy_regex::Regex, String> {
    // fancy-regex は `(?-u:\b)` を解釈できないので、ASCII の単語境界を先読み・後読みで表す。
    const WORD: &str = "[0-9A-Za-z_]";
    let boundary = format!("(?:(?<={WORD})(?!{WORD})|(?<!{WORD})(?={WORD}))");
    let not_boundary = format!("(?:(?<={WORD})(?={WORD})|(?<!{WORD})(?!{WORD}))");
    let translated = translate_regex(pattern, ignore_case)
        .replace(r"(?-u:\b)", &boundary)
        .replace(r"(?-u:\B)", &not_boundary);
    fancy_regex::Regex::new(&translated).map_err(|e| e.to_string())
}

/// 組み込みの正規表現（JavaScript の文法で書く）をコンパイルする。
pub fn builtin(pattern: &str) -> regex::Regex {
    regex::Regex::new(&translate_regex(pattern, false))
        .unwrap_or_else(|e| panic!("invalid builtin regex {pattern}: {e}"))
}

/// 組み込みの正規表現（大文字小文字を区別しない）。
pub fn builtin_i(pattern: &str) -> regex::Regex {
    regex::Regex::new(&translate_regex(pattern, true))
        .unwrap_or_else(|e| panic!("invalid builtin regex {pattern}: {e}"))
}

/// 正規表現の特殊文字をエスケープする（上流の escapeForRegExp）。
pub fn escape_regex(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        if "-/\\^$*+?.()|[]{}".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `encodeURIComponent`（不正なサロゲートは含まれない前提）。
pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        let keep = byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte);
        if keep {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[macro_export]
#[doc(hidden)]
macro_rules! lazy_regex {
    ($name:ident, $pattern:expr) => {
        fn $name() -> &'static regex::Regex {
            static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
            RE.get_or_init(|| $crate::js::builtin($pattern))
        }
    };
    ($name:ident, $pattern:expr, i) => {
        fn $name() -> &'static regex::Regex {
            static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
            RE.get_or_init(|| $crate::js::builtin_i($pattern))
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn utf16() {
        assert_eq!(len("a😀b"), 4);
        assert_eq!(byte_index("a😀b", 3), 5);
        assert_eq!(utf16_index("a😀b", 5), 3);
        assert_eq!(slice("日本語", 1, 2), "本");
    }

    #[test]
    fn numbers() {
        assert_eq!(number(Some(&json!("2"))), 2.0);
        assert_eq!(number(Some(&json!(true))), 1.0);
        assert!(number(Some(&json!("x"))).is_nan());
        assert_eq!(number_or(None, 80.0), 80.0);
        assert_eq!(number_to_string(3.0), "3");
        assert_eq!(number_to_string(1.5), "1.5");
    }

    #[test]
    fn regexes() {
        let re = builtin(r"^\s*\d+\w$");
        assert!(re.is_match(" 12a"));
        assert!(!re.is_match("١٢a"));
        let re = builtin(r"a\bb|x\b");
        assert!(re.is_match("x é"));
        let re = builtin(r"[-+*]$");
        assert!(re.is_match("-"));
        // 文字クラス内の \D \W \S \b とハイフン
        let re = regex(r"^[\D]+$", false).unwrap();
        assert!(re.is_match("١٢٣").unwrap());
        assert!(!re.is_match("123").unwrap());
        let re = regex(r"^[^\D]+$", false).unwrap();
        assert!(re.is_match("123").unwrap());
        assert!(!re.is_match("١٢٣").unwrap());
        let re = regex(r"^[\W]+$", false).unwrap();
        assert!(re.is_match("あいう").unwrap());
        assert!(!re.is_match("abc").unwrap());
        let re = regex(r"^[\S]+$", false).unwrap();
        assert!(!re.is_match("\u{3000}").unwrap());
        assert!(re.is_match("あ").unwrap());
        let re = regex(r"^[\b]$", false).unwrap();
        assert!(re.is_match("\x08").unwrap());
        let re = regex(r"^[\D-a]$", false).unwrap();
        assert!(re.is_match("-").unwrap());
        let re = regex(r"^[a-\D]$", false).unwrap();
        assert!(re.is_match("-").unwrap());
        assert_eq!(encode_uri_component("a b/é"), "a%20b%2F%C3%A9");
    }
}
