//! token 木の検索（上流の micromark-helpers.cjs に相当）。

use crate::js;
use crate::parse::{Id, Token, Tokens, NONE, T};

/// 文書（token 木と種別ごとの索引）。
pub struct Doc<'a> {
    pub tokens: Tokens<'a>,
    /// 種別ごとの token 番号（先行順）。
    by_kind: Vec<Vec<Id>>,
}

impl<'a> Doc<'a> {
    pub fn new(tokens: Tokens<'a>) -> Doc<'a> {
        let mut by_kind: Vec<Vec<Id>> = vec![Vec::new(); T::COUNT];
        for (id, token) in tokens.list.iter().enumerate() {
            by_kind[token.kind as usize].push(id as Id);
        }
        Doc { tokens, by_kind }
    }

    #[inline]
    pub fn get(&self, id: Id) -> &Token {
        &self.tokens.list[id as usize]
    }

    #[inline]
    pub fn kind(&self, id: Id) -> T {
        self.tokens.list[id as usize].kind
    }

    #[inline]
    pub fn text(&self, id: Id) -> &'a str {
        self.tokens.text(id)
    }

    #[inline]
    pub fn parent(&self, id: Id) -> Option<Id> {
        let parent = self.get(id).parent;
        (parent != NONE).then_some(parent)
    }

    pub fn children(&self, id: Id) -> Vec<Id> {
        self.tokens.children(id).collect()
    }

    pub fn roots(&self) -> Vec<Id> {
        self.tokens.roots().collect()
    }

    /// 兄弟（親の子、親がなければ最上位）。
    pub fn siblings(&self, id: Id) -> Vec<Id> {
        match self.parent(id) {
            Some(parent) => self.children(parent),
            None => self.roots(),
        }
    }

    /// `filterByTypes(tokens, types, htmlFlow)`（文書全体が対象）。
    pub fn filter(&self, types: &[T], html_flow: bool) -> Vec<Id> {
        let mut out: Vec<Id> = Vec::new();
        for kind in types {
            out.extend_from_slice(&self.by_kind[*kind as usize]);
        }
        if types.len() > 1 {
            out.sort_unstable();
            out.dedup();
        }
        if !html_flow {
            out.retain(|&id| !self.get(id).in_html_flow);
        }
        out
    }

    /// 部分木（`ids` とその子孫）から、種別が一致するものを先行順で集める。
    pub fn filter_in(&self, ids: &[Id], types: &[T], html_flow: bool) -> Vec<Id> {
        self.filter_by_predicate(
            ids,
            |id| types.contains(&self.kind(id)) && (html_flow || !self.get(id).in_html_flow),
            None::<fn(Id) -> Option<Vec<Id>>>,
        )
    }

    /// `filterByPredicate(tokens, allowed, transformChildren)`。
    ///
    /// `transform` が `Some(children)` を返せばその子だけをたどる。`None` なら通常の子。
    pub fn filter_by_predicate<A, F>(&self, ids: &[Id], allowed: A, transform: Option<F>) -> Vec<Id>
    where
        A: Fn(Id) -> bool,
        F: Fn(Id) -> Option<Vec<Id>>,
    {
        let mut result = Vec::new();
        let mut stack: Vec<(Vec<Id>, usize)> = vec![(ids.to_vec(), 0)];
        while let Some((array, index)) = stack.last_mut() {
            if *index < array.len() {
                let id = array[*index];
                *index += 1;
                if allowed(id) {
                    result.push(id);
                }
                if self.get(id).first_child != NONE {
                    let children = match &transform {
                        Some(f) => f(id).unwrap_or_else(|| self.children(id)),
                        None => self.children(id),
                    };
                    if !children.is_empty() {
                        stack.push((children, 0));
                    }
                }
            } else {
                stack.pop();
            }
        }
        result
    }

    /// `getDescendantsByType(parent, typePath)`。
    pub fn descendants(&self, parents: &[Id], path: &[&[T]]) -> Vec<Id> {
        let mut current: Vec<Id> = parents.to_vec();
        for types in path {
            let mut next = Vec::new();
            for &id in &current {
                for child in self.tokens.children(id) {
                    if types.contains(&self.kind(child)) {
                        next.push(child);
                    }
                }
            }
            current = next;
        }
        current
    }

    /// 最初の子孫（`getDescendantsByType(...)[0]`）。
    pub fn descendant(&self, parent: Id, path: &[&[T]]) -> Option<Id> {
        self.descendants(&[parent], path).into_iter().next()
    }

    /// `getParentOfType(token, types)`。
    pub fn parent_of_type(&self, id: Id, types: &[T]) -> Option<Id> {
        let mut current = self.parent(id);
        while let Some(parent) = current {
            if types.contains(&self.kind(parent)) {
                return Some(parent);
            }
            current = self.parent(parent);
        }
        None
    }

