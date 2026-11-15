//! lint の本体（上流の markdownlint.mjs の lintContent などの移植）。

use crate::doc::Doc;
use crate::helpers::{self, ReferenceData};
use crate::js;
use crate::parse::{self, Id, T};
use crate::rules::{Rule, RULES};
use serde::Serialize;
use serde_json::{Map, Value};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// 上流のバージョン（ルールの説明 URL に使う）。
pub const UPSTREAM_VERSION: &str = "0.42.1";

/// 重大度。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// 修正情報。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_number: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit_column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delete_count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insert_text: Option<String>,
}

/// ルールが報告する違反（`onError` の引数）。
#[derive(Clone, Debug, Default)]
pub struct ErrorInfo {
    pub line_number: usize,
    pub detail: Option<String>,
    pub context: Option<String>,
    pub range: Option<[usize; 2]>,
    pub fix: Option<FixInfo>,
}

/// lint の結果 1 件。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LintError {
    pub line_number: usize,
    pub rule_names: &'static [&'static str],
    pub rule_description: &'static str,
    pub rule_information: String,
    pub error_detail: Option<String>,
    pub error_context: Option<String>,
    pub error_range: Option<[usize; 2]>,
    pub fix_info: Option<FixInfo>,
    pub severity: Severity,
}

/// front matter の扱い。
#[derive(Clone, Debug, Default)]
pub enum FrontMatter {
    /// 既定の正規表現（YAML・TOML・JSON）。
    #[default]
    Default,
    /// front matter を扱わない。
    None,
    /// 独自の正規表現（JavaScript の文法）。
    Custom(Rc<fancy_regex::Regex>),
}

/// インライン設定（`configure-file`）の解析器。
pub type ConfigParser = fn(&str) -> Result<Value, String>;

/// lint のオプション。
#[derive(Clone)]
pub struct Options {
    /// 設定（`{ "default": true, "MD013": { ... } }` など）。
    pub config: Map<String, Value>,
    pub front_matter: FrontMatter,
    pub no_inline_config: bool,
    /// `configure-file` の解析器（先頭から順に試す）。
    pub config_parsers: Vec<ConfigParser>,
}

impl Default for Options {
    fn default() -> Self {
        let mut config = Map::new();
        config.insert("default".into(), Value::Bool(true));
        Options {
            config,
            front_matter: FrontMatter::Default,
            no_inline_config: false,
            config_parsers: vec![parse_json],
        }
    }
}

/// `JSON.parse` 相当。
pub fn parse_json(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

/// ルールに渡す引数。
pub struct Params<'a> {
    pub name: &'a str,
    /// HTML コメントの中身を塗りつぶした行。
    pub lines: &'a [&'a str],
    pub front_matter_lines: &'a [&'a str],
    pub doc: &'a Doc<'a>,
    pub config: &'a Map<String, Value>,
    cache: &'a Cache,
}

impl<'a> Params<'a> {
    /// 設定値。
    #[inline]
    pub fn cfg(&self, key: &str) -> Option<&'a Value> {
        self.config.get(key)
    }

    /// `filterByTypesCached(types, htmlFlow)`。
    pub fn filter(&self, types: &[T]) -> Rc<Vec<Id>> {
        self.cache.filter(self.doc, types, false)
    }

    /// `filterByTypesCached(types, true)`。
    pub fn filter_html(&self, types: &[T]) -> Rc<Vec<Id>> {
        self.cache.filter(self.doc, types, true)
    }

    /// `getReferenceLinkImageData()`（キャッシュ付き）。
    pub fn reference_data(&self) -> &ReferenceData {
        self.cache
            .references
            .get_or_init(|| helpers::reference_link_image_data(self.doc))
    }

    /// 0 始まりの行（範囲外は `None`）。
    #[inline]
    pub fn line(&self, index: isize) -> Option<&'a str> {
        if index < 0 {
            None
        } else {
            self.lines.get(index as usize).copied()
        }
    }
}

#[derive(Default)]
struct Cache {
    filters: RefCell<HashMap<(Vec<T>, bool), Rc<Vec<Id>>>>,
    references: OnceCell<ReferenceData>,
}

