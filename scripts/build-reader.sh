#!/bin/sh
# Rebuild the WASM decoder that travels on Carried-reader Disks (2b).
# Run after any change to crates/codec or crates/reader-wasm. The result,
# reader/reader.wasm, is committed so `cargo build` needs no WASM toolchain.
set -e
cd "$(dirname "$0")/.."
cargo build -q -p reader-wasm --target wasm32-unknown-unknown --release
wasm-opt -Oz --strip-debug --strip-producers \
  target/wasm32-unknown-unknown/release/reader_wasm.wasm -o reader/reader.wasm
wc -c reader/reader.wasm
