//! 上流の golden（tests/golden/lint）との突き合わせ。
//!
//! 実装済みのルール（`RULES`）に関する違反だけを比較する。
//! 全ルールが揃っている場合は fix 後の本文も比較する。
//! `MDLINT_RULE=MD009` で 1 ルールに絞り、`MDLINT_VERBOSE=1` で差分を表示する。

use mdlint_core::{apply_fixes, js, lint_content, FrontMatter, Options, RULES};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// 上流のルール数（MD001〜MD060 の欠番を除く）。
const FULL_RULE_COUNT: usize = 53;

/// パーサの既知の差分で一致しない fixture（現在は無し）。
/// 解消したらここから外す。ここに挙げたものが一致した場合もテストを失敗させて気づけるようにする。
const KNOWN_PARSER_GAPS: &[&str] = &[];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `null` のキーを取り除く（上流は undefined のキーを出力しない）。
fn strip_nulls(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|_, v| !v.is_null());
            map.values_mut().for_each(strip_nulls);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_nulls),
        _ => {}
    }
}

fn run_golden_dir(fixtures: &Path, golden: &Path, known_gaps: &[&str], label: &str) {
    let only_rule = std::env::var("MDLINT_RULE").ok();
    let verbose = std::env::var("MDLINT_VERBOSE").is_ok();
    let implemented: Vec<&str> = RULES.iter().map(|r| r.names[0]).collect();
    let in_scope = |name: &str| match &only_rule {
        Some(only) => name == only,
        None => implemented.contains(&name),
    };
    let compare_fixed = RULES.len() == FULL_RULE_COUNT && only_rule.is_none();

    let mut files: Vec<_> = fs::read_dir(fixtures)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|f| f.ends_with(".md"))
        .collect();
    files.sort();

    let mut failed = Vec::new();
    let mut gaps_still_failing = Vec::new();
    for file in &files {
        let content = fs::read_to_string(fixtures.join(file)).unwrap();
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(golden.join(format!("{file}.json"))).unwrap())
                .unwrap();
        let actual_errors = lint_content(file, &content, &Options::default());

        let mut want: Vec<Value> = expected["errors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| in_scope(e["ruleNames"][0].as_str().unwrap()))
            .cloned()
            .collect();
        let mut got: Vec<Value> = actual_errors
            .iter()
            .filter(|e| in_scope(e.rule_names[0]))
            .map(|e| {
                let mut v = serde_json::to_value(e).unwrap();
                v.as_object_mut().unwrap().remove("ruleInformation");
                v
            })
            .collect();
        want.iter_mut().for_each(strip_nulls);
        got.iter_mut().for_each(strip_nulls);

        let mut ok = want == got;
        if ok && compare_fixed {
            ok = apply_fixes(&content, &actual_errors) == expected["fixed"].as_str().unwrap();
        }
        let known_gap = known_gaps.contains(&file.as_str());
        if known_gap {
            if !ok {
                gaps_still_failing.push(file.clone());
            }
            continue;
        }
        if !ok {
            if verbose {
                eprintln!(
                    "--- {file}\nexpected: {}\nactual:   {}",
                    json!(want),
                    json!(got)
                );
            }
            failed.push(file.clone());
        }
    }
    let total = files.len();
    eprintln!(
        "{label}: {}/{} 件一致（実装済みルール: {}、既知のパーサ差分: {}）",
        total - failed.len() - gaps_still_failing.len(),
        total,
        RULES.len(),
        gaps_still_failing.len()
    );
    if !failed.is_empty() {
        eprintln!("不一致: {}", failed.join(", "));
    }
    if only_rule.is_none() {
        for gap in known_gaps {
            assert!(
                gaps_still_failing.iter().any(|g| g == gap),
                "{gap} が一致するようになりました。KNOWN_PARSER_GAPS から外してください"
            );
        }
    }
    assert!(
        failed.is_empty(),
        "{label}: {} 件が golden と一致しません",
        failed.len()
    );
}

#[test]
fn golden_scenarios() {
    run_golden_dir(
        &root().join("tests/fixtures/markdownlint"),
        &root().join("tests/golden/lint"),
        KNOWN_PARSER_GAPS,
        "golden",
    );
}

