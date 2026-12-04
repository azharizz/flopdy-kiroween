#!/bin/sh
# PostFileSave hook: tests, Reader page budget, and the real Used / budget table.
cd "$(dirname "$0")/.." || exit 1
mkdir -p target/tmp
export TMPDIR="$PWD/target/tmp"

cargo test -q -p flopdy || exit 1

echo "Disk budget: 2,847 clusters (whole disk), 2,562 with the 10% Reserve held back."

size=$(wc -c < reader/builtin.html | tr -d ' ')
echo "reader/builtin.html: $size bytes of 51200"
if [ "$size" -gt 51200 ]; then
  echo "Reader page is over its 51200-byte budget." >&2
  exit 1
fi

if [ -d ../data/extracted ]; then
  cargo run -q -p flopdy --release -- bench ../data/extracted target/budget-check
else
  echo "Bench skipped: ../data/extracted not found."
fi
