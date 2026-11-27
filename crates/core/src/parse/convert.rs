//! markdown-rs のイベント列を micromark 互換の token 木へ写像する。

use super::{parse_options, Token, Tokens, NONE, T};
use mdlint_micromark::{Event, Kind, Name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pt {
    off: u32,
    line: u32,
}

struct Raw {
    name: Name,
    start: Pt,
    end: Pt,
    children: Vec<Raw>,
}

pub(super) struct Node {
    kind: T,
    start: Pt,
    end: Pt,
    children: Vec<Node>,
    html_flow: bool,
    /// 隣接 data と結合しない data（ラベル開始の残骸）。
    unmerged: bool,
}

impl Node {
    fn new(kind: T, start: Pt, end: Pt) -> Node {
        Node {
            kind,
            start,
            end,
            children: Vec::new(),
            html_flow: false,
            unmerged: false,
        }
    }
}

fn raw_tree(events: &[Event], base_off: u32, base_line: u32) -> Vec<Raw> {
    let mut stack: Vec<Raw> = vec![Raw {
        name: Name::Data,
        start: Pt { off: 0, line: 0 },
        end: Pt { off: 0, line: 0 },
        children: Vec::new(),
    }];
    for event in events {
        let point = &event.point;
        let pt = Pt {
            off: base_off + point.index as u32 + u32::from(point.vs > 0),
            line: base_line + point.line as u32,
        };
        match event.kind {
            Kind::Enter => stack.push(Raw {
                name: event.name.clone(),
                start: pt,
                end: pt,
                children: Vec::new(),
            }),
            Kind::Exit => {
                let mut raw = stack.pop().expect("balanced events");
                raw.end = pt;
                stack.last_mut().expect("root").children.push(raw);
            }
        }
    }
    stack.pop().expect("root").children
}

/// 空白 token の写像方法。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ws {
    /// 常に `whitespace`。
    Plain,
    /// 行頭なら `linePrefix`、そうでなければ `lineSuffix`。
    Line,
    /// 固定の種別。
    Fixed(T),
    /// 先頭の子なら `linePrefix`、そうでなければ `whitespace`。
    FirstPrefix,
}

#[derive(Clone, Copy)]
struct Ctx {
    ws: Ws,
    table_head: bool,
    /// フロー（ブロック）コンテナ直下かどうか。
    flow: bool,
    /// 成立した強調・リンクラベルの内側かどうか（micromark の insideSpan）。
    span: bool,
    /// 変換中の子を持つ親が、行の中身（コンテナ接頭辞の後ろ）の先頭から始まるか。
    at_start: bool,
    /// 外側にある「インデント付き directiveContainer」の個数。
    /// 内側の directiveContainer の最初の行に並ぶ外側の linePrefix を識別するために使う。
    outer_indented_directives: usize,
}

struct Converter<'a> {
    source: &'a str,
    line_starts: &'a [u32],
    html_flow: bool,
}