impl Cache {
    fn filter(&self, doc: &Doc, types: &[T], html_flow: bool) -> Rc<Vec<Id>> {
        let key = (types.to_vec(), html_flow);
        if let Some(found) = self.filters.borrow().get(&key) {
            return found.clone();
        }
        let value = Rc::new(doc.filter(types, html_flow));
        self.filters.borrow_mut().insert(key, value.clone());
        value
    }
}

/// 改行（`\r\n` `\r` `\n`）で分割する。
pub fn split_lines(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                lines.push(&text[start..i]);
                start = i + 1;
            }
            b'\r' => {
                lines.push(&text[start..i]);
                if bytes.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    lines.push(&text[start..]);
    lines
}

/// 名前・タグ（大文字）→ ルール番号の一覧。
struct Aliases {
    map: HashMap<String, Vec<usize>>,
}

impl Aliases {
    fn new(rules: &[Rule]) -> Aliases {
        let mut map: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, rule) in rules.iter().enumerate() {
            for name in rule.names {
                map.insert(name.to_uppercase(), vec![index]);
            }
            for tag in rule.tags {
                map.entry(tag.to_uppercase()).or_default().push(index);
            }
        }
        Aliases { map }
    }

    fn get(&self, key_upper: &str) -> &[usize] {
        self.map.get(key_upper).map_or(&[], Vec::as_slice)
    }
}

fn aliases() -> &'static Aliases {
    static ALIASES: std::sync::OnceLock<Aliases> = std::sync::OnceLock::new();
    ALIASES.get_or_init(|| Aliases::new(RULES))
}

/// ルールごとの実効設定。
struct Effective {
    configs: Vec<Map<String, Value>>,
    enabled: u64,
    severities: Vec<Severity>,
}

/// `getEffectiveConfig`。
fn effective_config(config: &Map<String, Value>) -> Effective {
    let mut default_enable = true;
    let mut default_severity = Severity::Error;
    for (key, value) in config {
        if key.to_uppercase() == "DEFAULT" {
            default_enable = js::truthy(Some(value));
            if value.as_str() == Some("warning") {
                default_severity = Severity::Warning;
            }
            break;
        }
    }
    let count = RULES.len();
    let mut configs = vec![Map::new(); count];
    let mut enabled = if default_enable { all_rules_mask() } else { 0 };
    let mut severities = vec![default_severity; count];
    for (key, value) in config {
        let key_upper = key.to_uppercase();
        let targets = aliases().get(&key_upper);
        if targets.is_empty() {
            continue;
        }
        let mut on = false;
        let mut severity = Severity::Error;
        let mut effective = Map::new();
        if js::truthy(Some(value)) {
            match value {
                Value::Object(object) => {
                    on = object.get("enabled").map_or(true, |v| js::truthy(Some(v)));
                    if object.get("severity").and_then(Value::as_str) == Some("warning") {
                        severity = Severity::Warning;
                    }
                    for (k, v) in object {
                        if k != "enabled" && k != "severity" {
                            effective.insert(k.clone(), v.clone());
                        }
                    }
                }
                Value::Array(items) => {
                    on = true;
                    for (i, v) in items.iter().enumerate() {
                        effective.insert(i.to_string(), v.clone());
                    }
                }
                other => {
                    on = true;
                    if other.as_str() == Some("warning") {
                        severity = Severity::Warning;
                    }
                }
            }
        }
        for &rule in targets {
            configs[rule] = effective.clone();
            if on {
                enabled |= 1 << rule;
            } else {
                enabled &= !(1 << rule);
            }
            severities[rule] = severity;
        }
    }
    Effective {
        configs,
        enabled,
        severities,
    }
}

fn all_rules_mask() -> u64 {
    if RULES.len() >= 64 {
        u64::MAX
    } else {
        (1u64 << RULES.len()) - 1
    }
}

lazy_regex!(
    inline_comment_start_re,
    r"(<!--\s*markdownlint-(disable|enable|capture|restore|disable-file|enable-file|disable-line|disable-next-line|configure-file))(?:\s|-->)",
    i
);

/// インライン設定コメントの走査（`handleInlineConfig`）。
///
/// 上流はグローバルな正規表現を使っており、`-->` が見つからずに打ち切ったとき
/// `lastIndex` が次の行へ持ち越される。その挙動も再現する。
struct InlineScanner {
    last_index: usize,
}

