//! micromark 互換の Markdown トークナイザ。
//!
//! [markdown-rs](https://github.com/wooorm/markdown-rs)（MIT, Titus Wormer）を
//! vendor し、markdownlint が必要とするイベント列を公開するよう改変したもの。
#![allow(clippy::all)]
#![allow(dead_code)]

extern crate alloc;
pub mod configuration;
mod construct;
pub mod event;
pub mod message;
mod parser;
mod resolve;
mod state;
mod subtokenize;
mod tokenizer;
pub mod unist;
mod util;

pub use configuration::{Constructs, ParseOptions};
pub use event::{Event, Kind, Name, Point};
pub(crate) use util::line_ending::LineEnding;
pub(crate) use util::mdx::{
    EsmParse as MdxEsmParse, ExpressionKind as MdxExpressionKind,
    ExpressionParse as MdxExpressionParse, Signal as MdxSignal,
};

/// Markdown をイベント列へ変換する。
pub fn parse(value: &str, options: &ParseOptions) -> Vec<Event> {
    match parser::parse(value, options) {
        Ok((events, _)) => events,
        // MDX を無効にしている限りエラーにはならない。
        Err(_) => Vec::new(),
    }
}
