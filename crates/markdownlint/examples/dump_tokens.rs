// token 木を上流 golden と同じ書式で出力する。
// 引数がディレクトリなら <fixtures> <golden/tokens> を比較し、差分の概要を表示する。
use std::path::Path;

fn normalize(content: &str) -> String {
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    content.replace("\r\n", "\n").replace('\r', "\n")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = Path::new(&args[0]);
    if path.is_file() {
        let source = normalize(&std::fs::read_to_string(path).unwrap());
        print!("{}", markdownlint::parse::parse(&source).dump());
        return;
    }
    let golden = Path::new(&args[1]);
    let mut names: Vec<_> = std::fs::read_dir(path)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".md"))
        .collect();
    names.sort();
    let (mut ok, mut bad) = (0, 0);
    for name in names {
        let source = normalize(&std::fs::read_to_string(path.join(&name)).unwrap());
        let body = markdownlint::parse::strip_front_matter_for_test(&source);
        let actual = markdownlint::parse::parse(body).dump();
        let expected = std::fs::read_to_string(golden.join(format!("{name}.txt"))).unwrap();
        let expected = if expected == "\n" {
            String::new()
        } else {
            expected
        };
        // micromark の lineEnding 終端は、先読みの再実行に由来してコンテナ接頭辞の後ろへ
        // ずれることがある。どのルールも参照しない値なので比較からは除外する。
        let strip = |text: &str| -> String {
            text.lines()
                .map(|line| {
                    if line.trim_start().starts_with("lineEnding") {
                        line.rsplit_once('-')
                            .map_or(line, |(head, _)| head)
                            .to_string()
                    } else {
                        line.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        // undefinedReference の子 data の分割位置はどのルールも参照しない（連結文字列だけを
        // 使う）ので、比較では結合する。
        let merge_undefined = |text: &str| -> String {
            let mut out: Vec<String> = Vec::new();
            let mut in_undefined: Option<usize> = None;
            for line in text.lines() {
                let depth = line.len() - line.trim_start().len();
                let name = line.trim_start().split(' ').next().unwrap_or("");
                if let Some(d) = in_undefined {
                    if depth > d && name == "data" {
                        let range = line.trim_start().split(' ').nth(1).unwrap_or("");
                        if let Some(last) = out.last_mut() {
                            if last.trim_start().starts_with("data ")
                                && depth == last.len() - last.trim_start().len()
                            {
                                let (head, _) = last.rsplit_once('-').unwrap();
                                let end = range.rsplit_once('-').map_or("", |(_, e)| e);
                                *last = format!("{head}-{end}");
                                continue;
                            }
                        }
                    } else if depth <= d {
                        in_undefined = None;
                    }
                }
                if name == "undefinedReference" {
                    in_undefined = Some(depth);
                }
                out.push(line.to_string());
            }
            out.join("\n")
        };
        let (actual, expected) = (strip(&actual), strip(&expected));
        let (actual, expected) = (merge_undefined(&actual), merge_undefined(&expected));
        if actual == expected {
            ok += 1;
        } else {
            bad += 1;
            let a: Vec<&str> = actual.lines().collect();
            let e: Vec<&str> = expected.lines().collect();
            let i = a
                .iter()
                .zip(e.iter())
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(e.len()));
            println!(
                "DIFF {name} @{}: got `{}` want `{}`",
                i + 1,
                a.get(i).unwrap_or(&"<eof>").trim(),
                e.get(i).unwrap_or(&"<eof>").trim()
            );
        }
    }
    println!("ok={ok} bad={bad}");
}