impl Converter<'_> {
    fn text(&self, start: Pt, end: Pt) -> &str {
        &self.source[start.off as usize..end.off as usize]
    }

    fn convert_list(&self, raws: &[Raw], ctx: Ctx, out: &mut Vec<Node>) {
        let first = out.len();
        for (index, raw) in raws.iter().enumerate() {
            let before = out.len();
            self.convert(raw, raws, index, ctx, out);
            if hoists_line_prefix(&raw.name) && out.len() == before + 1 {
                hoist_leading(out);
            }
        }
        if ctx.flow {
            wrap_content(out, first);
            fix_container_exits(out, first);
            extend_unclosed_directive_at_eof(out, first, self.source.len());
        }
        if ctx.span {
            merge_span_data(out, first);
        }
    }

    fn leaf(&self, kind: T, raw: &Raw, out: &mut Vec<Node>) {
        out.push(Node::new(kind, raw.start, raw.end));
    }

    fn branch(&self, kind: T, raw: &Raw, ctx: Ctx, out: &mut Vec<Node>) {
        let mut node = Node::new(kind, raw.start, raw.end);
        self.convert_list(&raw.children, ctx, &mut node.children);
        out.push(node);
    }

    fn convert(&self, raw: &Raw, siblings: &[Raw], index: usize, ctx: Ctx, out: &mut Vec<Node>) {
        let at_start = ctx.flow
            || (index == 0 && ctx.at_start)
            || (index > 0
                && matches!(
                    siblings[index - 1].name,
                    Name::LineEnding
                        | Name::BlankLineEnding
                        | Name::BlockQuotePrefix
                        | Name::ListItemIndent
                        | Name::GfmFootnoteDefinitionIndent
                ))
            || (index > 0
                && siblings[index - 1].name == Name::SpaceOrTab
                && out.last().is_some_and(|n| n.kind == T::LinePrefix))
            || raw.start.off == self.line_starts[(raw.start.line - 1) as usize];
        let ctx = Ctx { at_start, ..ctx };
        let plain = Ctx {
            ws: Ws::Plain,
            flow: false,
            ..ctx
        };
        let line = Ctx {
            ws: Ws::Line,
            flow: false,
            ..ctx
        };
        let flow = Ctx {
            ws: Ws::Line,
            flow: true,
            ..ctx
        };
        match raw.name {
            Name::SpaceOrTab => {
                let kind = match ctx.ws {
                    Ws::Plain => T::Whitespace,
                    Ws::Fixed(kind) => kind,
                    Ws::FirstPrefix => {
                        if index == 0 {
                            T::LinePrefix
                        } else {
                            T::Whitespace
                        }
                    }
                    Ws::Line => {
                        let at_line_start = at_start;
                        if at_line_start {
                            T::LinePrefix
                        } else {
                            T::LineSuffix
                        }
                    }
                };
                self.leaf(kind, raw, out);
            }
            Name::LineEnding => self.leaf(T::LineEnding, raw, out),
            Name::BlankLineEnding => self.leaf(T::LineEndingBlank, raw, out),
            Name::Data | Name::DataAttention => self.leaf(T::Data, raw, out),
            Name::DataUnmerged => {
                let mut node = Node::new(T::Data, raw.start, raw.end);
                node.unmerged = true;
                out.push(node);
            }
            Name::ListItemIndent => self.leaf(T::ListItemIndent, raw, out),
            Name::GfmFootnoteDefinitionIndent => {
                self.leaf(T::GfmFootnoteDefinitionIndent, raw, out);
            }

            // 見出し
            Name::HeadingAtx => self.branch(T::AtxHeading, raw, plain, out),
            Name::HeadingAtxSequence => self.leaf(T::AtxHeadingSequence, raw, out),
            Name::HeadingAtxText => self.branch(T::AtxHeadingText, raw, line, out),
            Name::HeadingSetext => self.branch(T::SetextHeading, raw, line, out),
            Name::HeadingSetextText => self.branch(T::SetextHeadingText, raw, line, out),
            Name::HeadingSetextUnderline => {
                let mut node = Node::new(T::SetextHeadingLine, raw.start, raw.end);
                self.convert_list(&raw.children, plain, &mut node.children);
                out.push(node);
            }
            Name::HeadingSetextUnderlineSequence => {
                self.leaf(T::SetextHeadingLineSequence, raw, out);
            }

            // 段落・定義
            Name::Paragraph => self.branch(T::Paragraph, raw, line, out),
            Name::Definition => self.branch(T::Definition, raw, line, out),
            Name::DefinitionLabel => self.branch(T::DefinitionLabel, raw, line, out),
            Name::DefinitionLabelMarker => self.leaf(T::DefinitionLabelMarker, raw, out),
            Name::DefinitionLabelString => self.branch(T::DefinitionLabelString, raw, line, out),
            Name::DefinitionMarker => self.leaf(T::DefinitionMarker, raw, out),
            Name::DefinitionDestination => self.branch(T::DefinitionDestination, raw, line, out),
            Name::DefinitionDestinationLiteral => {
                self.branch(T::DefinitionDestinationLiteral, raw, line, out);
            }
            Name::DefinitionDestinationLiteralMarker => {
                self.leaf(T::DefinitionDestinationLiteralMarker, raw, out);
            }
            Name::DefinitionDestinationRaw => {
                self.branch(T::DefinitionDestinationRaw, raw, line, out);
            }
            Name::DefinitionDestinationString => {
                self.branch(T::DefinitionDestinationString, raw, line, out);
            }
            Name::DefinitionTitle => self.branch(T::DefinitionTitle, raw, line, out),
            Name::DefinitionTitleMarker => self.leaf(T::DefinitionTitleMarker, raw, out),
            Name::DefinitionTitleString => self.branch(T::DefinitionTitleString, raw, line, out),

            // リスト
            Name::ListOrdered | Name::ListUnordered => {
                let kind = if raw.name == Name::ListOrdered {
                    T::ListOrdered
                } else {
                    T::ListUnordered
                };
                let mut node = Node::new(kind, raw.start, raw.end);
                self.convert_list(&raw.children, flow, &mut node.children);
                push_hoisting_trailing(node, out);
            }
            Name::ListItem => {
                // micromark には listItem が存在しないので子をそのまま展開する。
                for (i, child) in raw.children.iter().enumerate() {
                    let before = out.len();
                    self.convert(child, &raw.children, i, flow, out);
                    if hoists_line_prefix(&child.name) && out.len() == before + 1 {
                        hoist_leading(out);
                    }
                }
            }
            Name::ListItemPrefix => {
                let inner = Ctx {
                    ws: Ws::Fixed(T::ListItemPrefixWhitespace),
                    flow: false,
                    ..ctx
                };
                self.branch(T::ListItemPrefix, raw, inner, out);
            }
            Name::ListItemMarker => self.leaf(T::ListItemMarker, raw, out),
            Name::ListItemValue => self.leaf(T::ListItemValue, raw, out),

            // micromark 互換: directive（leaf と container）
            Name::DirectiveLeaf => {
                let inner = Ctx {
                    ws: Ws::FirstPrefix,
                    ..plain
                };
                self.branch(T::DirectiveLeaf, raw, inner, out);
            }
            Name::DirectiveContainer => {
                // 開きフェンス自身がインデント（直前の linePrefix）を持つか判定する。
                // ただし外側のインデント付き directive が 1 つも無い場合に限らず、
                // 同じ行の直前に自分用の SpaceOrTab が並んでいるかで判断する。
                let own_prefix = index > 0
                    && siblings[index - 1].name == Name::SpaceOrTab
                    && siblings[index - 1].end == raw.start
                    && {
                        // 同じ行の先頭にある SpaceOrTab の個数が outer_indented_directives より多いなら自分用のインデント。
                        let mut k = index;
                        let mut prefixes = 0usize;
                        while k > 0
                            && siblings[k - 1].name == Name::SpaceOrTab
                            && siblings[k - 1].start.line == raw.start.line
                        {
                            prefixes += 1;
                            k -= 1;
                        }
                        prefixes > ctx.outer_indented_directives
                    };
                let inner_flow = Ctx {
                    outer_indented_directives: ctx.outer_indented_directives
                        + usize::from(own_prefix),
                    ..flow
                };
                let mut node = Node::new(T::DirectiveContainer, raw.start, raw.end);
                self.convert_list(&raw.children, inner_flow, &mut node.children);
                wrap_directive_content(&mut node, ctx.outer_indented_directives);
                push_hoisting_trailing(node, out);
            }
            Name::DirectiveContainerFence => {
                self.branch(T::DirectiveContainerFence, raw, plain, out)
            }
            Name::DirectiveLeafLabelString | Name::DirectiveContainerLabelString => {
                let inner = Ctx { span: true, ..line };
                let kind = if raw.name == Name::DirectiveLeafLabelString {
                    T::DirectiveLeafLabelString
                } else {
                    T::DirectiveContainerLabelString
                };
                self.branch(kind, raw, inner, out);
            }
            Name::DirectiveLeafSequence => self.leaf(T::DirectiveLeafSequence, raw, out),
            Name::DirectiveLeafName => self.leaf(T::DirectiveLeafName, raw, out),
            Name::DirectiveLeafLabelMarker => self.leaf(T::DirectiveLeafLabelMarker, raw, out),
            Name::DirectiveLeafAttributesMarker => {
                self.leaf(T::DirectiveLeafAttributesMarker, raw, out)
            }
            Name::DirectiveLeafAttributeName => self.leaf(T::DirectiveLeafAttributeName, raw, out),
            Name::DirectiveLeafAttributeInitializerMarker => {
                self.leaf(T::DirectiveLeafAttributeInitializerMarker, raw, out)
            }
            Name::DirectiveLeafAttributeValueMarker => {
                self.leaf(T::DirectiveLeafAttributeValueMarker, raw, out)
            }
            Name::DirectiveLeafAttributeValueData => {
                self.leaf(T::DirectiveLeafAttributeValueData, raw, out)
            }
            Name::DirectiveLeafAttributeIdMarker => {
                self.leaf(T::DirectiveLeafAttributeIdMarker, raw, out)
            }
            Name::DirectiveLeafAttributeIdValue => {
                self.leaf(T::DirectiveLeafAttributeIdValue, raw, out)
            }
            Name::DirectiveLeafAttributeClassMarker => {
                self.leaf(T::DirectiveLeafAttributeClassMarker, raw, out)
            }
            Name::DirectiveLeafAttributeClassValue => {
                self.leaf(T::DirectiveLeafAttributeClassValue, raw, out)
            }
            Name::DirectiveLeafLabel => self.branch(T::DirectiveLeafLabel, raw, plain, out),
            Name::DirectiveLeafAttributes => {
                self.branch(T::DirectiveLeafAttributes, raw, plain, out)
            }
            Name::DirectiveLeafAttribute => self.branch(T::DirectiveLeafAttribute, raw, plain, out),
            Name::DirectiveLeafAttributeId => {
                self.branch(T::DirectiveLeafAttributeId, raw, plain, out)
            }
            Name::DirectiveLeafAttributeClass => {
                self.branch(T::DirectiveLeafAttributeClass, raw, plain, out)
            }
            Name::DirectiveLeafAttributeValueLiteral => {
                self.branch(T::DirectiveLeafAttributeValueLiteral, raw, plain, out)
            }
            Name::DirectiveLeafAttributeValue => {
                self.branch(T::DirectiveLeafAttributeValue, raw, plain, out)
            }
            Name::DirectiveContainerSequence => self.leaf(T::DirectiveContainerSequence, raw, out),
            Name::DirectiveContainerName => self.leaf(T::DirectiveContainerName, raw, out),
            Name::DirectiveContainerLabelMarker => {
                self.leaf(T::DirectiveContainerLabelMarker, raw, out)
            }
            Name::DirectiveContainerAttributesMarker => {
                self.leaf(T::DirectiveContainerAttributesMarker, raw, out)
            }
            Name::DirectiveContainerAttributeName => {
                self.leaf(T::DirectiveContainerAttributeName, raw, out)
            }
            Name::DirectiveContainerAttributeInitializerMarker => {
                self.leaf(T::DirectiveContainerAttributeInitializerMarker, raw, out)
            }
            Name::DirectiveContainerAttributeValueMarker => {
                self.leaf(T::DirectiveContainerAttributeValueMarker, raw, out)
            }
            Name::DirectiveContainerAttributeValueData => {
                self.leaf(T::DirectiveContainerAttributeValueData, raw, out)
            }
            Name::DirectiveContainerAttributeIdMarker => {
                self.leaf(T::DirectiveContainerAttributeIdMarker, raw, out)
            }
            Name::DirectiveContainerAttributeIdValue => {
                self.leaf(T::DirectiveContainerAttributeIdValue, raw, out)
            }
            Name::DirectiveContainerAttributeClassMarker => {
                self.leaf(T::DirectiveContainerAttributeClassMarker, raw, out)
            }
            Name::DirectiveContainerAttributeClassValue => {
                self.leaf(T::DirectiveContainerAttributeClassValue, raw, out)
            }
            Name::DirectiveContainerLabel => {
                self.branch(T::DirectiveContainerLabel, raw, plain, out)
            }
            Name::DirectiveContainerAttributes => {
                self.branch(T::DirectiveContainerAttributes, raw, plain, out)
            }
            Name::DirectiveContainerAttribute => {
                self.branch(T::DirectiveContainerAttribute, raw, plain, out)
            }
            Name::DirectiveContainerAttributeId => {
                self.branch(T::DirectiveContainerAttributeId, raw, plain, out)
            }
            Name::DirectiveContainerAttributeClass => {
                self.branch(T::DirectiveContainerAttributeClass, raw, plain, out)
            }
            Name::DirectiveContainerAttributeValueLiteral => {
                self.branch(T::DirectiveContainerAttributeValueLiteral, raw, plain, out)
            }
            Name::DirectiveContainerAttributeValue => {
                self.branch(T::DirectiveContainerAttributeValue, raw, plain, out)
            }

            // 引用
            Name::BlockQuote => {
                let mut node = Node::new(T::BlockQuote, raw.start, raw.end);
                self.convert_list(&raw.children, flow, &mut node.children);
                push_hoisting_trailing(node, out);
            }
            Name::BlockQuotePrefix => {
                let inner = Ctx {
                    ws: Ws::Fixed(T::BlockQuotePrefixWhitespace),
                    flow: false,
                    ..ctx
                };
                self.branch(T::BlockQuotePrefix, raw, inner, out);
            }
            Name::BlockQuoteMarker => self.leaf(T::BlockQuoteMarker, raw, out),

            // コード
            Name::CodeIndented => self.branch(T::CodeIndented, raw, line, out),
            Name::CodeFlowChunk => self.leaf(T::CodeFlowValue, raw, out),
            Name::CodeFenced => {
                self.branch(T::CodeFenced, raw, line, out);
                clamp_end_to_last_child(out);
            }
            Name::CodeFencedFence => {
                let inner = Ctx {
                    ws: Ws::FirstPrefix,
                    ..plain
                };
                self.branch(T::CodeFencedFence, raw, inner, out);
            }
            Name::CodeFencedFenceSequence => self.leaf(T::CodeFencedFenceSequence, raw, out),
            Name::CodeFencedFenceInfo => self.branch(T::CodeFencedFenceInfo, raw, plain, out),
            Name::CodeFencedFenceMeta => self.branch(T::CodeFencedFenceMeta, raw, plain, out),
            Name::CodeText => self.raw_text(
                T::CodeText,
                T::CodeTextData,
                T::CodeTextPadding,
                raw,
                line,
                out,
            ),
            Name::CodeTextData => self.leaf(T::CodeTextData, raw, out),
            Name::CodeTextSequence => self.leaf(T::CodeTextSequence, raw, out),

            // 数式
            Name::MathFlow => {
                self.branch(T::MathFlow, raw, line, out);
                clamp_end_to_last_child(out);
            }
            Name::MathFlowFence => {
                let inner = Ctx {
                    ws: Ws::FirstPrefix,
                    ..plain
                };
                self.branch(T::MathFlowFence, raw, inner, out);
            }
            Name::MathFlowFenceSequence => self.leaf(T::MathFlowFenceSequence, raw, out),
            Name::MathFlowFenceMeta => self.branch(T::MathFlowFenceMeta, raw, plain, out),
            Name::MathFlowChunk => self.leaf(T::MathFlowValue, raw, out),
            Name::MathText => self.raw_text(
                T::MathText,
                T::MathTextData,
                T::MathTextPadding,
                raw,
                line,
                out,
            ),
            Name::MathTextData => self.leaf(T::MathTextData, raw, out),
            Name::MathTextSequence => self.leaf(T::MathTextSequence, raw, out),

            // HTML
            Name::HtmlFlow => self.html_flow(raw, out),
            Name::HtmlFlowData => self.leaf(T::HtmlFlowData, raw, out),
            Name::HtmlText => self.branch(T::HtmlText, raw, line, out),
            Name::HtmlTextData => self.leaf(T::HtmlTextData, raw, out),

            // 強調
            Name::Emphasis => self.branch(T::Emphasis, raw, line, out),
            Name::EmphasisSequence => self.leaf(T::EmphasisSequence, raw, out),
            Name::EmphasisText => {
                let inner = Ctx { span: true, ..line };
                self.branch(T::EmphasisText, raw, inner, out);
            }
            Name::Strong => self.branch(T::Strong, raw, line, out),
            Name::StrongSequence => self.leaf(T::StrongSequence, raw, out),
            Name::StrongText => {
                let inner = Ctx { span: true, ..line };
                self.branch(T::StrongText, raw, inner, out);
            }

            // リンク・画像
            Name::Link => self.branch(T::Link, raw, line, out),
            Name::Image => self.branch(T::Image, raw, line, out),
            Name::Label => self.branch(T::Label, raw, line, out),
            Name::LabelLink | Name::LabelEnd | Name::LabelImage => {
                // micromark ではマーカーが label の直下に並ぶ。
                for (i, child) in raw.children.iter().enumerate() {
                    self.convert(child, &raw.children, i, line, out);
                }
            }
            Name::LabelImageMarker => self.leaf(T::LabelImageMarker, raw, out),
            Name::LabelMarker => self.leaf(T::LabelMarker, raw, out),
            Name::LabelText => {
                let inner = Ctx { span: true, ..line };
                self.branch(T::LabelText, raw, inner, out);
            }
            Name::Resource => self.branch(T::Resource, raw, line, out),
            Name::ResourceMarker => self.leaf(T::ResourceMarker, raw, out),
            Name::ResourceDestination => self.branch(T::ResourceDestination, raw, line, out),
            Name::ResourceDestinationLiteral => {
                self.branch(T::ResourceDestinationLiteral, raw, line, out);
            }
            Name::ResourceDestinationLiteralMarker => {
                self.leaf(T::ResourceDestinationLiteralMarker, raw, out);
            }
            Name::ResourceDestinationRaw => self.branch(T::ResourceDestinationRaw, raw, line, out),
            Name::ResourceDestinationString => {
                self.branch(T::ResourceDestinationString, raw, line, out);
            }
            Name::ResourceTitle => self.branch(T::ResourceTitle, raw, line, out),
            Name::ResourceTitleMarker => self.leaf(T::ResourceTitleMarker, raw, out),
            Name::ResourceTitleString => self.branch(T::ResourceTitleString, raw, line, out),
            Name::Reference => self.branch(T::Reference, raw, line, out),
            Name::ReferenceMarker => self.leaf(T::ReferenceMarker, raw, out),
            Name::ReferenceString => self.branch(T::ReferenceString, raw, line, out),

            // 自動リンク
            Name::Autolink => self.branch(T::Autolink, raw, line, out),
            Name::AutolinkMarker => self.leaf(T::AutolinkMarker, raw, out),
            Name::AutolinkProtocol => self.leaf(T::AutolinkProtocol, raw, out),
            Name::AutolinkEmail => self.leaf(T::AutolinkEmail, raw, out),
            Name::GfmAutolinkLiteralWww => self.literal_autolink(T::LiteralAutolinkWww, raw, out),
            Name::GfmAutolinkLiteralProtocol => {
                self.literal_autolink(T::LiteralAutolinkHttp, raw, out);
            }
            Name::GfmAutolinkLiteralEmail
            | Name::GfmAutolinkLiteralMailto
            | Name::GfmAutolinkLiteralXmpp => {
                self.literal_autolink(T::LiteralAutolinkEmail, raw, out);
            }

            // 文字参照・エスケープ・改行
            Name::CharacterEscape => self.branch(T::CharacterEscape, raw, line, out),
            Name::CharacterEscapeMarker => self.leaf(T::EscapeMarker, raw, out),
            Name::CharacterEscapeValue => self.leaf(T::CharacterEscapeValue, raw, out),
            Name::CharacterReference => self.branch(T::CharacterReference, raw, line, out),
            Name::CharacterReferenceMarker | Name::CharacterReferenceMarkerSemi => {
                self.leaf(T::CharacterReferenceMarker, raw, out);
            }
            Name::CharacterReferenceMarkerHexadecimal => {
                self.leaf(T::CharacterReferenceMarkerHexadecimal, raw, out);
            }
            Name::CharacterReferenceMarkerNumeric => {
                self.leaf(T::CharacterReferenceMarkerNumeric, raw, out);
            }
            Name::CharacterReferenceValue => self.leaf(T::CharacterReferenceValue, raw, out),
            Name::HardBreakEscape => self.leaf(T::HardBreakEscape, raw, out),
            Name::HardBreakTrailing => self.leaf(T::HardBreakTrailing, raw, out),

            // 水平線
            Name::ThematicBreak => self.branch(T::ThematicBreak, raw, plain, out),
            Name::ThematicBreakSequence => self.leaf(T::ThematicBreakSequence, raw, out),

            // 表
            Name::GfmTable => self.branch(T::Table, raw, line, out),
            Name::GfmTableHead => {
                let inner = Ctx {
                    table_head: true,
                    ..line
                };
                self.branch(T::TableHead, raw, inner, out);
            }
            Name::GfmTableBody => {
                let inner = Ctx {
                    table_head: false,
                    ..line
                };
                self.branch(T::TableBody, raw, inner, out);
            }
            Name::GfmTableRow => self.branch(T::TableRow, raw, plain, out),
            Name::GfmTableDelimiterRow => self.branch(T::TableDelimiterRow, raw, plain, out),
            Name::GfmTableCell => {
                let kind = if ctx.table_head {
                    T::TableHeader
                } else {
                    T::TableData
                };
                self.branch(kind, raw, plain, out);
            }
            Name::GfmTableCellText => self.branch(T::TableContent, raw, line, out),
            Name::GfmTableCellDivider => self.leaf(T::TableCellDivider, raw, out),
            Name::GfmTableDelimiterCell => {
                // 区切り行の行頭空白だけは、先頭セルの中の linePrefix になる。
                let inner = Ctx {
                    ws: if index == 0 {
                        Ws::FirstPrefix
                    } else {
                        Ws::Plain
                    },
                    ..plain
                };
                self.branch(T::TableDelimiter, raw, inner, out);
            }
            Name::GfmTableDelimiterCellValue => self.branch(T::TableContent, raw, plain, out),
            Name::GfmTableDelimiterFiller => self.leaf(T::TableDelimiterFiller, raw, out),
            Name::GfmTableDelimiterMarker => self.leaf(T::TableDelimiterMarker, raw, out),

            // 脚注
            Name::GfmFootnoteCall => self.footnote_call(raw, out),
            Name::GfmFootnoteCallMarker => self.leaf(T::GfmFootnoteCallMarker, raw, out),
            Name::GfmFootnoteDefinition => {
                let mut node = Node::new(T::GfmFootnoteDefinition, raw.start, raw.end);
                self.convert_list(&raw.children, flow, &mut node.children);
                push_hoisting_trailing(node, out);
            }
            Name::GfmFootnoteDefinitionPrefix => {
                for (i, child) in raw.children.iter().enumerate() {
                    let inner = Ctx {
                        ws: Ws::Fixed(T::GfmFootnoteDefinitionWhitespace),
                        flow: false,
                        ..ctx
                    };
                    self.convert(child, &raw.children, i, inner, out);
                }
            }
            Name::GfmFootnoteDefinitionLabel => {
                self.branch(T::GfmFootnoteDefinitionLabel, raw, line, out);
            }
            Name::GfmFootnoteDefinitionLabelMarker => {
                self.leaf(T::GfmFootnoteDefinitionLabelMarker, raw, out);
            }
            Name::GfmFootnoteDefinitionLabelString => {
                self.branch(T::GfmFootnoteDefinitionLabelString, raw, line, out);
            }
            Name::GfmFootnoteDefinitionMarker => {
                self.leaf(T::GfmFootnoteDefinitionMarker, raw, out);
            }

            Name::ByteOrderMark => self.leaf(T::ByteOrderMark, raw, out),
            Name::UndefinedReferenceShortcut => {
                self.branch(T::UndefinedReferenceShortcut, raw, plain, out);
            }
            Name::UndefinedReferenceCollapsed => {
                self.branch(T::UndefinedReferenceCollapsed, raw, plain, out);
            }
            Name::UndefinedReferenceFull => self.branch(T::UndefinedReferenceFull, raw, plain, out),
            Name::UndefinedReference => self.branch(T::UndefinedReference, raw, plain, out),

            // それ以外（MDX など無効化している構文）は data として扱う。
            _ => self.leaf(T::Data, raw, out),
        }
    }

    /// コードスパン・インライン数式。micromark と同じく、隣接する data を結合し、
    /// 両端の空白（または改行）を padding にする。
    fn raw_text(&self, kind: T, data: T, padding: T, raw: &Raw, ctx: Ctx, out: &mut Vec<Node>) {
        let mut node = Node::new(kind, raw.start, raw.end);
        let mut children = Vec::new();
        self.convert_list(&raw.children, ctx, &mut children);
        // 隣接する data を結合する。
        let mut merged: Vec<Node> = Vec::with_capacity(children.len());
        for child in children {
            match merged.last_mut() {
                Some(last)
                    if last.kind == data && child.kind == data && last.end == child.start =>
                {
                    last.end = child.end;
                }
                _ => merged.push(child),
            }
        }
        let count = merged.len();
        if count >= 3 {
            let bytes = self.source.as_bytes();
            let (head, tail) = (1, count - 2);
            let head_ok = merged[head].kind == T::LineEnding
                || (merged[head].kind == data && bytes[merged[head].start.off as usize] == b' ');
            let tail_ok = merged[tail].kind == T::LineEnding
                || (merged[tail].kind == data && bytes[merged[tail].end.off as usize - 1] == b' ');
            if head_ok && tail_ok {
                // 両端を除いた範囲に、空白以外の data があるか。
                let from = if merged[head].kind == data {
                    merged[head].start.off + 1
                } else {
                    merged[head].end.off
                };
                let to = if merged[tail].kind == data {
                    merged[tail].end.off - 1
                } else {
                    merged[tail].start.off
                };
                let has_data = merged[head..=tail].iter().any(|n| {
                    n.kind == data
                        && (n.start.off.max(from)..n.end.off.min(to))
                            .any(|i| bytes[i as usize] != b' ')
                });
                if has_data {
                    // 末尾から先に処理する（添字がずれないように）。
                    if merged[tail].kind == data {
                        let end = merged[tail].end;
                        let split = Pt {
                            off: end.off - 1,
                            line: end.line,
                        };
                        merged[tail].end = split;
                        let pad = Node::new(padding, split, end);
                        if merged[tail].start == split {
                            merged[tail] = pad;
                        } else {
                            merged.insert(tail + 1, pad);
                        }
                    } else {
                        merged[tail].kind = padding;
                    }
                    if merged[head].kind == data {
                        let start = merged[head].start;
                        let split = Pt {
                            off: start.off + 1,
                            line: start.line,
                        };
                        let pad = Node::new(padding, start, split);
                        if merged[head].end == split {
                            merged[head] = pad;
                        } else {
                            merged[head].start = split;
                            merged.insert(head, pad);
                        }
                    } else {
                        merged[head].kind = padding;
                    }
                }
            }
        }
        node.children = merged;
        out.push(node);
    }

    fn literal_autolink(&self, kind: T, raw: &Raw, out: &mut Vec<Node>) {
        let mut node = Node::new(T::LiteralAutolink, raw.start, raw.end);
        node.children.push(Node::new(kind, raw.start, raw.end));
        out.push(node);
    }

    fn footnote_call(&self, raw: &Raw, out: &mut Vec<Node>) {
        let mut node = Node::new(T::GfmFootnoteCall, raw.start, raw.end);
        fn walk(converter: &Converter, raw: &Raw, out: &mut Vec<Node>) {
            for child in &raw.children {
                match child.name {
                    Name::LabelMarker => {
                        out.push(Node::new(
                            T::GfmFootnoteCallLabelMarker,
                            child.start,
                            child.end,
                        ));
                    }
                    Name::GfmFootnoteCallMarker => {
                        out.push(Node::new(T::GfmFootnoteCallMarker, child.start, child.end));
                    }
                    Name::LabelText => {
                        let mut string =
                            Node::new(T::GfmFootnoteCallString, child.start, child.end);
                        let ctx = Ctx {
                            ws: Ws::Line,
                            table_head: false,
                            flow: false,
                            span: false,
                            at_start: true,
                            outer_indented_directives: 0,
                        };
                        converter.convert_list(&child.children, ctx, &mut string.children);
                        out.push(string);
                    }
                    _ => walk(converter, child, out),
                }
            }
        }
        walk(self, raw, &mut node.children);
        out.push(node);
    }

    fn html_flow(&self, raw: &Raw, out: &mut Vec<Node>) {
        let mut node = Node::new(T::HtmlFlow, raw.start, raw.end);
        let ctx = Ctx {
            ws: Ws::Line,
            table_head: false,
            flow: false,
            span: false,
            at_start: true,
            outer_indented_directives: 0,
        };
        if self.html_flow || is_html_flow_comment(self.text(raw.start, raw.end)) {
            self.convert_list(&raw.children, ctx, &mut node.children);
        } else {
            // コメント以外の htmlFlow は、該当行を「インデントコード・htmlFlow 無効」で再パースする。
            let first_line = raw.start.line;
            let last_line = raw.end.line;
            let begin = self.line_starts[(first_line - 1) as usize] as usize;
            let end = line_end(self.source, self.line_starts, last_line);
            let slice = &self.source[begin..end];
            let events = mdlint_micromark::parse(slice, &parse_options(true));
            let raws = raw_tree(&events, begin as u32, first_line - 1);
            let inner = Converter {
                source: self.source,
                line_starts: self.line_starts,
                html_flow: true,
            };
            let root = Ctx {
                ws: Ws::Line,
                table_head: false,
                flow: true,
                span: false,
                at_start: true,
                outer_indented_directives: 0,
            };
            inner.convert_list(&raws, root, &mut node.children);
            mark_html_flow(&mut node.children);
        }
        out.push(node);
    }
}

