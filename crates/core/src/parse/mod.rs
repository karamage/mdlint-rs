//! Markdown を micromark 互換の token 木へ変換する。
//!
//! トークナイザは markdown-rs を vendor した `mdlint-micromark` を使い、
//! そのイベント列を micromark（markdownlint が前提とする構造）へ写像する。

mod convert;
pub mod kind;

pub use convert::is_html_flow_comment;
pub use kind::T;

use mdlint_micromark::{Constructs, ParseOptions};

/// token の番号。`Tokens` 内の添字。
pub type Id = u32;

/// 親や兄弟がいないことを表す番号。
pub const NONE: Id = u32::MAX;

/// micromark 互換の token。
#[derive(Clone, Debug)]
pub struct Token {
    pub kind: T,
    /// 本文中の開始バイト位置。
    pub start: u32,
    /// 本文中の終了バイト位置。
    pub end: u32,
    /// 1 始まりの行番号。
    pub start_line: u32,
    /// 1 始まりの列番号（UTF-16 単位）。
    pub start_column: u32,
    pub end_line: u32,
    pub end_column: u32,
    pub parent: Id,
    pub first_child: Id,
    pub next_sibling: Id,
    /// htmlFlow の再パースで得た token かどうか。
    pub in_html_flow: bool,
}

/// 文書全体の token 木。先行順（flat order）で並ぶ。
#[derive(Debug, Default)]
pub struct Tokens<'a> {
    /// token の位置が指す本文。
    pub source: &'a str,
    pub list: Vec<Token>,
}

impl<'a> Tokens<'a> {
    /// token の本文。
    #[inline]
    pub fn text(&self, id: Id) -> &'a str {
        let t = &self.list[id as usize];
        &self.source[t.start as usize..t.end as usize]
    }

    #[inline]
    pub fn get(&self, id: Id) -> &Token {
        &self.list[id as usize]
    }

    /// 最上位の token を順にたどる。
    pub fn roots(&self) -> Siblings<'_> {
        Siblings {
            tokens: self,
            next: if self.list.is_empty() { NONE } else { 0 },
        }
    }

    /// 子 token を順にたどる。
    pub fn children(&self, id: Id) -> Siblings<'_> {
        Siblings {
            tokens: self,
            next: self.list[id as usize].first_child,
        }
    }

    /// 先行順で全 token をたどる。
    pub fn iter(&self) -> impl Iterator<Item = (Id, &Token)> {
        self.list.iter().enumerate().map(|(i, t)| (i as Id, t))
    }

    /// デバッグ・テスト用のダンプ（上流の golden と同じ書式）。
    pub fn dump(&self) -> String {
        let mut out = String::new();
        let mut stack: Vec<(Id, usize)> = self.roots().map(|id| (id, 0)).collect();
        stack.reverse();
        while let Some((id, depth)) = stack.pop() {
            let t = self.get(id);
            for _ in 0..depth {
                out.push_str("  ");
            }
            out.push_str(&format!(
                "{} {}:{}-{}:{}\n",
                t.kind.name(),
                t.start_line,
                t.start_column,
                t.end_line,
                t.end_column
            ));
            let at = stack.len();
            for child in self.children(id) {
                stack.push((child, depth + 1));
            }
            stack[at..].reverse();
        }
        out
    }
}

/// 兄弟 token のイテレータ。
pub struct Siblings<'a> {
    tokens: &'a Tokens<'a>,
    next: Id,
}

impl Iterator for Siblings<'_> {
    type Item = Id;

    #[inline]
    fn next(&mut self) -> Option<Id> {
        if self.next == NONE {
            return None;
        }
        let id = self.next;
        self.next = self.tokens.list[id as usize].next_sibling;
        Some(id)
    }
}

pub(crate) fn parse_options(reparse: bool) -> ParseOptions {
    ParseOptions {
        constructs: Constructs {
            gfm_autolink_literal: true,
            gfm_footnote_definition: true,
            gfm_label_start_footnote: true,
            gfm_table: true,
            math_flow: true,
            math_text: true,
            code_indented: !reparse,
            html_flow: !reparse,
            ..Constructs::default()
        },
        ..ParseOptions::default()
    }
}

/// Markdown（改行は `\n` に正規化済み）を token 木へ変換する。
pub fn parse(source: &str) -> Tokens<'_> {
    convert::parse(source)
}

#[doc(hidden)]
pub fn strip_front_matter_for_test(source: &str) -> &str {
    &source[crate::front_matter::front_matter_len(source)..]
}
