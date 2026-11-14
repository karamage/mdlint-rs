// 任意の Markdown ファイルの micromark token 木を表示する（デバッグ用）。
// 使い方: node tools/oracle/tokens.mjs <upstream markdownlint dir> <file.md>
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
const [ upstream, file ] = process.argv.slice(2).map((p) => path.resolve(p));
const { parse } = await import(pathToFileURL(path.join(upstream, "lib/micromark-parse.mjs")).href);
const dump = (tokens, depth) => {
  for (const t of tokens) {
    console.log(`${"  ".repeat(depth)}${t.type} ${t.startLine}:${t.startColumn}-${t.endLine}:${t.endColumn}`);
    dump(t.children, depth + 1);
  }
};
dump(parse(fs.readFileSync(file, "utf8").replace(/\r\n?/g, "\n")), 0);