#[test]
fn golden_custom_scenarios() {
    run_golden_dir(
        &root().join("tests/fixtures/custom"),
        &root().join("tests/golden/custom/lint"),
        &[],
        "custom",
    );
}

#[test]
fn golden_config_cases() {
    let verbose = std::env::var("MDLINT_VERBOSE").is_ok();
    let cases: Vec<Value> = serde_json::from_str(
        &fs::read_to_string(root().join("tests/fixtures/config_cases.json")).unwrap(),
    )
    .unwrap();
    let golden: Value = serde_json::from_str(
        &fs::read_to_string(root().join("tests/golden/config_cases.json")).unwrap(),
    )
    .unwrap();
    let mut failed = Vec::new();
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let mut opts = Options::default();
        if let Some(o) = case.get("options").and_then(Value::as_object) {
            if let Some(cfg) = o.get("config").and_then(Value::as_object) {
                opts.config = cfg.clone();
            }
            if let Some(no_inline) = o.get("noInlineConfig").and_then(Value::as_bool) {
                opts.no_inline_config = no_inline;
            }
            if o.get("frontMatter") == Some(&Value::Null) {
                opts.front_matter = FrontMatter::None;
            }
            if let Some(pat) = o.get("frontMatterRegex").and_then(Value::as_str) {
                opts.front_matter = FrontMatter::Custom(Rc::new(js::regex(pat, false).unwrap()));
            }
        }
        let mut inputs: Vec<(String, String)> = Vec::new();
        if let Some(files) = case.get("files").and_then(Value::as_array) {
            for f in files {
                let rel = f.as_str().unwrap();
                let content = fs::read_to_string(root().join(rel)).unwrap();
                inputs.push((rel.to_string(), content));
            }
        }
        if let Some(strings) = case.get("strings").and_then(Value::as_object) {
            for (k, v) in strings {
                inputs.push((k.clone(), v.as_str().unwrap().to_string()));
            }
        }
        let expected_case = &golden[name];
        for (key, content) in inputs {
            let actual_errors = lint_content(&key, &content, &opts);
            let mut want: Vec<Value> = expected_case[&key]["errors"].as_array().unwrap().clone();
            let mut got: Vec<Value> = actual_errors
                .iter()
                .map(|e| {
                    let mut v = serde_json::to_value(e).unwrap();
                    v.as_object_mut().unwrap().remove("ruleInformation");
                    v
                })
                .collect();
            want.iter_mut().for_each(strip_nulls);
            got.iter_mut().for_each(strip_nulls);
            let fixed_ok = apply_fixes(&content, &actual_errors)
                == expected_case[&key]["fixed"].as_str().unwrap();
            if want != got || !fixed_ok {
                if verbose {
                    eprintln!(
                        "--- {name}::{key}\nexpected: {}\nactual:   {}\nfixed_ok: {fixed_ok}",
                        json!(want),
                        json!(got)
                    );
                }
                failed.push(format!("{name}::{key}"));
            }
        }
    }
    eprintln!(
        "config_cases: {} ケース検証、不一致 {} 件",
        cases.len(),
        failed.len()
    );
    if !failed.is_empty() {
        eprintln!("不一致: {}", failed.join(", "));
    }
    assert!(
        failed.is_empty(),
        "config_cases: {} 件が golden と一致しません",
        failed.len()
    );
}

/// 登録順は結果のソートとビット位置を決めるので、上流の lib/rules.mjs と同じでなければならない。
#[test]
fn rule_order_matches_upstream() {
    let expected = "MD001,MD003,MD004,MD005,MD007,MD009,MD010,MD011,MD012,MD013,MD014,MD018,MD019,\
MD020,MD021,MD022,MD023,MD024,MD025,MD026,MD027,MD028,MD029,MD030,MD031,MD032,MD033,MD034,MD035,\
MD036,MD037,MD038,MD039,MD040,MD041,MD042,MD043,MD044,MD045,MD046,MD047,MD048,MD049,MD050,MD051,\
MD052,MD053,MD054,MD055,MD056,MD058,MD059,MD060";
    let actual: Vec<&str> = RULES.iter().map(|r| r.names[0]).collect();
    assert_eq!(actual.join(","), expected);
}