/// コンテナ末尾の改行類をコンテナの外へ出してから追加する。
///
/// micromark はコンテナを「最後の中身の終端」で閉じるため、末尾の改行は外側に並ぶ。
fn push_hoisting_trailing(mut node: Node, out: &mut Vec<Node>) {
    // micromark 互換: 開きフェンスだけの directive container は、次の行が lazy で
    // nonLazyLine の確認に失敗するため、フェンス行の改行まで自身に含めて閉じる。
    // 親のコンテナも、その改行を含めた位置で閉じる。
    if ends_with_fence_eol(&node) {
        if let Some(last) = node.children.last_mut() {
            if last.kind == T::LineEndingBlank {
                last.kind = T::LineEnding;
            }
        }
        out.push(node);
        hoist_leading(out);
        return;
    }
    let mut keep = node.children.len();
    while keep > 0
        && matches!(
            node.children[keep - 1].kind,
            T::LineEnding | T::LineEndingBlank | T::LinePrefix | T::ListItemIndent
        )
    {
        keep -= 1;
    }
    // 改行が 1 つも無ければ何も動かさない。動かすのは最初の改行から後ろ。
    match node.children[keep..]
        .iter()
        .position(|n| matches!(n.kind, T::LineEnding | T::LineEndingBlank))
    {
        Some(offset) => keep += offset,
        None => keep = node.children.len(),
    }
    let hoisted: Vec<Node> = node.children.drain(keep..).collect();
    if let Some(first) = hoisted.first() {
        node.end = first.start;
    }
    out.push(node);
    hoist_leading(out);
    out.extend(hoisted);
}

