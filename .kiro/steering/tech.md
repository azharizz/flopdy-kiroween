---
inclusion: always
---
# Tech

Rust Cargo workspace (resolver 2, edition 2021), root `Cargo.toml`. Three crates:

| Crate | Package | What |
|---|---|---|
| `crates/codec` | `flopdy-codec` | Context-mixing text codec, `std` only, integer math, builds for `wasm32-unknown-unknown`. Examples `cm`, `enc`. |
| `crates/flopdy` | `flopdy` (binary) | Pipeline and CLI: `ingest`, `img`, `pack`, `fat`, `formula_cache`, `bench`. |
| `crates/reader-wasm` | `reader-wasm` | `cdylib` + `rlib`: `extern "C"` `alloc` / `dealloc` / `decode` over the codec. No `wasm-bindgen`. |

Key dependencies: `fatfs` (features `["std"]` only: no `chrono`, no `alloc`, so no long-name
entries), `zopfli`, `base64`, `image` (jpeg, png), `ravif`, `scraper`, `roxmltree`, `sha2`,
`rayon`, `thiserror`; tests use `proptest` and `tempfile`. CLI parsing is plain `std::env::args`.

## Build and test

```sh
cargo build --workspace
cargo test --workspace                       # all tests
cargo test -p flopdy <filter>                # one module: fat, ingest, img, pack, bench, formula_cache
cargo test -p flopdy --release -- --ignored  # real-data tests, need ../data/extracted
cargo build -p reader-wasm --target wasm32-unknown-unknown --release
wc -c target/wasm32-unknown-unknown/release/reader_wasm.wasm
cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1
```

- `/tmp` on this Mac is nearly full: run tests with `TMPDIR=$PWD/target/tmp` (create it first).
- Memory is tight: run targeted tests while working, the full suite before a commit.
- Property tests carry `// Feature: <spec>, Property N: <title>`; keep `proptest-regressions/` files committed.
- Everything is deterministic (no clock, ordered output): two bench runs must give identical images.
- Commits: one per task, no push, no co-author or AI lines.
