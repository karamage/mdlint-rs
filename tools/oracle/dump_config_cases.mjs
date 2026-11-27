// 設定・オプション付きのケース（tests/fixtures/config_cases.json）に対して
// 上流 markdownlint を実行し、golden（tests/golden/config_cases.json）を生成する。
// 使い方: node tools/oracle/dump_config_cases.mjs <upstream markdownlint dir> <cases json> <golden json>
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [ upstream, casesPath, outPath ] = process.argv.slice(2).map((p) => path.resolve(p));
const imp = (p) => import(pathToFileURL(path.join(upstream, p)).href);
const { lint } = await imp("lib/exports-sync.mjs");
const { applyFixes } = await imp("lib/exports.mjs");

const cases = JSON.parse(fs.readFileSync(casesPath, "utf8"));
const results = {};

for (const c of cases) {
  const strings = {};
  if (c.files) {
    for (const file of c.files) {
      strings[file] = fs.readFileSync(path.resolve(file), "utf8");
    }
  }
  if (c.strings) {
    Object.assign(strings, c.strings);
  }
  const opts = { strings };
  const o = c.options || {};
  if (o.config !== undefined) opts.config = o.config;
  if (o.noInlineConfig !== undefined) opts.noInlineConfig = o.noInlineConfig;
  if (o.frontMatter === null) opts.frontMatter = null;
  if (o.frontMatterRegex !== undefined) opts.frontMatter = new RegExp(o.frontMatterRegex);

  const linted = lint(opts);
  const caseOut = {};
  for (const [key, content] of Object.entries(strings)) {
    const errors = linted[key].map((e) => ({ ...e, "ruleInformation": undefined }));
    const fixed = applyFixes(content, linted[key]);
    caseOut[key] = { errors, fixed };
  }
  results[c.name] = caseOut;
}

fs.mkdirSync(path.dirname(outPath), { "recursive": true });
fs.writeFileSync(outPath, JSON.stringify(results, null, 1) + "\n");
console.log(`dumped ${cases.length} config cases`);
