//! markdownlint の Rust 移植。
//!
//! [markdownlint](https://github.com/DavidAnson/markdownlint)（MIT, David Anson）の
//! ルールと結果を、上流と同じ形で再現する。

#[macro_use]
pub mod js;
pub mod doc;
pub mod engine;
pub mod front_matter;
pub mod helpers;
pub mod parse;
pub mod rules;

pub use engine::{
    apply_fixes, lint_content, ConfigParser, ErrorInfo, FixInfo, FrontMatter, LintError, Options,
    Severity,
};
pub use rules::{Rule, RULES};
