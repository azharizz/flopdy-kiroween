#!/bin/sh
# PostFileSave hook: tests, Reader page sizes, and the real Used / budget table.
# A save of reader/reader.wasm alone (build output of scripts/build-reader.sh) skips the
# slow bench: pass the saved file as $1, or the script looks at what git says changed.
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
# reader/open.html and reader/reader.wasm have no limit: they are report lines
echo "reader/open.html: $(wc -c < reader/open.html | tr -d ' ') bytes (report only)"
echo "reader/reader.wasm: $(wc -c < reader/reader.wasm | tr -d ' ') bytes (report only)"

saved="$1"
if [ -z "$saved" ]; then
  changed=$(git status --porcelain | awk '{print $2}')
  [ "$changed" = "reader/reader.wasm" ] && saved="reader/reader.wasm"
fi
case "$saved" in
  *reader.wasm)
    echo "Bench skipped: only reader/reader.wasm changed."
    exit 0
    ;;
esac

if [ -d ../data/extracted ]; then
  timeout 900 cargo run -q -p flopdy --release -- bench ../data/extracted target/budget-check
else
  echo "Bench skipped: ../data/extracted not found."
fi
