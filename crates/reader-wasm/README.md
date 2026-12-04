# reader-wasm

WASM build of the flopdy context-mixing decoder. It is **not** part of the
baseline Pack; this crate only measures what the decoder would cost on a Disk.

Exports: `alloc(len)`, `dealloc(ptr, len)`, `decode(ptr, len, out_len)`.
`decode` returns null on a codec error and stores the code in `out_len`
(1 bad magic, 2 truncated, 3 too large, 4 checksum). It never traps.

Build and measure the size:

```sh
cargo build -p reader-wasm --target wasm32-unknown-unknown --release
wc -c target/wasm32-unknown-unknown/release/reader_wasm.wasm
```

Host tests: `cargo test -p reader-wasm`.
