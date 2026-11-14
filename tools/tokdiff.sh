#!/bin/sh
# 使い方: tools/tokdiff.sh <fixture 名> [行数]  — Rust 実装と golden の token 木の差分を表示する。
f="tests/fixtures/markdownlint/$1"
./target/debug/examples/dump_tokens "$f" > /tmp/claude-501/tok.got 2>&1
diff /tmp/claude-501/tok.got "tests/golden/tokens/$1.txt" | grep -v '^[<>] *lineEnding ' | head -"${2:-14}"
