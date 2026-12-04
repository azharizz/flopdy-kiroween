#!/bin/sh
# PreToolUse hook: the tool call arrives as JSON on stdin. Only `git commit` is gated.
# Exit 2 blocks the call; the reason goes to stderr for the agent to read.
input=$(cat)
case "$input" in *"git commit"*) ;; *) exit 0 ;; esac
cd "$(dirname "$0")/.." || exit 1
mkdir -p target/tmp
export TMPDIR="$PWD/target/tmp"
if ! cargo test -q --workspace >&2; then
  echo "Commit blocked: cargo test --workspace failed. Fix it, then commit." >&2
  exit 2
fi
