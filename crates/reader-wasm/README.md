# reader-wasm

WASM build of the flopdy decoders: the context-mixing text codec and the
bitmap codec. It travels inside `OPEN.HTM` on Carried-reader Disks (`2b`) as
`reader/reader.wasm`, which is committed so that `cargo build` needs no WASM
toolchain.

Exports: `alloc(len)`, `dealloc(ptr, len)`, `decode(ptr, len, out_len)` and
`decode_bitmaps(ptr, len, out_len)`. Both decoders return null on an error and
store the code in `out_len` (1 bad magic, 2 truncated, 3 too large,
4 checksum, 5 bad bitmap stream). They never trap. `decode_bitmaps` returns
`u32 LE n`, `n + 1` offsets (`u32 LE`) and `n` 1-bit BMP files.

Rebuild `reader/reader.wasm` after any change to `crates/codec` or this crate
(needs `wasm-opt` from binaryen and the `wasm32-unknown-unknown` target):

```sh
sh scripts/build-reader.sh
```

The test `cargo test -p flopdy reader_wasm_in_node` fails when the committed
file is older than the Codec. Host tests: `cargo test -p reader-wasm`.