impl InlineScanner {
    fn scan(
        &mut self,
        lines: &[&str],
        mut each: impl FnMut(&str, &str, usize),
        mut each_line: impl FnMut(),
    ) {
        let re = inline_comment_start_re();
        for (index, line) in lines.iter().enumerate() {
            loop {
                let from = js::byte_index(line, self.last_index);
                if self.last_index > js::len(line) {
                    self.last_index = 0;
                    break;
                }
                let Some(captures) = re.captures_at(line, from) else {
                    self.last_index = 0;
                    break;
                };
                let whole = captures.get(0).expect("match");
                let group1 = captures.get(1).expect("group 1");
                self.last_index = js::utf16_index(line, whole.end());
                let action = captures.get(2).expect("group 2").as_str().to_uppercase();
                let start = group1.end();
                let Some(end) = line[start..].find("-->").map(|e| e + start) else {
                    break;
                };
                each(&action, &line[start..end], index + 1);
            }
            each_line();
        }
    }
}

fn apply_enable_disable(action: &str, parameter: &str, state: u64) -> u64 {
    let enabled = action.starts_with("ENABLE");
    let trimmed = js::trim(parameter);
    let mut state = state;
    let mut set = |rule: usize| {
        if enabled {
            state |= 1 << rule;
        } else {
            state &= !(1 << rule);
        }
    };
    if trimmed.is_empty() {
        for rule in 0..RULES.len() {
            set(rule);
        }
    } else {
        for item in trimmed
            .to_uppercase()
            .split(js::is_space)
            .filter(|s| !s.is_empty())
        {
            for &rule in aliases().get(item) {
                set(rule);
            }
        }
    }
    state
}

struct LineRules {
    effective: Effective,
    /// 行番号（1 始まり）ごとの有効ルール。
    per_line: Vec<u64>,
    /// 少なくとも 1 行で有効なルール。
    used: u64,
}

/// `getEnabledRulesPerLineNumber`。
fn enabled_rules_per_line(lines: &[&str], options: &Options) -> LineRules {
    let mut scanner = InlineScanner { last_index: 0 };
    let mut config = options.config.clone();
    let no_inline = options.no_inline_config;
    if !no_inline {
        let joined = lines.join("\n");
        scanner.scan(
            &[joined.as_str()],
            |action, parameter, _| {
                if action == "CONFIGURE-FILE" {
                    if let Some(parsed) = parse_configuration(parameter, &options.config_parsers) {
                        for (k, v) in parsed {
                            config.insert(k, v);
                        }
                    }
                }
            },
            || {},
        );
    }
    let effective = effective_config(&config);
    let enabled = Cell::new(effective.enabled);
    let captured = Cell::new(effective.enabled);
    if !no_inline {
        scanner.scan(
            lines,
            |action, parameter, _| {
                if action == "ENABLE-FILE" || action == "DISABLE-FILE" {
                    enabled.set(apply_enable_disable(action, parameter, enabled.get()));
                }
            },
            || {},
        );
    }
    let mut per_line: Vec<u64> = Vec::with_capacity(lines.len() + 2);
    per_line.push(0);
    if no_inline {
        per_line.resize(lines.len() + 1, enabled.get());
    } else {
        {
            let per_line_cell = RefCell::new(&mut per_line);
            scanner.scan(
                lines,
                |action, parameter, _| match action {
                    "CAPTURE" => captured.set(enabled.get()),
                    "RESTORE" => enabled.set(captured.get()),
                    "ENABLE" | "DISABLE" => {
                        enabled.set(apply_enable_disable(action, parameter, enabled.get()));
                    }
                    _ => {}
                },
                || per_line_cell.borrow_mut().push(enabled.get()),
            );
        }
        scanner.scan(
            lines,
            |action, parameter, line_number| {
                let disable_line = action == "DISABLE-LINE";
                let disable_next = action == "DISABLE-NEXT-LINE";
                if disable_line || disable_next {
                    let target = line_number + usize::from(disable_next);
                    if target < per_line.len() {
                        per_line[target] =
                            apply_enable_disable(action, parameter, per_line[target]);
                    }
                }
            },
            || {},
        );
    }
    let used = per_line.iter().skip(1).fold(0, |acc, &mask| acc | mask);
    LineRules {
        effective,
        per_line,
        used,
    }
}

