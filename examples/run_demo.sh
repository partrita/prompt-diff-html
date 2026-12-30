#!/usr/bin/env bash
# Run prompt-diff-html on the bundled system prompt pair (system_v1.md -> system_v2.md)
# and regenerate the committed example outputs (diff.html, diff.md, diff.json, diff.txt).
# Used by CI to dogfood the CLI: after running, `git diff --exit-code -- examples/` must be clean.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="${PROMPT_DIFF_DEMO_OUT:-$ROOT/examples}"

if [ -n "${PROMPT_DIFF_HTML_BIN:-}" ]; then
  BIN="$PROMPT_DIFF_HTML_BIN"
elif [ -x "$ROOT/target/x86_64-unknown-linux-musl/release/prompt-diff-html" ]; then
  BIN="$ROOT/target/x86_64-unknown-linux-musl/release/prompt-diff-html"
elif [ -x "$ROOT/target/release/prompt-diff-html" ]; then
  BIN="$ROOT/target/release/prompt-diff-html"
elif command -v prompt-diff-html >/dev/null 2>&1; then
  BIN="prompt-diff-html"
else
  echo "::error::prompt-diff-html binary not found - build it with: cargo build --release" >&2
  exit 1
fi

# Outputs embed the file paths exactly as passed on the command line, so run from the repo root
# with repo-relative arguments to keep the committed examples reproducible.
cd "$ROOT"

run() {
  $BIN "$@"
}

expect_exit() {
  local expected="$1"
  shift
  local status=0
  run "$@" >/dev/null 2>&1 || status=$?
  if [ "$status" -ne "$expected" ]; then
    echo "::error::expected exit $expected from '$*' but got $status" >&2
    exit 1
  fi
}

# 1) the four report formats
expect_exit 0 diff examples/system_v1.md examples/system_v2.md --format html --output "$OUT_DIR/diff.html"
expect_exit 0 diff examples/system_v1.md examples/system_v2.md --format markdown --output "$OUT_DIR/diff.md"
expect_exit 0 diff examples/system_v1.md examples/system_v2.md --format json --output "$OUT_DIR/diff.json"
expect_exit 0 diff examples/system_v1.md examples/system_v2.md --format text --output "$OUT_DIR/diff.txt"

# 2) growth gate: the demo prompt grows well over 10%, so exit 1; a generous limit passes
expect_exit 1 diff examples/system_v1.md examples/system_v2.md --fail-on-growth-pct 10 --format text
expect_exit 0 diff examples/system_v1.md examples/system_v2.md --fail-on-growth-pct 500 --format text

# 3) token estimates (stdout only — not committed)
expect_exit 0 tokens examples/system_v1.md examples/system_v2.md --format text
expect_exit 0 tokens examples/system_v1.md examples/system_v2.md --format json

# 4) error paths are exit 2
expect_exit 2 diff examples/system_v1.md examples/does-not-exist.md
expect_exit 2 diff examples/system_v1.md
expect_exit 2 tokens examples/system_v1.md --format yaml
expect_exit 0 version

echo "examples regenerated: diff.html diff.md diff.json diff.txt"
