//! micromark 互換: micromark-extension-directive の leaf（`::name`）と
//! container（`:::name`）。text（インライン）は markdownlint が無効にしているので持たない。
//!
//! ヘッダ（`::name[label]{attributes}` / `:::name[label]{attributes}` の 1 行）は、
//! 上流の `factory-name.js`・`factory-label.js`・`factory-attributes.js`
//! （どれも改行を許さない設定）と同じ規則で、先に行全体を走査して検証する。
//! 成功したときだけ、走査で得た enter / exit の列（[`Op`]）を、`DirectiveEmit` が
//! 1 バイトずつ消費しながら出力する。
//!
//! container は、block quote などと同じく document のコンテナとして扱う。
//! 上流は flow の construct の中で `chunkDocument`（入れ子の document）を使うが、
//! 閉じフェンスを継続判定で見つけ、その行までをコンテナに含める点は同じ結果になる。
//! `directiveContainerContent` で包む処理は `mdlint-core` の変換側で行う。
//!
//! ## 上流
//!
//! * `micromark-extension-directive/lib/directive-leaf.js`
//! * `micromark-extension-directive/lib/directive-container.js`

use crate::construct::partial_space_or_tab::space_or_tab_min_max;
use crate::event::{Content, Link, Name};
use crate::state::{Name as StateName, State};
use crate::tokenizer::Tokenizer;
use crate::util::char::{kind_after_index, Kind};
use crate::util::constant::TAB_SIZE;
use crate::util::slice::{Position, Slice};
use alloc::vec::Vec;

/// 走査で得た 1 つの enter / exit。
#[derive(Clone, Debug)]
pub struct Op {
    /// 入力中のバイト位置（この位置を消費する直前に実行する）。
    pub index: usize,
    pub enter: bool,
    pub name: Name,
    /// `true` なら、text の内容（`Content::Text` のリンク）を持つ `data` として enter する。
    pub text: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Flavor {
    Leaf,
    Container,
}

/// leaf と container で名前が違う token を選ぶ。
macro_rules! pick {
    ($flavor:expr, $leaf:ident, $container:ident) => {
        if $flavor == Flavor::Leaf {
            Name::$leaf
        } else {
            Name::$container
        }
    };
}

struct Scan<'a> {
    bytes: &'a [u8],
    index: usize,
    flavor: Flavor,
    ops: Vec<Op>,
    /// 最後に消費した文字。
    previous: Option<char>,
}