/// `parseConfiguration`（成功すればオブジェクト、それ以外は空オブジェクト）。
fn parse_configuration(text: &str, parsers: &[ConfigParser]) -> Option<Map<String, Value>> {
    for parser in parsers {
        if let Ok(value) = parser(text) {
            return Some(match value {
                Value::Object(object) => object,
                _ => Map::new(),
            });
        }
    }
    None
}

/// front matter を取り除く。戻り値は (front matter の行, 本文の開始位置)。
fn remove_front_matter<'a>(content: &'a str, front_matter: &FrontMatter) -> (Vec<&'a str>, usize) {
    let length = match front_matter {
        FrontMatter::None => 0,
        FrontMatter::Default => crate::front_matter::front_matter_len(content),
        FrontMatter::Custom(re) => match re.find(content) {
            Ok(Some(m)) if m.start() == 0 => m.end(),
            _ => 0,
        },
    };
    if length == 0 {
        return (Vec::new(), 0);
    }
    let mut lines = split_lines(&content[..length]);
    if lines.last() == Some(&"") {
        lines.pop();
    }
    (lines, length)
}

/// 文字列を lint する（`lintContent`）。
pub fn lint_content(name: &str, content: &str, options: &Options) -> Vec<LintError> {
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let full_lines = split_lines(content);
    let normalized_owned;
    let normalized: &str = if content.contains('\r') {
        normalized_owned = full_lines.join("\n");
        &normalized_owned
    } else {
        content
    };
    let (front_matter_lines, body_start) = remove_front_matter(normalized, &options.front_matter);
    let body = &normalized[body_start..];

    let line_rules = enabled_rules_per_line(&full_lines, options);
    let used = line_rules.used;
    let needs_tokens = RULES
        .iter()
        .enumerate()
        .any(|(i, rule)| rule.uses_tokens && used & (1 << i) != 0);
    let tokens = if needs_tokens {
        parse::parse(body)
    } else {
        parse::Tokens {
            source: body,
            list: Vec::new(),
        }
    };
    let doc = Doc::new(tokens);
    let sanitized = helpers::clear_html_comment_text(body);
    let lines = split_lines(&sanitized);
    let cache = Cache::default();
    let line_offset = front_matter_lines.len();

    let mut results: Vec<LintError> = Vec::new();
    let mut infos: Vec<ErrorInfo> = Vec::new();
    for (index, rule) in RULES.iter().enumerate() {
        if used & (1 << index) == 0 {
            continue;
        }
        let params = Params {
            name,
            lines: &lines,
            front_matter_lines: &front_matter_lines,
            doc: &doc,
            config: &line_rules.effective.configs[index],
            cache: &cache,
        };
        infos.clear();
        (rule.run)(&params, &mut infos);
        let information = format!(
            "https://github.com/DavidAnson/markdownlint/blob/v{UPSTREAM_VERSION}/doc/{}.md",
            rule.names[0].to_lowercase()
        );
        for info in infos.drain(..) {
            if info.line_number < 1 || info.line_number > lines.len() {
                continue;
            }
            let line_number = info.line_number + line_offset;
            let enabled = line_rules
                .per_line
                .get(line_number)
                .map_or(false, |mask| mask & (1 << index) != 0);
            if !enabled {
                continue;
            }
            let clean = |text: Option<String>| {
                text.map(|t| t.replace("\r\n", " ").replace(['\r', '\n'], " "))
                    .filter(|t| !t.is_empty())
            };
            let fix_info = info.fix.map(|mut fix| {
                if let Some(n) = fix.line_number.as_mut() {
                    *n += line_offset;
                }
                fix
            });
            results.push(LintError {
                line_number,
                rule_names: rule.names,
                rule_description: rule.description,
                rule_information: information.clone(),
                error_detail: clean(info.detail),
                error_context: clean(info.context),
                error_range: info.range,
                fix_info,
                severity: line_rules.effective.severities[index],
            });
        }
    }
    results.sort_by(|a, b| {
        a.rule_names[0]
            .cmp(b.rule_names[0])
            .then(a.line_number.cmp(&b.line_number))
    });
    results
}

struct NormalizedFix {
    line_number: usize,
    edit_column: usize,
    delete_count: i64,
    insert_text: String,
}

