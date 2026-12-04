# Implementation Plan: self-opening-disk

Run the tasks in order. Tests come first inside each task. Each task has a `Verify:` command that must pass before the task is ticked and committed. One commit per task, no push, no co-author or AI lines. Paths are relative to the repository root `flopdy-kiroween/`. The extracted books are in `../data/extracted`.

Setup for every command: `mkdir -p target/tmp` once, then prefix cargo test commands with `TMPDIR=$PWD/target/tmp` (the system `/tmp` is nearly full). Run targeted tests while working and the whole suite before a commit that ends a task group.

Notes where the spec was unclear (chosen closest to `docs/RESEARCH.md` §6.2, §6.5, §6.9; the reasons are in `design.md`, Decisions and Alternatives):

- Pipeline names are `baseline`, `2a`, `2b`, `2c`; `baseline` is the default; `1` is not a name.
- Tests that need real data are `#[ignore]` and run with `-- --ignored`.
- Anything a person must check (browser open of `OPEN.HTM` for `2a` and `2b`, the page of `flopdy read`, `fsck.fat -n`, OS mount, the by-eye checks) is marked PENDING HUMAN in `docs/BENCHMARKS.md` and is never written as passed.
- Do not touch `.kiro/agents/flopdy-builder.json` or its `.bak`, `reader/builtin.html`, `fat.rs`, `formula_cache.rs` or the `baseline` function, and never edit `requirements.md` after approval (changes go to `design.md`, "Implementation notes").
- The baseline images must stay byte-identical (SHA-1 in `docs/BENCHMARKS.md`, Iteration 1). Check this after every task that touches `ingest.rs`, `img.rs`, `pack.rs`, `bench.rs` or the codec.

## Tasks

