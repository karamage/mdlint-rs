#!/bin/sh
# 使い方: tools/tokdiff.sh <fixture 名> [行数]
# Rust 実装と golden の token 木の差分を表示する（先に examples をビルドしておく）。
set -eu
f="tests/fixtures/markdownlint/$1"
got=$(mktemp)
trap 'rm -f "$got"' EXIT
./target/debug/examples/dump_tokens "$f" > "$got" 2>&1
diff "$got" "tests/golden/tokens/$1.txt" | grep -v '^[<>] *lineEnding ' | head -"${2:-14}" || true