fn normalize_fix(fix: &FixInfo, line_number: usize) -> NormalizedFix {
    NormalizedFix {
        line_number: fix.line_number.filter(|&n| n != 0).unwrap_or(line_number),
        edit_column: fix.edit_column.filter(|&n| n != 0).unwrap_or(1),
        delete_count: fix.delete_count.unwrap_or(0),
        insert_text: fix.insert_text.clone().unwrap_or_default(),
    }
}

/// 改行コードの多数決（`getPreferredLineEnding`）。
pub fn preferred_line_ending(input: &str) -> &'static str {
    let (mut cr, mut lf, mut crlf) = (0, 0, 0);
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => {
                crlf += 1;
                i += 1;
            }
            b'\r' => cr += 1,
            b'\n' => lf += 1,
            _ => {}
        }
        i += 1;
    }
    if cr == 0 && lf == 0 && crlf == 0 {
        "\n"
    } else if lf >= crlf && lf >= cr {
        "\n"
    } else if crlf >= cr {
        "\r\n"
    } else {
        "\r"
    }
}

fn apply_fix(line: &str, fix: &NormalizedFix, line_ending: &str) -> Option<String> {
    if fix.delete_count == -1 {
        return None;
    }
    let edit_index = fix.edit_column - 1;
    let head = js::slice(line, 0, edit_index);
    let tail = js::slice_from(line, edit_index + fix.delete_count.max(0) as usize);
    Some(format!(
        "{head}{}{tail}",
        fix.insert_text.replace('\n', line_ending)
    ))
}

/// 修正を適用する（`applyFixes`）。
pub fn apply_fixes(input: &str, errors: &[LintError]) -> String {
    let line_ending = preferred_line_ending(input);
    let mut lines: Vec<Option<String>> = split_lines(input)
        .into_iter()
        .map(|l| Some(l.to_string()))
        .collect();
    let mut fixes: Vec<NormalizedFix> = errors
        .iter()
        .filter_map(|e| e.fix_info.as_ref().map(|f| normalize_fix(f, e.line_number)))
        .collect();
    fixes.sort_by(|a, b| {
        let a_del = a.delete_count == -1;
        let b_del = b.delete_count == -1;
        b.line_number
            .cmp(&a.line_number)
            .then_with(|| match (a_del, b_del) {
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                _ => std::cmp::Ordering::Equal,
            })
            .then(b.edit_column.cmp(&a.edit_column))
            .then(js::len(&b.insert_text).cmp(&js::len(&a.insert_text)))
    });
    // 重複を除く。
    let mut unique: Vec<NormalizedFix> = Vec::with_capacity(fixes.len());
    for fix in fixes {
        let duplicate = unique.last().map_or(false, |last| {
            last.line_number == fix.line_number
                && last.edit_column == fix.edit_column
                && last.delete_count == fix.delete_count
                && last.insert_text == fix.insert_text
        });
        if !duplicate {
            unique.push(fix);
        }
    }
    // 同じ位置の「挿入」と「削除」をまとめる。
    let mut last: Option<usize> = None;
    for index in 0..unique.len() {
        if let Some(previous) = last {
            let (head, tail) = unique.split_at_mut(index);
            let previous_fix = &mut head[previous];
            let fix = &mut tail[0];
            if fix.line_number == previous_fix.line_number
                && fix.edit_column == previous_fix.edit_column
                && fix.insert_text.is_empty()
                && fix.delete_count > 0
                && !previous_fix.insert_text.is_empty()
                && previous_fix.delete_count == 0
            {
                fix.insert_text = previous_fix.insert_text.clone();
                previous_fix.line_number = 0;
            }
        }
        last = Some(index);
    }
    unique.retain(|f| f.line_number != 0);
    let mut last_line_index: isize = -1;
    let mut last_edit_index: isize = -1;
    for fix in &unique {
        let line_index = fix.line_number as isize - 1;
        let edit_index = fix.edit_column as isize - 1;
        let delete_count = fix.delete_count;
        if line_index != last_line_index
            || delete_count == -1
            || (edit_index + delete_count as isize)
                <= (last_edit_index - if delete_count > 0 { 0 } else { 1 })
        {
            if let Some(Some(line)) = lines.get(line_index as usize) {
                let updated = apply_fix(line, fix, line_ending);
                lines[line_index as usize] = updated;
            }
        }
        last_line_index = line_index;
        last_edit_index = edit_index;
    }
    lines
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(line_ending)
}
