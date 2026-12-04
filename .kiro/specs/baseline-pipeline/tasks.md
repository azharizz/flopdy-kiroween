# Implementation Plan: baseline-pipeline

Run the tasks in order. Tests come first inside each task. Each task has a `Verify:` command that must pass before the task is ticked and committed. Paths are relative to the repository root `flopdy-kiroween/`. The extracted books are in `../data/extracted`.

Notes where the spec was unclear (chosen closest to `docs/RESEARCH.md`):

- Tests that need real data are `#[ignore]` and run with `-- --ignored`.
- `fsck.fat` is not installed on this Mac. Requirement 3.11 is checked by an independent read-back with a second FAT reader (`fatfs` read path plus a boot-sector check). A real `fsck.fat -n` run stays PENDING HUMAN (needs `dosfstools`, Linux or Docker). Same for OS mounting (3.12) and browser checks (11.4 to 11.8).
- The Formula cache file starts empty (Assumption 3 of requirements.md).

## Tasks

- [x] 1. Workspace scaffold
  - Create root `Cargo.toml` (workspace, three members, `[profile.test] opt-level = 3`, `[profile.release]` settings), `crates/codec`, `crates/flopdy`, `crates/reader-wasm` with empty libs/bin, and the `flopdy` path dependency on `flopdy-codec`.
  - _Requirements: 1.1, 1.2, 1.4_
  - Verify: `cargo build --workspace && cargo test --workspace`

- [ ] 2. Context-mixing codec
  - [ ] 2.1 Tests first: property tests 1 to 3 (round trip incl. empty, determinism, no panic on garbage and prefixes) in `crates/codec/tests/`.
    - _Requirements: 2.3, 2.4, 2.5, 2.6_
  - [ ] 2.2 Implement `encode`/`decode`, `CodecError`, stream format `FCM1` + varint length + payload + CRC-32; integer-only model (orders 1-4, 6, word, mixer, APM).
    - _Requirements: 2.1, 2.2, 2.9_
  - [ ] 2.3 Examples `cm` and `enc`.
    - _Requirements: 2.7, 2.8_
  - Verify: `cargo test -p flopdy-codec && cargo run -p flopdy-codec --release --example cm -- ../data/extracted/Gr6_NaturalSciences_Learner_Eng/OPS/xhtml/ll.xhtml || cargo run -p flopdy-codec --release --example cm -- README.md`

- [ ] 3. Fat_Writer
  - [ ] 3.1 Tests first: empty image (2847/0), `A.TXT` 513 B + `I/0` 1 B = 4 clusters, 2848-cluster file error, size 1,474,560, boot-sector geometry and label, property 4, 5, 6 (model equals `fatfs`).
    - _Requirements: 3.1 to 3.10, 3.13_
  - [ ] 3.2 Implement `fat.rs` (`DiskFiles`, `clusters_needed`, `write_image`, `read_back`, `DiskStats`, `FatError`).
  - Verify: `cargo test -p flopdy fat`

- [ ] 4. Formula cache parser and printer
  - [ ] 4.1 Tests first: property 10 and 11, plus example errors with line numbers.
    - _Requirements: 6.5, 6.6, 6.7_
  - [ ] 4.2 Implement `formula_cache.rs`; create `formulas/gr10-maths.tsv` (empty) and `formulas/README.md`; test that the committed file parses.
    - _Requirements: 6.1 to 6.4_
  - Verify: `cargo test -p flopdy formula_cache`

- [ ] 5. Ingester
  - [ ] 5.1 Tests first: fixture ePub tree in `crates/flopdy/tests/fixtures/`; spine order, skipped items, h1/h2 split, markers, counts, classification (property 7), determinism, missing book, missing picture.
    - _Requirements: 4.1 to 4.9_
  - [ ] 5.2 Implement `ingest.rs` with `scraper` and `roxmltree`.
  - [ ] 5.3 Ignored real-data test over the four books (non-zero Sections, no error).
  - Verify: `cargo test -p flopdy ingest && cargo test -p flopdy ingest -- --ignored`

- [ ] 6. Image_Encoder
  - [ ] 6.1 Tests first: property 8 (`target_size`), property 9 (greyscale PNG, cache hit), AVIF `ftyp` check, undecodable file error.
    - _Requirements: 5.1 to 5.7_
  - [ ] 6.2 Implement `img.rs` (`image`, `ravif`, SHA-256 cache, `rayon` ordered encode).
  - Verify: `cargo test -p flopdy img`

- [ ] 7. Built-in reader template
  - [ ] 7.1 Tests first: size ≤ 51,200, no `http://`/`https://`, placeholder once.
    - _Requirements: 11.1, 11.2_
  - [ ] 7.2 Write `reader/builtin.html` (section list, `DecompressionStream`, picture markers, error message per Section).
    - _Requirements: 11.3 to 11.8_
  - [ ] 7.3 Run the reader JS in Node against a sample payload if `node` exists (decode check).
  - Verify: `cargo test -p flopdy reader_template`

- [ ] 8. Packer
  - [ ] 8.1 Tests first: properties 12 to 16 with a `PictureSource` test double; unknown pipeline; formula file not read.
    - _Requirements: 7.1 to 7.19, 8.1 to 8.4_
  - [ ] 8.2 Implement `pack.rs` (`baseline`, zopfli, base64, JSON data, `render`, stats, cluster model re-check).
  - Verify: `cargo test -p flopdy pack`

- [ ] 9. Bench command
  - [ ] 9.1 Tests first: property 17, CLI errors (usage exit 2, unknown pipeline, missing dir).
    - _Requirements: 9.4 to 9.9_
  - [ ] 9.2 Implement `bench.rs` and `main.rs`.
    - _Requirements: 9.1 to 9.3, 9.6, 9.10, 9.11_
  - Verify: `cargo test -p flopdy bench`

- [ ] 10. WASM decoder skeleton
  - [ ] 10.1 Tests first: host test of `decode_slice` on garbage and valid data.
    - _Requirements: 10.1, 10.4_
  - [ ] 10.2 Implement `crates/reader-wasm` exports, README with the size command.
    - _Requirements: 10.2, 10.3, 10.5_
  - Verify: `cargo test -p reader-wasm && cargo build -p reader-wasm --target wasm32-unknown-unknown --release && wc -c target/wasm32-unknown-unknown/release/reader_wasm.wasm`

- [ ] 11. Run the benchmark and write `docs/BENCHMARKS.md`
  - Run `cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1` twice (compare image hashes), check each image with the read-back checker, write the document.
  - _Requirements: 9.1, 9.11, 12.1 to 12.7_
  - Verify: `cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1 && shasum ../data/out-it1/*.img`

- [ ] 12. Final check
  - Verify: `cargo build --workspace && cargo test --workspace`