- [ ] 1. Bitmap codec in the codec crate
  - [ ] 1.1 Tests first in `crates/codec/tests/bitmap_props.rs`: Property 7 (round trip incl. empty list, determinism, prefixes and garbage never panic, size bounds respected, `to_bmp` length and rows), plus an example test that a repeated shape costs less the second time.
    - `// Feature: self-opening-disk, Property 7: Bitmap_Stream round trip and rejection`
    - _Requirements: 11.3, 11.4, 11.5, 11.7_
  - [ ] 1.2 Implement `crates/codec/src/bitmap.rs` (`Bitmap`, `encode`, `decode`, `to_bmp`, `decode_to_bmp_table`) and export it from `lib.rs`. Integer math only; reuse the arithmetic coder of the Codec, no new dependency.
    - _Requirements: 11.3 to 11.5, 7.6_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy-codec bitmap`

- [ ] 2. Latex_Check and shared corpus
  - [ ] 2.1 Tests first: create `crates/flopdy/tests/fixtures/latex_cases.tsv` (columns `ok` or `bad`, TAB, LaTeX; at least one case per command of the subset, the rejected cases of design.md, and 20 lines taken from the cache). In `crates/codec/tests/latex_props.rs`: Property 9 (generator of accepted strings is accepted; mutated and random bytes never panic; nesting 9 is rejected; error carries a position), the corpus test, and a test that all 250 lines of `formulas/gr10-maths.tsv` are accepted (list the rejected ones if any and stop to decide).
    - `// Feature: self-opening-disk, Property 9: Latex_Check and Math_Renderer agree`
    - _Requirements: 10.4, 10.5, 10.7_
  - [ ] 2.2 Implement `crates/codec/src/latex.rs` (`check`, `LatexError`), bytes only, depth limit 8.
    - _Requirements: 10.4, 10.5_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy-codec latex`

- [ ] 3. Container, Text_Stream and page assembly (pure functions)
  - [ ] 3.1 Tests first: Properties 1 to 5 in `container.rs` and `page.rs` (escape round trip with the reference `unescape`; parser-safety of the escaped text; key minimum and escaped length formula; Container round trip and rejection; Text_Stream keeps the words, reserved bytes, dense ids), the escape-table examples, the all-256-bytes payload, the template checks (ASCII, placeholders once, Carried_Block removal leaves no `WebAssembly`).
    - `// Feature: self-opening-disk, Property 1: Escape round trip` (and 2, 3, 4, 5 likewise)
    - _Requirements: 3.3 to 3.6, 4.1 to 4.6, 5.1 to 5.10_
  - [ ] 3.2 Implement `crates/flopdy/src/container.rs` (`Parts`, `build`, `parse`, `build_text_stream`, `split_text_stream`, `strip_refs`) and `crates/flopdy/src/page.rs` (`escape_key`, `escape`, `unescape`, `CP1252`, `build_page`). Add the modules to `main.rs`.
    - _Requirements: 3.3 to 3.6, 4.1 to 4.6, 5.1 to 5.10_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy container && TMPDIR=$PWD/target/tmp cargo test -p flopdy page`

- [ ] 4. Fine_Split in the Ingester
  - [ ] 4.1 Tests first: fixture chapters (three sub-sections with text between, one sub-section, none, no chapter div, a `h3` title, a picture in intro text); Property 6; `Chapter` output equal to the current output on the whole fixture tree.
    - `// Feature: self-opening-disk, Property 6: Fine_Split loses nothing`
    - _Requirements: 2.1 to 2.8_
  - [ ] 4.2 Implement `Granularity` and `ingest_with` in `ingest.rs`; `ingest` calls it with `Chapter`. Update the module comment (rules 2 and the title rule).
    - _Requirements: 2.1 to 2.8_
  - [ ] 4.3 Ignored real-data test: Fine_Section counts for both Disks (print them), joined text equals chapter text for every chapter.
    - _Requirements: 2.7, 2.9_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy ingest && TMPDIR=$PWD/target/tmp cargo test -p flopdy --release ingest -- --ignored`

- [ ] 5. Bilevel bitmaps and 1-bit PNG
  - [ ] 5.1 Tests first: Property 8 (random grey and alpha images, trim, full height, threshold 140, `png1` decodes to the same pixels), blank picture gives one column, `png1` chunk layout.
    - `// Feature: self-opening-disk, Property 8: Bilevel conversion`
    - _Requirements: 11.1, 11.2, 11.6_
  - [ ] 5.2 Implement `img::bilevel(src) -> Result<Bitmap, ImgError>` and `img::png1(&Bitmap) -> Vec<u8>` (add the `png` crate as a direct dependency of `flopdy`, same version as in `Cargo.lock`; zopfli for the IDAT). Formula bitmaps are not cached on disk (they are cheap).
    - _Requirements: 11.1, 11.2, 11.6_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy img`

- [ ] 6. Open_Template and Node tests
  - [ ] 6.1 Tests first: `crates/flopdy/tests/open_template.rs` (size at most 51,200, no `http://` or `https://`, `@KEY@` and `@PAYLOAD@` once, marker pairs, ASCII) and `crates/flopdy/tests/open_check.js` (cp1252 table equals `TextDecoder("windows-1252")` for 256 bytes; `openPayload` on a built page; `parseContainer`; `sections`; `mathml` over `latex_cases.tsv` and the cache with the same verdicts as Rust; well-formed output; `2a` decode with `DecompressionStream`). Node tests are skipped with a note when `node` is missing.
    - _Requirements: 6.1, 6.2, 6.3, 10.6, 10.7, 5.6_
  - [ ] 6.2 Write `reader/open.html`: styles, nav, `openPayload`, `parseContainer`, `decodeText`, `formulaPics`, `sections`, `show` (text nodes only, `data:` URLs, MathML for `x`/`X`), error messages, Carried_Block (WASM start, Codec text, `decode_bitmaps` table), Math_Block. Export functions under `typeof module !== "undefined"`.
    - _Requirements: 6.1 to 6.10, 8.4, 10.6_
  - [ ] 6.3 Example `crates/codec/examples/mathcheck.rs`: reads the cache, runs `latex::check`, takes the Math_Block text from `include_str!("../../../reader/open.html")`, writes one HTML page with number, LaTeX, verdict and rendering per line.
    - _Requirements: 10.8_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy open_template && node crates/flopdy/tests/open_check.js && cargo run -p flopdy-codec --release --example mathcheck -- formulas/gr10-maths.tsv target/tmp/math.html && wc -c reader/open.html target/tmp/math.html`
  - PENDING HUMAN: look at `target/tmp/math.html` and check the 250 readings by eye.

- [ ] 7. Decoder_Wasm
  - [ ] 7.1 Tests first: host tests in `crates/reader-wasm` for `decode_bitmaps_slice` and the C ABI (garbage, prefixes, valid data, error code 5); `crates/flopdy/tests/wasm_check.js` plus the Rust test `reader_wasm_in_node` (encode a text and a bitmap list with the current Codec, decode with `reader/reader.wasm` in Node, compare).
    - _Requirements: 8.5, 8.6, 8.7_
  - [ ] 7.2 Add `decode_bitmaps` to `crates/reader-wasm/src/lib.rs`. Write `scripts/build-reader.sh` (design.md), run it, commit `reader/reader.wasm`. Update `crates/reader-wasm/README.md` with the command.
    - _Requirements: 8.1 to 8.3, 8.5_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p reader-wasm && sh scripts/build-reader.sh && TMPDIR=$PWD/target/tmp cargo test -p flopdy reader_wasm_in_node`
  - Record the raw size and, after task 8, the carried size (deflate-raw) for `docs/BENCHMARKS.md`.