impl<'a> Scan<'a> {
    fn new(bytes: &'a [u8], index: usize, flavor: Flavor) -> Scan<'a> {
        Scan {
            bytes,
            index,
            flavor,
            ops: Vec::new(),
            previous: None,
        }
    }

    fn byte(&self) -> Option<u8> {
        self.bytes.get(self.index).copied()
    }

    fn is_eol(&self) -> bool {
        matches!(self.byte(), Some(b'\n' | b'\r'))
    }

    fn is_eof(&self) -> bool {
        self.index >= self.bytes.len()
    }

    /// 現在位置が行末（改行か EOF）か。
    fn at_line_end(&self) -> bool {
        self.is_eof() || self.is_eol()
    }

    /// `markdownSpace`（空白とタブ）。
    fn is_space(&self) -> bool {
        matches!(self.byte(), Some(b' ' | b'\t'))
    }

    /// `markdownLineEndingOrSpace`（改行・空白・タブ）。
    fn is_eol_or_space(&self) -> bool {
        matches!(self.byte(), Some(b'\n' | b'\r' | b' ' | b'\t'))
    }

    fn kind(&self) -> Kind {
        kind_after_index(self.bytes, self.index)
    }

    /// `unicodeWhitespace`。micromark ではタブは文字ではない（コード -2）ので含めない。
    fn is_unicode_whitespace(&self) -> bool {
        !self.is_eof() && self.byte() != Some(b'\t') && self.kind() == Kind::Whitespace
    }

    /// `unicodePunctuation`。
    fn is_unicode_punctuation(&self) -> bool {
        !self.is_eof() && self.kind() == Kind::Punctuation
    }

    fn is_byte(&self, byte: u8) -> bool {
        self.byte() == Some(byte)
    }

    fn consume(&mut self) {
        let first = self.bytes[self.index];
        let len = match first {
            0x00..=0x7F => 1,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            _ => 4,
        };
        let end = (self.index + len).min(self.bytes.len());
        self.previous = core::str::from_utf8(&self.bytes[self.index..end])
            .ok()
            .and_then(|s| s.chars().next());
        self.index = end;
    }

    fn push(&mut self, enter: bool, name: Name, text: bool) {
        self.ops.push(Op {
            index: self.index,
            enter,
            name,
            text,
        });
    }

    fn enter(&mut self, name: Name) {
        self.push(true, name, false);
    }

    fn exit(&mut self, name: Name) {
        self.push(false, name, false);
    }

    /// `factorySpace(effects, ok, "whitespace")`: 空白とタブを 1 つの token にする。
    fn whitespace(&mut self) {
        if self.is_space() {
            self.enter(Name::SpaceOrTab);
            while self.is_space() {
                self.consume();
            }
            self.exit(Name::SpaceOrTab);
        }
    }

    /// `factoryName`。
    fn name(&mut self, name: Name) -> bool {
        if self.at_line_end() || self.is_unicode_punctuation() || self.is_unicode_whitespace() {
            return false;
        }
        self.enter(name.clone());
        self.consume();
        loop {
            let punctuation =
                self.is_unicode_punctuation() && !self.is_byte(b'-') && !self.is_byte(b'_');
            if self.at_line_end() || self.is_unicode_whitespace() || punctuation {
                self.exit(name);
                return !matches!(self.previous, Some('-' | '_'));
            }
            self.consume();
        }
    }

    /// `factoryLabel`（改行を許さない）。
    fn label(&mut self) -> bool {
        let f = self.flavor;
        let label = pick!(f, DirectiveLeafLabel, DirectiveContainerLabel);
        let marker = pick!(f, DirectiveLeafLabelMarker, DirectiveContainerLabelMarker);
        let string = pick!(f, DirectiveLeafLabelString, DirectiveContainerLabelString);
        self.enter(label.clone());
        self.enter(marker.clone());
        self.consume();
        self.exit(marker.clone());
        if self.is_byte(b']') {
            self.enter(marker.clone());
            self.consume();
            self.exit(marker);
            self.exit(label);
            return true;
        }
        self.enter(string.clone());
        self.push(true, Name::Data, true);
        let mut size = 0usize;
        let mut balance: i32 = 0;
        loop {
            if self.is_eof() || size > 999 {
                return false;
            }
            if self.is_byte(b'[') {
                balance += 1;
                if balance > 32 {
                    return false;
                }
            } else if self.is_byte(b']') {
                if balance == 0 {
                    break;
                }
                balance -= 1;
            }
            if self.is_eol() {
                return false;
            }
            let backslash = self.is_byte(b'\\');
            self.consume();
            if backslash && matches!(self.byte(), Some(b'[' | b'\\' | b']')) {
                self.consume();
                size += 1;
            }
        }
        self.exit(Name::Data);
        self.exit(string);
        self.enter(marker.clone());
        self.consume();
        self.exit(marker);
        self.exit(label);
        true
    }

    /// `factoryAttributes`（改行を許さない）。
    fn attributes(&mut self) -> bool {
        let f = self.flavor;
        let attributes = pick!(f, DirectiveLeafAttributes, DirectiveContainerAttributes);
        let attributes_marker = pick!(
            f,
            DirectiveLeafAttributesMarker,
            DirectiveContainerAttributesMarker
        );
        let attribute = pick!(f, DirectiveLeafAttribute, DirectiveContainerAttribute);
        let attribute_name = pick!(
            f,
            DirectiveLeafAttributeName,
            DirectiveContainerAttributeName
        );
        let initializer = pick!(
            f,
            DirectiveLeafAttributeInitializerMarker,
            DirectiveContainerAttributeInitializerMarker
        );
        self.enter(attributes.clone());
        self.enter(attributes_marker.clone());
        self.consume();
        self.exit(attributes_marker.clone());
        loop {
            // between
            if self.is_byte(b'#') || self.is_byte(b'.') {
                if !self.shortcut() {
                    return false;
                }
                continue;
            }
            if self.is_space() {
                self.whitespace();
                continue;
            }
            let punctuation =
                self.is_unicode_punctuation() && !self.is_byte(b'-') && !self.is_byte(b'_');
            if self.at_line_end() || self.is_unicode_whitespace() || punctuation {
                // end
                if self.is_byte(b'}') {
                    self.enter(attributes_marker.clone());
                    self.consume();
                    self.exit(attributes_marker);
                    self.exit(attributes);
                    return true;
                }
                return false;
            }
            self.enter(attribute.clone());
            self.enter(attribute_name.clone());
            self.consume();
            // name
            loop {
                let punctuation = self.is_unicode_punctuation()
                    && !matches!(self.byte(), Some(b'-' | b'.' | b':' | b'_'));
                if self.at_line_end() || self.is_unicode_whitespace() || punctuation {
                    self.exit(attribute_name.clone());
                    if self.is_space() {
                        self.whitespace();
                    }
                    break;
                }
                self.consume();
            }
            // nameAfter
            if self.is_byte(b'=') {
                self.enter(initializer.clone());
                self.consume();
                self.exit(initializer.clone());
                if !self.value() {
                    return false;
                }
            } else {
                self.exit(attribute.clone());
            }
        }
    }

    /// `#id` と `.class`（`shortcutStart` 以降）。
    fn shortcut(&mut self) -> bool {
        let f = self.flavor;
        let id = self.is_byte(b'#');
        let attribute = pick!(f, DirectiveLeafAttribute, DirectiveContainerAttribute);
        let (kind, marker, value) = if id {
            (
                pick!(f, DirectiveLeafAttributeId, DirectiveContainerAttributeId),
                pick!(
                    f,
                    DirectiveLeafAttributeIdMarker,
                    DirectiveContainerAttributeIdMarker
                ),
                pick!(
                    f,
                    DirectiveLeafAttributeIdValue,
                    DirectiveContainerAttributeIdValue
                ),
            )
        } else {
            (
                pick!(
                    f,
                    DirectiveLeafAttributeClass,
                    DirectiveContainerAttributeClass
                ),
                pick!(
                    f,
                    DirectiveLeafAttributeClassMarker,
                    DirectiveContainerAttributeClassMarker
                ),
                pick!(
                    f,
                    DirectiveLeafAttributeClassValue,
                    DirectiveContainerAttributeClassValue
                ),
            )
        };
        self.enter(attribute.clone());
        self.enter(kind.clone());
        self.enter(marker.clone());
        self.consume();
        self.exit(marker);
        // shortcutStartAfter
        if self.is_eof()
            || matches!(
                self.byte(),
                Some(b'"' | b'#' | b'\'' | b'.' | b'<' | b'=' | b'>' | b'`' | b'}')
            )
            || self.is_eol_or_space()
        {
            return false;
        }
        self.enter(value.clone());
        self.consume();
        loop {
            if self.is_eof()
                || matches!(self.byte(), Some(b'"' | b'\'' | b'<' | b'=' | b'>' | b'`'))
            {
                return false;
            }
            if matches!(self.byte(), Some(b'#' | b'.' | b'}')) || self.is_eol_or_space() {
                self.exit(value);
                self.exit(kind);
                self.exit(attribute);
                return true;
            }
            self.consume();
        }
    }

    /// `=` の後ろ（`valueBefore` 以降）。成功すれば属性を閉じた状態で戻る。
    fn value(&mut self) -> bool {
        let f = self.flavor;
        let attribute = pick!(f, DirectiveLeafAttribute, DirectiveContainerAttribute);
        let literal = pick!(
            f,
            DirectiveLeafAttributeValueLiteral,
            DirectiveContainerAttributeValueLiteral
        );
        let value = pick!(
            f,
            DirectiveLeafAttributeValue,
            DirectiveContainerAttributeValue
        );
        let marker = pick!(
            f,
            DirectiveLeafAttributeValueMarker,
            DirectiveContainerAttributeValueMarker
        );
        let data = pick!(
            f,
            DirectiveLeafAttributeValueData,
            DirectiveContainerAttributeValueData
        );
        loop {
            // valueBefore
            if self.is_eof()
                || matches!(self.byte(), Some(b'<' | b'=' | b'>' | b'`' | b'}'))
                || self.is_eol()
            {
                return false;
            }
            if self.is_byte(b'"') || self.is_byte(b'\'') {
                let quote = self.byte().unwrap();
                self.enter(literal.clone());
                self.enter(marker.clone());
                self.consume();
                self.exit(marker.clone());
                // valueQuotedStart / valueQuotedBetween / valueQuoted
                if self.byte() != Some(quote) {
                    self.enter(value.clone());
                    self.enter(data.clone());
                    loop {
                        if self.is_eof() || self.is_eol() {
                            return false;
                        }
                        if self.byte() == Some(quote) {
                            break;
                        }
                        self.consume();
                    }
                    self.exit(data);
                    self.exit(value);
                }
                self.enter(marker.clone());
                self.consume();
                self.exit(marker);
                self.exit(literal);
                self.exit(attribute);
                // valueQuotedAfter
                return self.is_byte(b'}') || self.is_eol_or_space();
            }
            if self.is_space() {
                self.whitespace();
                continue;
            }
            // 引用符なしの値
            self.enter(value.clone());
            self.enter(data.clone());
            self.consume();
            loop {
                if self.is_eof()
                    || matches!(self.byte(), Some(b'"' | b'\'' | b'<' | b'=' | b'>' | b'`'))
                {
                    return false;
                }
                if self.is_byte(b'}') || self.is_eol_or_space() {
                    self.exit(data);
                    self.exit(value);
                    self.exit(attribute);
                    return true;
                }
                self.consume();
            }
        }
    }

    /// 名前の後ろ（任意のラベル・属性・末尾の空白）から行末まで。
    fn tail(&mut self) -> bool {
        if self.is_byte(b'[') && !self.label() {
            return false;
        }
        if self.is_byte(b'{') && !self.attributes() {
            return false;
        }
        self.whitespace();
        self.at_line_end()
    }
}

/// leaf のヘッダ（`::name[label]{attributes}`）を走査する。`index` は最初の `:`。
fn scan_leaf(bytes: &[u8], index: usize) -> Option<Vec<Op>> {
    let mut scan = Scan::new(bytes, index, Flavor::Leaf);
    if !scan.is_byte(b':') {
        return None;
    }
    scan.enter(Name::DirectiveLeafSequence);
    scan.consume();
    if !scan.is_byte(b':') {
        return None;
    }
    scan.consume();
    scan.exit(Name::DirectiveLeafSequence);
    if !scan.name(Name::DirectiveLeafName) || !scan.tail() {
        return None;
    }
    scan.exit(Name::DirectiveLeaf);
    Some(scan.ops)
}

/// container の開きフェンスを走査する。戻り値は (イベント列, コロンの数)。
fn scan_container_open(bytes: &[u8], index: usize) -> Option<(Vec<Op>, usize)> {
    let mut scan = Scan::new(bytes, index, Flavor::Container);
    if !scan.is_byte(b':') {
        return None;
    }
    scan.enter(Name::DirectiveContainer);
    scan.enter(Name::DirectiveContainerFence);
    scan.enter(Name::DirectiveContainerSequence);
    let mut size = 0;
    while scan.is_byte(b':') {
        scan.consume();
        size += 1;
    }
    if size < 3 {
        return None;
    }
    scan.exit(Name::DirectiveContainerSequence);
    if !scan.name(Name::DirectiveContainerName) || !scan.tail() {
        return None;
    }
    scan.exit(Name::DirectiveContainerFence);
    Some((scan.ops, size))
}

/// container の閉じフェンスを走査する。`index` は行頭（コンテナ接頭辞の後ろ）。
fn scan_container_close(
    bytes: &[u8],
    index: usize,
    size: usize,
    max_indent: usize,
) -> Option<Vec<Op>> {
    let mut scan = Scan::new(bytes, index, Flavor::Container);
    // インデント（linePrefix）。codeIndented が有効なら最大 3 列（タブはタブストップ展開で数える）。
    let start = scan.index;
    let mut count = 0;
    while scan.is_space() {
        let step = if scan.is_byte(b'\t') {
            TAB_SIZE - (count % TAB_SIZE)
        } else {
            1
        };
        if count.saturating_add(step) > max_indent {
            break;
        }
        scan.consume();
        count += step;
    }
    if scan.index > start {
        scan.ops.push(Op {
            index: start,
            enter: true,
            name: Name::SpaceOrTab,
            text: false,
        });
        scan.exit(Name::SpaceOrTab);
    }
    scan.enter(Name::DirectiveContainerFence);
    scan.enter(Name::DirectiveContainerSequence);
    let mut colons = 0;
    while scan.is_byte(b':') {
        scan.consume();
        colons += 1;
    }
    if colons < size {
        return None;
    }
    scan.exit(Name::DirectiveContainerSequence);
    scan.whitespace();
    if !scan.at_line_end() {
        return None;
    }
    scan.exit(Name::DirectiveContainerFence);
    Some(scan.ops)
}

/// Start of a directive leaf (at optional whitespace).
///
/// ```markdown
/// > | ::name[label]{a=b}
///     ^
/// ```
pub fn leaf_start(tokenizer: &mut Tokenizer) -> State {
    tokenizer.enter(Name::DirectiveLeaf);
    if matches!(tokenizer.current, Some(b'\t' | b' ')) {
        tokenizer.attempt(State::Next(StateName::DirectiveLeafBefore), State::Nok);
        State::Retry(space_or_tab_min_max(tokenizer, 0, TAB_SIZE - 1))
    } else {
        State::Retry(StateName::DirectiveLeafBefore)
    }
}

/// At the first `:` of a leaf.
pub fn leaf_before(tokenizer: &mut Tokenizer) -> State {
    if tokenizer.current != Some(b':') {
        return State::Nok;
    }
    match scan_leaf(tokenizer.parse_state.bytes, tokenizer.point.index) {
        Some(ops) => {
            tokenizer.tokenize_state.directive_ops = ops;
            tokenizer.tokenize_state.directive_position = 0;
            State::Retry(StateName::DirectiveEmit)
        }
        None => State::Nok,
    }
}

/// Start of a container opening (at optional whitespace).
///
/// ```markdown
/// > | :::name[label]{a=b}
///     ^
/// ```
pub fn container_start(tokenizer: &mut Tokenizer) -> State {
    let index = tokenizer.tokenize_state.document_continued;
    if matches!(tokenizer.current, Some(b'\t' | b' ')) {
        // 自身が linePrefix を消費したことを印として残す（外側の SpaceOrTab と区別する）。
        tokenizer.tokenize_state.document_container_stack[index].initial_size = 1;
        tokenizer.attempt(State::Next(StateName::DirectiveContainerBefore), State::Nok);
        State::Retry(space_or_tab_min_max(
            tokenizer,
            0,
            if tokenizer.parse_state.options.constructs.code_indented {
                TAB_SIZE - 1
            } else {
                usize::MAX
            },
        ))
    } else {
        tokenizer.tokenize_state.document_container_stack[index].initial_size = 0;
        State::Retry(StateName::DirectiveContainerBefore)
    }
}

/// At the first `:` of a container opening.
pub fn container_before(tokenizer: &mut Tokenizer) -> State {
    if tokenizer.current != Some(b':') {
        return State::Nok;
    }
    match scan_container_open(tokenizer.parse_state.bytes, tokenizer.point.index) {
        Some((ops, size)) => {
            let index = tokenizer.tokenize_state.document_continued;
            let initial_size =
                if tokenizer.tokenize_state.document_container_stack[index].initial_size != 0
                    && tokenizer
                        .events
                        .last()
                        .is_some_and(|e| e.name == Name::SpaceOrTab)
                {
                    Slice::from_position(
                        tokenizer.parse_state.bytes,
                        &Position::from_exit_event(&tokenizer.events, tokenizer.events.len() - 1),
                    )
                    .len()
                } else {
                    0
                };
            let container = &mut tokenizer.tokenize_state.document_container_stack[index];
            container.size = size;
            container.initial_size = initial_size;
            tokenizer.tokenize_state.directive_ops = ops;
            tokenizer.tokenize_state.directive_position = 0;
            State::Retry(StateName::DirectiveEmit)
        }
        None => State::Nok,
    }
}

/// Start of the continuation of a container: a closing fence, or a content line.
///
/// ```markdown
///   | :::name
/// > | a
///     ^
/// > | :::
///     ^
/// ```
pub fn container_cont_start(tokenizer: &mut Tokenizer) -> State {
    let index = tokenizer.tokenize_state.document_continued;
    let (closed, size, initial_size) = {
        let container = &tokenizer.tokenize_state.document_container_stack[index];
        (container.closed, container.size, container.initial_size)
    };
    // 閉じフェンスの次の行では継続しない。
    if closed {
        return State::Nok;
    }
    let max_indent = if tokenizer.parse_state.options.constructs.code_indented {
        TAB_SIZE - 1
    } else {
        usize::MAX
    };
    match scan_container_close(
        tokenizer.parse_state.bytes,
        tokenizer.point.index,
        size,
        max_indent,
    ) {
        Some(ops) => {
            tokenizer.tokenize_state.document_container_stack[index].closed = true;
            tokenizer.tokenize_state.directive_ops = ops;
            tokenizer.tokenize_state.directive_position = 0;
            State::Retry(StateName::DirectiveEmit)
        }
        // 中身の行。開きフェンスのインデント（initialSize）分までを linePrefix として消費する。
        None => {
            if initial_size > 0 && matches!(tokenizer.current, Some(b'\t' | b' ')) {
                State::Retry(space_or_tab_min_max(tokenizer, 0, initial_size))
            } else {
                State::Ok
            }
        }
    }
}

/// Emit the scanned events while consuming bytes.
pub fn emit(tokenizer: &mut Tokenizer) -> State {
    loop {
        let position = tokenizer.tokenize_state.directive_position;
        let Some(op) = tokenizer.tokenize_state.directive_ops.get(position) else {
            break;
        };
        if op.index > tokenizer.point.index {
            break;
        }
        let (enter, name, text) = (op.enter, op.name.clone(), op.text);
        tokenizer.tokenize_state.directive_position += 1;
        if !enter {
            tokenizer.exit(name);
        } else if text {
            tokenizer.enter_link(
                name,
                Link {
                    previous: None,
                    next: None,
                    content: Content::Text,
                },
            );
        } else {
            tokenizer.enter(name);
        }
    }

    if tokenizer.tokenize_state.directive_position >= tokenizer.tokenize_state.directive_ops.len() {
        tokenizer.tokenize_state.directive_ops.clear();
        tokenizer.tokenize_state.directive_position = 0;
        State::Ok
    } else {
        tokenizer.consume();
        State::Next(StateName::DirectiveEmit)
    }
}