/// 末尾の子をたどった先が「フェンス + 改行だけ」の directive container か。
fn ends_with_fence_eol(node: &Node) -> bool {
    match node.kind {
        T::DirectiveContainer => {
            matches!(node.children.as_slice(),
                [f, e] if f.kind == T::DirectiveContainerFence
                    && matches!(e.kind, T::LineEnding | T::LineEndingBlank))
        }
        T::ListUnordered | T::ListOrdered | T::BlockQuote => {
            node.children.last().map_or(false, ends_with_fence_eol)
        }
        _ => false,
    }
}

fn is_container(kind: T) -> bool {
    matches!(
        kind,
        T::ListOrdered
            | T::ListUnordered
            | T::BlockQuote
            | T::GfmFootnoteDefinition
            | T::DirectiveContainer
    )
}

/// コンテナの終端を micromark と同じ形に直す。
///
/// micromark はコンテナ（リスト・引用・脚注定義）を閉じるとき、直前に並ぶ改行を
/// コンテナの外へ出し、その先頭を `lineEnding` にする。ただし、同じ行で新しい
/// コンテナが始まって閉じた場合は、その行の接頭辞（`blockQuotePrefix` など）までが
/// 閉じたコンテナの中に残る。
fn fix_container_exits(out: &mut Vec<Node>, first: usize) {
    let mut index = first;
    while index < out.len() {
        if !is_container(out[index].kind) {
            index += 1;
            continue;
        }
        let mut run_end = index + 1;
        while run_end < out.len()
            && matches!(
                out[run_end].kind,
                T::LineEnding
                    | T::LineEndingBlank
                    | T::LinePrefix
                    | T::ListItemIndent
                    | T::BlockQuotePrefix
                    | T::GfmFootnoteDefinitionIndent
            )
        {
            run_end += 1;
        }
        let followed_by_container = run_end < out.len() && is_container(out[run_end].kind);
        // 新しいコンテナ自身の行頭空白は、閉じる処理より後に現れる。
        let mut limit = run_end;
        while limit > index + 1 && out[limit - 1].kind == T::LinePrefix {
            limit -= 1;
        }
        let stopper = if followed_by_container {
            (index + 1..limit).rev().find(|&i| {
                matches!(
                    out[i].kind,
                    T::BlockQuotePrefix | T::GfmFootnoteDefinitionIndent
                )
            })
        } else {
            None
        };
        if let Some(stopper) = stopper {
            let mut absorb_end = stopper + 1;
            while absorb_end < limit
                && !matches!(out[absorb_end].kind, T::LineEnding | T::LineEndingBlank)
            {
                absorb_end += 1;
            }
            let absorbed: Vec<Node> = out.drain(index + 1..absorb_end).collect();
            let end = absorbed[absorbed.len() - 1].end;
            // 閉じたコンテナの連なり（末尾の子がコンテナである限り潜る）すべての終端を伸ばす。
            let mut current = &mut out[index];
            loop {
                current.end = end;
                let descend = current
                    .children
                    .last()
                    .map_or(false, |last| is_container(last.kind));
                if !descend {
                    break;
                }
                current = current.children.last_mut().expect("child");
            }
            current.children.extend(absorbed);
        } else if index + 1 < out.len() && out[index + 1].kind == T::LineEndingBlank {
            out[index + 1].kind = T::LineEnding;
        }
        index += 1;
    }
}