    /// 子のうち種別が一致するもの。
    pub fn children_of(&self, id: Id, types: &[T]) -> Vec<Id> {
        self.tokens
            .children(id)
            .filter(|&child| types.contains(&self.kind(child)))
            .collect()
    }

    /// 見出しの階層（`getHeadingLevel`）。
    pub fn heading_level(&self, heading: Id) -> usize {
        let marker = self
            .tokens
            .children(heading)
            .find(|&c| matches!(self.kind(c), T::AtxHeadingSequence | T::SetextHeadingLine));
        let text = marker.map_or("", |c| self.text(c));
        match text.as_bytes().first() {
            Some(b'#') => js::len(text).min(6),
            Some(b'-') => 2,
            _ => 1,
        }
    }

    /// 見出しの書式（`getHeadingStyle`）。
    pub fn heading_style(&self, heading: Id) -> &'static str {
        if self.kind(heading) == T::SetextHeading {
            return "setext";
        }
        let sequences = self
            .tokens
            .children(heading)
            .filter(|&c| self.kind(c) == T::AtxHeadingSequence)
            .count();
        if sequences == 1 {
            "atx"
        } else {
            "atx_closed"
        }
    }

    /// 見出しの本文（`getHeadingText`）。
    pub fn heading_text(&self, heading: Id) -> String {
        let mut text = String::new();
        for t in self.descendants(&[heading], &[&[T::AtxHeadingText, T::SetextHeadingText]]) {
            for child in self.tokens.children(t) {
                if self.kind(child) != T::HtmlText {
                    text.push_str(self.text(child));
                }
            }
        }
        js::trim(&text.replace('\n', " ")).to_string()
    }

    /// HTML タグの情報（`getHtmlTagInfo`）。`(close, name)`。
    pub fn html_tag_info(&self, id: Id) -> Option<(bool, &'a str)> {
        if self.kind(id) != T::HtmlText {
            return None;
        }
        html_tag_info(self.text(id))
    }

    /// htmlFlow がコメントだけからなるか（`isHtmlFlowComment`）。
    pub fn is_html_flow_comment(&self, id: Id) -> bool {
        self.kind(id) == T::HtmlFlow && crate::parse::is_html_flow_comment(self.text(id))
    }

    /// DocFX のタブ構文の見出しかどうか（`isDocfxTab`）。
    pub fn is_docfx_tab(&self, heading: Option<Id>) -> bool {
        let Some(heading) = heading else {
            return false;
        };
        if self.kind(heading) != T::AtxHeading {
            return false;
        }
        let texts = self.descendants(&[heading], &[&[T::AtxHeadingText]]);
        if texts.len() == 1 {
            let children = self.children(texts[0]);
            if children.len() == 1 && self.kind(children[0]) == T::Link {
                let strings = self.filter_in(
                    &self.children(children[0]),
                    &[T::ResourceDestinationString],
                    true,
                );
                return strings.len() == 1 && self.text(strings[0]).starts_with("#tab/");
            }
        }
        false
    }

    /// 引用の接頭辞（`getBlockQuotePrefixText`）。`prefixes` は blockQuotePrefix と linePrefix。
    pub fn block_quote_prefix_text(&self, prefixes: &[Id], line: u32, count: usize) -> String {
        let mut text = String::new();
        for &id in prefixes {
            if self.get(id).start_line == line {
                text.push_str(self.text(id));
            }
        }
        let mut one = js::trim_end(&text).to_string();
        one.push('\n');
        one.repeat(count)
    }
}

/// `getHtmlTagInfo` の本体（`/^<([^!>][^/\s>]*)/`）。
pub fn html_tag_info(text: &str) -> Option<(bool, &str)> {
    let rest = text.strip_prefix('<')?;
    let mut chars = rest.char_indices();
    let (_, first) = chars.next()?;
    if first == '!' || first == '>' {
        return None;
    }
    let mut end = first.len_utf8();
    for (index, c) in chars {
        if c == '/' || c == '>' || js::is_space(c) {
            break;
        }
        end = index + c.len_utf8();
    }
    let name = &rest[..end];
    Some(match name.strip_prefix('/') {
        Some(stripped) => (true, stripped),
        None => (false, name),
    })
}

/// micromark-helpers の nonContentTokens。
pub fn is_non_content(kind: T) -> bool {
    matches!(
        kind,
        T::BlockQuoteMarker
            | T::BlockQuotePrefix
            | T::BlockQuotePrefixWhitespace
            | T::GfmFootnoteDefinitionIndent
            | T::LineEnding
            | T::LineEndingBlank
            | T::LinePrefix
            | T::ListItemIndent
            | T::UndefinedReference
            | T::UndefinedReferenceCollapsed
            | T::UndefinedReferenceFull
            | T::UndefinedReferenceShortcut
    )
}
