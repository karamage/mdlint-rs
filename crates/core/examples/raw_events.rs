// デバッグ用: markdown-rs の生イベントをツリー表示する。
use mdlint_micromark::{parse, Constructs, Kind, ParseOptions};
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let src = std::fs::read_to_string(path).unwrap();
    let options = ParseOptions {
        constructs: Constructs {
            gfm_autolink_literal: true,
            gfm_footnote_definition: true,
            gfm_label_start_footnote: true,
            gfm_table: true,
            math_flow: true,
            math_text: true,
            ..Constructs::default()
        },
        ..ParseOptions::default()
    };
    let events = parse(&src, &options);
    let mut depth = 0;
    let mut stack = vec![];
    for e in &events {
        match e.kind {
            Kind::Enter => {
                stack.push(e.point.clone());
                println!(
                    "{}{:?} {}:{}({}+{})",
                    "  ".repeat(depth),
                    e.name,
                    e.point.line,
                    e.point.column,
                    e.point.index,
                    e.point.vs
                );
                depth += 1;
            }
            Kind::Exit => {
                depth -= 1;
                println!(
                    "{}/{:?} {}:{}({}+{})",
                    "  ".repeat(depth),
                    e.name,
                    e.point.line,
                    e.point.column,
                    e.point.index,
                    e.point.vs
                );
            }
        }
    }
}