/// 行頭の空白を構文の内側に含める markdown-rs の構造を、micromark の
/// 「`linePrefix` が構文の手前に並ぶ」構造へ直す対象かどうか。
fn hoists_line_prefix(name: &Name) -> bool {
    matches!(
        name,
        Name::HeadingAtx
            | Name::HeadingSetext
            | Name::ThematicBreak
            | Name::GfmTable
            | Name::GfmTableBody
            | Name::GfmTableRow
            | Name::HeadingSetextUnderline
            | Name::Definition
            | Name::Paragraph
            | Name::CodeFenced
            | Name::DirectiveLeaf
            | Name::MathFlow
    )
}

/// `out` の末尾ノードの先頭にある空白を、そのノードの手前へ `linePrefix` として出す。
fn hoist_leading(out: &mut Vec<Node>) {
    let node = out.last_mut().expect("node");
    let start = node.start;
    // 先頭の子をたどり、ノードの開始位置にある空白の葉を探す。
    let mut depth = 0;
    let mut current: &Node = node;
    let found = loop {
        match current.children.first() {
            Some(first) if first.start == start => {
                depth += 1;
                if first.children.is_empty() {
                    break matches!(first.kind, T::LinePrefix | T::Whitespace | T::LineSuffix);
                }
                current = first;
            }
            _ => break false,
        }
    };
    if !found {
        return;
    }
    let mut current: &mut Node = node;
    let mut prefix = None;
    for level in 0..depth {
        if level + 1 == depth {
            prefix = Some(current.children.remove(0));
        } else {
            current = &mut current.children[0];
        }
    }
    let mut prefix = prefix.expect("prefix");
    prefix.kind = T::LinePrefix;
    let new_start = prefix.end;
    let mut current: &mut Node = out.last_mut().expect("node");
    for _ in 0..depth {
        current.start = new_start;
        match current.children.first_mut() {
            Some(first) if first.start == start => current = first,
            _ => break,
        }
    }
    let at = out.len() - 1;
    out.insert(at, prefix);
}