- [ ] 8. Packer: pipelines 2a, 2b, 2c
  - [ ] 8.1 Tests first (test double for `PictureSource`, small cache map): Property 10 (Prefix_Search with a size function that is non-monotone by a few bytes; one root file; clusters equal `ceil(len/512)` and `fat::write_image`; 285 free clusters at 10%), Property 11 (determinism per Pipeline), Property 12 (reference decoder returns the Section texts byte for byte for `2a`, `2b`, `2c`), Property 14 (text or picture decision, distinct counting), examples: unknown stem stays a picture, empty LaTeX stays a picture, rejected LaTeX stays a picture, a Section with a reserved byte, `2a` page has no `WebAssembly` and `2b` page has it, `2c` root is `DATA.FLP`, `NothingFits`, unknown Pipeline lists four names, baseline output unchanged (hash of a fixed fake Pack equals the value from before the change).
    - `// Feature: self-opening-disk, Property 10: Prefix_Search result` (and 11, 12, 14 likewise)
    - _Requirements: 1.1 to 1.5, 3.1 to 3.9, 4.7, 10.1 to 10.3, 10.9, 12.1 to 12.8, 6.3, 6.4_
  - [ ] 8.2 Implement `Assets`, `PIPELINES`, `single_file`, the memoised `fits`, the Prefix_Search and the stats in `pack.rs`; `run` takes `&Assets`; update the callers and the baseline tests mechanically; the baseline function body is not changed.
    - _Requirements: 1.1 to 1.5, 3.1 to 3.9, 12.1 to 12.8_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy pack`

- [ ] 9. `flopdy read`
  - [ ] 9.1 Tests first: `read` of a `2c` file from a small Pack gives a page whose decoded Text_Stream equals the Packer's (Property 12); usage exit 2; a missing file, a bad Container and a damaged Codec stream exit 1 and name the file; the page has no `WebAssembly`; default output path is in the temp dir.
    - _Requirements: 9.2 to 9.7_
  - [ ] 9.2 Implement `crates/flopdy/src/read.rs` and the `read` branch in `main.rs`.
    - _Requirements: 9.1 to 9.7_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy read`
  - PENDING HUMAN: open the written page in a browser.

- [ ] 10. Bench for the new Pipelines
  - [ ] 10.1 Tests first: Property 15 (V2 cells and the sum Reader + Text + Figures + Formulas = file length; baseline table text unchanged), CLI: `1` exits 2 and lists `baseline, 2a, 2b, 2c`, missing arguments, missing dir; note-line format.
    - `// Feature: self-opening-disk, Property 15: Bench cells and baseline stability`
    - _Requirements: 1.2, 1.3, 1.7, 13.1 to 13.6_
  - [ ] 10.2 Implement `Bench_Table_V2` in `bench.rs`: `formulas_text`, `COLUMNS_V2`, notes with key, overhead, distinct LaTeX, Codec and zopfli sizes; embed `formulas/gr10-maths.tsv` and `reader/open.html` with `include_str!` and `reader/reader.wasm` with `include_bytes!`; call `ingest_with(.., Fine)` for `2a`, `2b`, `2c` and `Chapter` for `baseline`; update the real-image read-back test for one root file.
    - _Requirements: 13.1 to 13.6, 1.1_
  - [ ] 10.3 Ignored real-data tests: baseline hashes equal the four Iteration 1 SHA-1 values; each new Pipeline's four images read back with `fatfs` (one root file, 1,474,560 bytes, boot signature, used clusters equal the model and within budget).
    - _Requirements: 1.4, 3.1, 3.2, 12.6_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy bench && TMPDIR=$PWD/target/tmp cargo test -p flopdy --release bench -- --ignored`

- [ ] 11. Codec against gzip on real text
  - [ ] 11.1 Test first: ignored Property 13 (ratio at most 0.75 on the 10% Pack text of `2b` for both Disks); the bench note prints the numbers.
    - `// Feature: self-opening-disk, Property 13: Codec against gzip on real text`
    - _Requirements: 7.3, 7.4_
  - [ ] 11.2 Run it. If the ratio is above 0.75, extend the Codec model (more contexts, long-repeat matcher, word pair) until it passes, change the magic to `FCM2`, keep Iteration 1 Properties 1 to 3 green, rebuild `reader/reader.wasm` with `scripts/build-reader.sh`, and write what was added in `design.md`, "Implementation notes". If it passes, change nothing and record the ratio.
    - _Requirements: 7.2, 7.3, 7.5, 7.6_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy-codec && TMPDIR=$PWD/target/tmp cargo test -p flopdy --release codec_vs_gzip -- --ignored && TMPDIR=$PWD/target/tmp cargo test -p flopdy reader_wasm_in_node`

- [ ] 12. Formula cache README and Kiro log
  - Update `formulas/README.md` (names are file stems; read by `2a`, `2b`, `2c`, not by the baseline; the Latex_Subset and how to add a reading; the review step for new lines). Add to `docs/KIRO_LOG.md` one line per finished task group (tasks 1 to 11) with the commit hashes.
  - _Requirements: 10.10, 15.1_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy formula_cache && git diff --stat -- formulas/README.md docs/KIRO_LOG.md`

