// 上流 markdownlint を実行して golden（lint 結果・fix 後本文・micromark token 木）を生成する。
// 使い方: node tools/oracle/dump.mjs <upstream markdownlint dir> <fixtures dir> <golden dir>
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [ upstream, fixturesDir, goldenDir ] = process.argv.slice(2).map((p) => path.resolve(p));
const imp = (p) => import(pathToFileURL(path.join(upstream, p)).href);
const { lint } = await imp("lib/exports-sync.mjs");
const { applyFixes } = await imp("lib/exports.mjs");
const { parse } = await imp("lib/micromark-parse.mjs");
const helpers = (await imp("helpers/helpers.cjs")).default;

const dumpTokens = (tokens, depth, out) => {
  for (const t of tokens) {
    out.push(`${"  ".repeat(depth)}${t.type} ${t.startLine}:${t.startColumn}-${t.endLine}:${t.endColumn}`);
    dumpTokens(t.children, depth + 1, out);
  }
};

fs.mkdirSync(path.join(goldenDir, "lint"), { "recursive": true });
fs.mkdirSync(path.join(goldenDir, "tokens"), { "recursive": true });
const files = fs.readdirSync(fixturesDir).filter((f) => f.endsWith(".md")).sort();
for (const file of files) {
  const content = fs.readFileSync(path.join(fixturesDir, file), "utf8");
  const results = lint({ "strings": { [file]: content } });
  const errors = results[file].map((e) => ({ ...e, "ruleInformation": undefined }));
  const fixed = applyFixes(content, results[file]);
  fs.writeFileSync(
    path.join(goldenDir, "lint", `${file}.json`),
    JSON.stringify({ errors, fixed }, null, 1) + "\n"
  );
  // lintContent と同じ前処理（BOM 除去・改行正規化・front matter 除去）
  const normalized = content.replace(/^﻿/, "").split(helpers.newLineRe).join("\n");
  const m = helpers.frontMatterRe.exec(normalized);
  const body = (m && !m.index) ? normalized.slice(m[0].length) : normalized;
  const out = [];
  dumpTokens(parse(body), 0, out);
  fs.writeFileSync(path.join(goldenDir, "tokens", `${file}.txt`), out.join("\n") + "\n");
}
console.log(`dumped ${files.length} files`);