/// 閉じていないフェンスの終端を最後の子の終端にそろえる。markdown-rs はコンテナが
/// 閉じるとき、フェンスの exit を後続の空行の後ろに置くことがある。
fn clamp_end_to_last_child(out: &mut [Node]) {
    if let Some(node) = out.last_mut() {
        if let Some(last) = node.children.last() {
            if last.end.off < node.end.off {
                node.end = last.end;
            }
        }
    }
}

fn mark_html_flow(nodes: &mut [Node]) {
    for node in nodes {
        node.html_flow = true;
        mark_html_flow(&mut node.children);
    }
}

fn line_end(source: &str, line_starts: &[u32], line: u32) -> usize {
    // `line` は 1 始まり。行末（改行を含まない）のバイト位置を返す。
    match line_starts.get(line as usize) {
        Some(next) => (*next - 1) as usize,
        None => source.len(),
    }
}

/// HTML コメントだけからなる htmlFlow かどうか（上流の isHtmlFlowComment と同じ判定）。
pub fn is_html_flow_comment(text: &str) -> bool {
    if text.len() >= 7 && text.starts_with("<!--") && text.ends_with("-->") {
        let comment = &text[4..text.len() - 3];
        !comment.starts_with('>') && !comment.starts_with("->") && !comment.ends_with('-')
    } else {
        false
    }
}