- [ ] 13. Run the benchmark and write `docs/BENCHMARKS.md`
  - Run, in this order, and keep each output:
    - `cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1 baseline` and compare the four SHA-1 values with Iteration 1 (must be identical).
    - `cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it2a 2a`, then `.../out-it2b 2b`, then `.../out-it2c 2c`.
    - Each of the three again into a second folder (`out-it2a-again` and so on); compare `shasum` of the images and the printed tables (must be identical).
  - Append `## Iteration 2: self-opening disk` to `docs/BENCHMARKS.md` (never edit the Iteration 1 section): one Bench_Table_V2 per Pipeline (4 rows each), commands, date, commit, Cluster_Budgets, first Section not fitted, Fine_Section counts, sizes in bytes (template, page code, Decoder_Wasm raw and carried, escape overhead), Codec against zopfli ratios, cost per unread Formula (bitmap stream, 1-bit PNG, Iteration 1 greyscale PNG), comparison with the baseline at 10%, the prototype targets next to the measured values (2b science about 64,000 Words and 294 Figures; 2b maths about 50,000 Words, 485 Figures, 5,561 Formulas of which 245 as text), a Checks table, and the PENDING HUMAN list (browser open for `2a` and `2b`, `fsck.fat -n`, OS mount, page of `flopdy read`, `mathcheck` by eye, 20 bitmaps by eye, the five undefined windows-1252 bytes in all three browsers). Run the read-back test on every new image.
  - _Requirements: 13.1 to 13.5, 14.1 to 14.7, 1.4, 11.8_
  - Verify: `git diff -U0 docs/BENCHMARKS.md | grep '^-[^-]' | wc -l` prints 0 (nothing removed), and `shasum ../data/out-it2a/*.img ../data/out-it2a-again/*.img` shows equal pairs (repeat for 2b and 2c).

- [ ] 14. Final check
  - Run `cargo build --workspace`, `cargo test --workspace` and `cargo test -p flopdy --release -- --ignored`; confirm `git status` shows no change to `.kiro/agents/flopdy-builder.json` or its `.bak`, `reader/builtin.html` or the Iteration 1 section of `docs/BENCHMARKS.md`; add the final line to `docs/KIRO_LOG.md`.
  - _Requirements: 15.1, 15.4_
  - Verify: `TMPDIR=$PWD/target/tmp cargo build --workspace && TMPDIR=$PWD/target/tmp cargo test --workspace`

- [ ] 15. Review with flopdy-reviewer
  - Start the agent `flopdy-reviewer` for the spec `self-opening-disk` (it reads, runs tests and the bench, and never writes). Save its report as `docs/REVIEW_it2.md` (the developer or the conductor writes the file; the reviewer does not) and list in `docs/KIRO_LOG.md` that the review ran and what it found.
  - _Requirements: 15.3_
  - Verify: `test -s docs/REVIEW_it2.md && git log --oneline -1 -- docs/REVIEW_it2.md`

- [ ] 16. Answer the reviewer's findings
  - For every finding under Wrong, Missing and Unverified in `docs/REVIEW_it2.md`: fix it with a test first, or say in `docs/REVIEW_it2.md` why it stands (one line, with evidence), or mark it PENDING HUMAN. Re-run the Verify commands of the tasks touched; re-run the bench if a number could change and then append a correction under `## Iteration 2` (never edit earlier text). One commit per fix.
  - _Requirements: 15.3, 15.4_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test --workspace` and every finding in `docs/REVIEW_it2.md` has an answer line.
