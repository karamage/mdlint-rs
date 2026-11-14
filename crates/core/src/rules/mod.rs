//! 組み込みルール。
//!
//! TODO: 各ルールを `mdXXX.rs` として移植し、上流と同じ順序で `RULES` に登録する
//! （順序は上流 lib/rules.mjs と同じ。MD019 と MD021 の間に MD020 が入る点に注意）。
//! 詳細は docs/HANDOFF.md を参照。

use crate::engine::{ErrorInfo, Params};

/// ルールの定義。
pub struct Rule {
    pub names: &'static [&'static str],
    pub description: &'static str,
    pub tags: &'static [&'static str],
    /// micromark の token を使うか（上流の `parser: "micromark"`）。
    pub uses_tokens: bool,
    pub run: fn(&Params, &mut Vec<ErrorInfo>),
}

/// 上流と同じ順序のルール一覧（未移植）。
pub static RULES: &[Rule] = &[];