/// 隣接する data を結合する（ラベル開始の残骸は結合しない）。
fn merge_span_data(out: &mut Vec<Node>, first: usize) {
    let mut index = first + 1;
    while index < out.len() {
        let mergeable = {
            let (previous, current) = (&out[index - 1], &out[index]);
            previous.kind == T::Data
                && current.kind == T::Data
                && !previous.unmerged
                && !current.unmerged
                && previous.end == current.start
        };
        if mergeable {
            let end = out[index].end;
            out[index - 1].end = end;
            out.remove(index);
        } else {
            index += 1;
        }
    }
}

/// 定義と段落の並びを micromark の `content` で包む。
fn wrap_content(out: &mut Vec<Node>, first: usize) {
    let mut index = first;
    while index < out.len() {
        if !matches!(out[index].kind, T::Definition | T::Paragraph) {
            index += 1;
            continue;
        }
        // 連続する定義（と末尾の段落）の範囲を求める。
        let mut last = index;
        while out[last].kind == T::Definition {
            let mut next = last + 1;
            if next < out.len() && out[next].kind == T::LineEnding {
                next += 1;
                while next < out.len()
                    && matches!(
                        out[next].kind,
                        T::LinePrefix | T::BlockQuotePrefix | T::ListItemIndent
                    )
                {
                    next += 1;
                }
                if next < out.len() && matches!(out[next].kind, T::Definition | T::Paragraph) {
                    last = next;
                    continue;
                }
            }
            break;
        }
        let children: Vec<Node> = out.drain(index..=last).collect();
        let mut content = Node::new(
            T::Content,
            children[0].start,
            children[children.len() - 1].end,
        );
        content.children = children;
        out.insert(index, content);
        index += 1;
    }
}

struct Flattener<'a> {
    source: &'a str,
    line_starts: &'a [u32],
    ascii: bool,
    list: Vec<Token>,
}

impl Flattener<'_> {
    fn column(&self, pt: Pt) -> u32 {
        let line_start = self.line_starts[(pt.line - 1) as usize];
        if self.ascii {
            pt.off - line_start + 1
        } else {
            let slice = &self.source.as_bytes()[line_start as usize..pt.off as usize];
            utf16_len(slice) + 1
        }
    }

    fn flatten(&mut self, nodes: Vec<Node>, parent: u32) -> u32 {
        let mut first = NONE;
        let mut previous = NONE;
        for node in nodes {
            let id = self.list.len() as u32;
            let token = Token {
                kind: node.kind,
                start: node.start.off,
                end: node.end.off,
                start_line: node.start.line,
                start_column: self.column(node.start),
                end_line: node.end.line,
                end_column: self.column(node.end),
                parent,
                first_child: NONE,
                next_sibling: NONE,
                in_html_flow: node.html_flow,
            };
            self.list.push(token);
            if previous == NONE {
                first = id;
            } else {
                self.list[previous as usize].next_sibling = id;
            }
            previous = id;
            if !node.children.is_empty() {
                let first_child = self.flatten(node.children, id);
                self.list[id as usize].first_child = first_child;
            }
        }
        first
    }
}

