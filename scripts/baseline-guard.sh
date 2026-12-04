#!/bin/sh
# Baseline guard: the four baseline images must keep the Iteration 1 SHA-1 values
# (docs/BENCHMARKS.md, Iteration 1, after f663d46). Run after any change to
# ingest, img, pack, bench or the codec.
cd "$(dirname "$0")/.." || exit 1
mkdir -p target/tmp
export TMPDIR="$PWD/target/tmp"
export RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-2}"
out=../data/out-guard

if [ ! -d ../data/extracted ]; then
  echo "baseline guard: ../data/extracted not found" >&2
  exit 1
fi

cargo run -q -p flopdy --release -- bench ../data/extracted "$out" baseline >/dev/null || exit 1

expected="72e80ca3af32377f7ee40a1e9c9c13595ebaaec3  maths-r00.img
ac082655ab74b6bcdb6db04de92dccf36d9e94a9  maths-r10.img
7f150de62af055c177ef8178cda9ac973a5621b1  science-r00.img
c34c0919161c71c7794a330101a0a2ba3e9d10ae  science-r10.img"

actual=$(cd "$out" && shasum maths-r00.img maths-r10.img science-r00.img science-r10.img)
if [ "$actual" = "$expected" ]; then
  echo "baseline guard: 4 images identical to Iteration 1"
else
  echo "baseline guard: IMAGES CHANGED" >&2
  echo "$actual" >&2
  exit 1
fi
