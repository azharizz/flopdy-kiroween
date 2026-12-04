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

## Fast runs

1. Write all the code of a task first, then build and test once. No edit-build-test loops.
2. Use the smallest test that proves the point: a cargo test filter, or one pipeline on one disk,
   until the task's Verify. Run the whole suite only before a commit.
3. Put a time limit on every long command (`timeout 600 ...`); real-data runs use
   `RAYON_NUM_THREADS=2`. Never re-run a slow step to change its output: save the output to
   `target/tmp` and read that.
4. Reuse built artifacts and caches (`../data/cache`, saved Text_Streams in `target/tmp`) instead
   of rebuilding them.