/// UTF-8 バイト列の UTF-16 での長さ。
#[inline]
pub(crate) fn utf16_len(bytes: &[u8]) -> u32 {
    let mut count = 0u32;
    for &byte in bytes {
        // 継続バイト以外を数え、4 バイト文字（サロゲートペア）は 2 と数える。
        if byte & 0xC0 != 0x80 {
            count += 1;
        }
        if byte >= 0xF0 {
            count += 1;
        }
    }
    count
}

pub(super) fn parse(source: &str) -> Tokens<'_> {
    let mut line_starts: Vec<u32> = vec![0];
    for (index, byte) in source.bytes().enumerate() {
        if byte == b'\n' {
            line_starts.push(index as u32 + 1);
        }
    }
    let events = mdlint_micromark::parse(source, &parse_options(false));
    let raws = raw_tree(&events, 0, 0);
    let converter = Converter {
        source,
        line_starts: &line_starts,
        html_flow: false,
    };
    let mut nodes = Vec::new();
    let root = Ctx {
        ws: Ws::Line,
        table_head: false,
        flow: true,
        span: false,
        at_start: true,
        outer_indented_directives: 0,
    };
    converter.convert_list(&raws, root, &mut nodes);
    let mut flattener = Flattener {
        source,
        line_starts: &line_starts,
        ascii: source.is_ascii(),
        list: Vec::with_capacity(events.len() / 2 + 16),
    };
    flattener.flatten(nodes, NONE);
    Tokens {
        source,
        list: flattener.list,
    }
}

/// 閉じフェンスを持たない directiveContainer が末尾の改行群を経て EOF に達している場合、
/// それらの改行を `directiveContainer`（および `directiveContainerContent`）の中へ取り込む。
///
/// 上流 micromark は閉じフェンス無しで EOF まで続く container について、末尾の改行も
/// `chunkDocument` の内側に含める。
fn extend_unclosed_directive_at_eof(out: &mut Vec<Node>, first: usize, source_len: usize) {
    // 末尾に合成された未定義参照トークン（label_end の shim）を飛ばして本文の終端を見る。
    let mut end = out.len();
    while end > first
        && matches!(
            out[end - 1].kind,
            T::UndefinedReferenceShortcut
                | T::UndefinedReferenceCollapsed
                | T::UndefinedReferenceFull
        )
    {
        end -= 1;
    }
    if end <= first {
        return;
    }
    if out[end - 1].end.off as usize != source_len {
        return;
    }
    let mut last_non_eol = end;
    while last_non_eol > first
        && matches!(
            out[last_non_eol - 1].kind,
            T::LineEnding | T::LineEndingBlank
        )
    {
        last_non_eol -= 1;
    }
    if last_non_eol == first || last_non_eol == end {
        return;
    }
    let idx = last_non_eol - 1;
    if out[idx].kind != T::DirectiveContainer {
        return;
    }
    // 閉じフェンスがあるコンテナ（directiveContainerContent の末尾が DirectiveContainerFence）は対象外。
    let has_closing_fence = out[idx].children.last().is_some_and(|c| {
        c.kind == T::DirectiveContainerContent
            && c.children
                .last()
                .is_some_and(|k| k.kind == T::DirectiveContainerFence)
    });
    if has_closing_fence {
        return;
    }
    let trailing: Vec<Node> = out.drain(last_non_eol..end).collect();
    let new_end = trailing.last().unwrap().end;
    let node = &mut out[idx];
    node.end = new_end;
    if let Some(content) = node
        .children
        .last_mut()
        .filter(|c| c.kind == T::DirectiveContainerContent)
    {
        content.end = new_end;
        content.children.extend(trailing);
    } else {
        // 開きフェンス直後に空行だけがあって EOF の場合。
        let mut iter = trailing.into_iter();
        if node
            .children
            .last()
            .is_some_and(|c| c.kind == T::DirectiveContainerFence)
        {
            if let Some(mut eol) = iter.next() {
                if eol.kind == T::LineEndingBlank {
                    eol.kind = T::LineEnding;
                }
                node.children.push(eol);
            }
        }
        let rest: Vec<Node> = iter.collect();
        if !rest.is_empty() {
            let mut content = Node::new(
                T::DirectiveContainerContent,
                rest[0].start,
                rest[rest.len() - 1].end,
            );
            content.children = rest;
            node.children.push(content);
        }
    }
}

/// micromark 互換: `directiveContainerContent` で、開きフェンスの次の改行より後ろを包む。
///
/// 上流は開きフェンスの行の改行をコンテナの直下に置き、その後ろ（閉じフェンスを含む）を
/// `directiveContainerContent` にまとめる。末尾の改行は包まない。
fn wrap_directive_content(node: &mut Node, outer_indented_directives: usize) {
    let Some(fence) = node
        .children
        .iter()
        .position(|c| c.kind == T::DirectiveContainerFence)
    else {
        return;
    };
    // 開きフェンスの行の改行（先頭の lineEndingBlank は lineEnding にする）。
    let mut start = fence + 1;
    if let Some(eol) = node.children.get_mut(start) {
        if matches!(eol.kind, T::LineEnding | T::LineEndingBlank) {
            eol.kind = T::LineEnding;
            start += 1;
        }
    }
    // 外側のコンテナ（引用・リスト・脚注・インデント付き directive）の接頭辞は
    // directiveContainerContent の手前に並ぶ。
    let mut skipped_line_prefixes = 0usize;
    while start < node.children.len() {
        match node.children[start].kind {
            T::BlockQuotePrefix | T::ListItemIndent | T::GfmFootnoteDefinitionIndent => {
                start += 1;
            }
            T::LinePrefix if skipped_line_prefixes < outer_indented_directives => {
                skipped_line_prefixes += 1;
                start += 1;
            }
            _ => break,
        }
    }
    let mut end = node.children.len();
    while end > start
        && matches!(
            node.children[end - 1].kind,
            T::LineEnding | T::LineEndingBlank
        )
    {
        end -= 1;
    }
    if start >= end {
        return;
    }
    let inner: Vec<Node> = node.children.drain(start..end).collect();
    let mut content = Node::new(
        T::DirectiveContainerContent,
        inner[0].start,
        inner[inner.len() - 1].end,
    );
    content.children = inner;
    node.children.insert(start, content);
}
