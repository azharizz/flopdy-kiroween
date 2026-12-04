# Implementation Plan: self-opening-disk

Run the tasks in order. Tests come first inside each task. Each task has a `Verify:` command that must pass before the task is ticked and committed. One commit per task, no push, no co-author or AI lines. The commit of a task also holds its `docs/KIRO_LOG.md` line (requirement 15.1). Paths are relative to the repository root `flopdy-kiroween/`. The extracted books are in `../data/extracted`.

Setup for every command: `mkdir -p target/tmp` once, then prefix cargo commands with `TMPDIR=$PWD/target/tmp` (the system `/tmp` is nearly full). Memory is tight: one cargo command at a time, `RAYON_NUM_THREADS=2` for real-data runs, one Pipeline per bench command. Run targeted tests while working and the whole suite before a commit that ends a task group.

`cargo test` filters match test function names, not file names, and a filter that matches nothing exits 0. So every Verify below names the integration file with `--test <file>` or a function-name prefix, and the task checks that the run reports at least one test (`... | grep -v "running 0 tests"` is not enough on its own: read the count).

Notes where the spec was unclear (chosen closest to `docs/RESEARCH.md` §6.2, §6.5, §6.9; the reasons are in `design.md`, Decisions and Alternatives and "Implementation notes"):

- Pipeline names are `baseline`, `2a`, `2b`, `2c`; `baseline` is the default; `1` is not a name.
- `2a` text is zopfli gzip (CRC-32 kept), not deflate-raw. Decoder_Wasm stays deflate-raw.
- Tests that need real data are `#[ignore]` and run with `-- --ignored`.
- Node tests fail when `node` is missing, unless `FLOPDY_SKIP_NODE=1` is set (then they print a note and pass).
- Anything a person must check (browser open of `OPEN.HTM` for `2a` and `2b`, the page of `flopdy read`, `fsck.fat -n`, OS mount, the by-eye checks) is marked PENDING HUMAN in `docs/BENCHMARKS.md` and is never written as passed.
- Do not touch `.kiro/agents/flopdy-builder.json` or its `.bak`, `reader/builtin.html`, `fat.rs`, `formula_cache.rs` or the `baseline` function body, and never edit `requirements.md` after approval (changes go to `design.md`, "Implementation notes").
- **Baseline guard.** The four baseline images must stay byte-identical: `scripts/baseline-guard.sh` (made in task 1) runs `flopdy bench ../data/extracted ../data/out-guard baseline` and compares the SHA-1 of the four images with the Iteration 1 values in `docs/BENCHMARKS.md`. Every task that touches `ingest.rs`, `img.rs`, `pack.rs`, `bench.rs` or the codec adds `sh scripts/baseline-guard.sh` to its Verify.
- Pipeline-level property tests (Properties 10 to 12) use 24 cases, because the pre-commit gate runs the whole suite and each `encode` allocates the Codec tables.

## Tasks

- [x] 1. Bitmap codec in the codec crate (and the baseline guard)
  - [ ] 1.1 Make `scripts/baseline-guard.sh` and run it once before any code change (it must pass; this also warms the AVIF cache).
    - _Requirements: 1.4_
  - [ ] 1.2 Golden test first in `crates/codec/tests/golden.rs`: the encoded bytes of three fixed texts (empty, short, 2 KB of repeated text) are written as constants taken from the current code. Then factor the binary arithmetic coder out of `encode` and `decode` in `crates/codec/src/lib.rs` into a small struct (encoder and decoder) used by the text codec and the bitmap model. The golden bytes and Iteration 1 Properties 1 to 3 must stay green: `FCM1` output does not change.
    - _Requirements: 7.2, 11.3_
  - [ ] 1.3 Tests first in `crates/codec/tests/bitmap_props.rs`: Property 7 (round trip incl. empty list, determinism, prefixes and garbage never panic, size bounds respected, `to_bmp` length and rows), plus an example test that a repeated shape costs less the second time. Function names start with `bitmap_`.
    - `// Feature: self-opening-disk, Property 7: Bitmap_Stream round trip and rejection`
    - _Requirements: 11.3, 11.4, 11.5, 11.7_
  - [ ] 1.4 Implement `crates/codec/src/bitmap.rs` (`Bitmap`, `encode`, `decode`, `to_bmp`, `decode_to_bmp_table`) and export it from `lib.rs`. Integer math only; use the arithmetic coder of 1.2, no new dependency.
    - _Requirements: 11.3 to 11.5, 7.6_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy-codec` (golden and bitmap tests report more than 0 tests) `&& sh scripts/baseline-guard.sh`

- [x] 2. Latex_Check and shared corpus
  - [ ] 2.1 Tests first: create `crates/flopdy/tests/fixtures/latex_cases.tsv` (columns `ok` or `bad`, TAB, LaTeX; at least one case per command of the subset, the rejected cases of design.md, and 20 lines taken from the cache). In `crates/flopdy/src/latex.rs` (unit tests, names start with `latex_`): Property 9 (generator of accepted strings is accepted; mutated and random bytes never panic; nesting 9 is rejected; error carries a position), the corpus test, and a test that all 250 lines of `formulas/gr10-maths.tsv` are accepted (list the rejected ones if any and decide).
    - `// Feature: self-opening-disk, Property 9: Latex_Check and Math_Renderer agree`
    - _Requirements: 10.4, 10.5, 10.7_
  - [ ] 2.2 Implement `crates/flopdy/src/latex.rs` (`check`, `LatexError`), bytes only, depth limit 8. Add `mod latex;` to `main.rs`. It lives in `flopdy`, not in the Codec crate, so the wasm does not carry it.
    - _Requirements: 10.4, 10.5_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy latex_` (more than 0 tests)

- [x] 3. Container, Text_Stream and page assembly (pure functions)
  - [ ] 3.1 Tests first: Properties 1 to 5 in `container.rs` and `page.rs` (escape round trip with the reference `unescape`; parser-safety of the escaped text; key minimum and escaped length formula; Container round trip and rejection incl. wrong magic; Text_Stream keeps the words, reserved bytes, dense ids), the escape-table examples, the all-256-bytes payload, the template checks on a small in-test template (ASCII, placeholders once, Carried_Block removal leaves no `WebAssembly`; the real template is checked in task 7).
    - `// Feature: self-opening-disk, Property 1: Escape round trip` (and 2, 3, 4, 5 likewise)
    - _Requirements: 3.3 to 3.6, 4.1 to 4.6, 5.1 to 5.10_
  - [ ] 3.2 Implement `crates/flopdy/src/container.rs` (`Parts`, `build`, `parse` with magic `0xF2`, `build_text_stream`, `split_text_stream`, `strip_refs`) and `crates/flopdy/src/page.rs` (`escape_key`, `escape`, `unescape`, `CP1252`, `build_page`). Add the modules to `main.rs`.
    - _Requirements: 3.3 to 3.6, 4.1 to 4.6, 5.1 to 5.10_
  - [ ] 3.3 Parser and browser smoke test of the escape (review points 13, 14): a Rust test builds one page with all 256 byte values (and the hard sequences `</script`, `<!--`, `${`, CR, NUL before a digit) as payload, parses it with `scraper` (html5ever) after decoding the page bytes with the `CP1252` table, and compares the `<script>` text with the expected string. A script `scripts/browser-smoke.sh` opens that page in headless Google Chrome (`--headless --dump-dom file://...`) and Firefox (`-headless`, screenshot or dump) from `/Applications` and checks that the page's own script wrote "OK" for all 256 bytes (including the five undefined windows-1252 bytes). If a headless browser cannot run, print why and mark it PENDING HUMAN; continue.
    - _Requirements: 5.1, 5.6, 5.8_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy container && TMPDIR=$PWD/target/tmp cargo test -p flopdy page && sh scripts/browser-smoke.sh` (more than 0 tests each)

- [ ] 4. Fine_Split in the Ingester
  - [ ] 4.0 Before coding: an ignored survey test prints, per chapter of both Disks, the number of direct child `div.section` and the predicted totals (Fine_Sections per Disk under the rules of Requirement 2). Record the numbers in `design.md`, "Implementation notes". Note the interaction with `Walk::is_chapter` (a sub-section with its own `h1` is already a chapter in the baseline).
    - _Requirements: 2.2 to 2.5, 2.9_
  - [ ] 4.1 Tests first: fixture chapters (three sub-sections with text between, one sub-section, none, no chapter div, a `h3` title, a picture in intro text); Property 6; `Chapter` output equal to the current output on the whole fixture tree. Function names start with `ingest_`.
    - `// Feature: self-opening-disk, Property 6: Fine_Split loses nothing`
    - _Requirements: 2.1 to 2.8_
  - [ ] 4.2 Implement `Granularity` and `ingest_with` in `ingest.rs`; `ingest` calls it with `Chapter`. The `h3` title rule is a flag of the walker that only `Fine` sets. Update the module comment.
    - _Requirements: 2.1 to 2.8_
  - [ ] 4.3 Ignored real-data test: Fine_Section counts for both Disks (print them and compare with 4.0), joined text equals chapter text for every chapter.
    - _Requirements: 2.7, 2.9_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy ingest_ && RAYON_NUM_THREADS=2 TMPDIR=$PWD/target/tmp cargo test -p flopdy --release ingest_ -- --ignored && sh scripts/baseline-guard.sh`

- [ ] 5. Codec against gzip on real text (gate before the Decoder_Wasm is committed)
  - [ ] 5.1 Test first: ignored Property 13 `codec_vs_gzip_*`: build the Text_Stream (Fine_Sections, container functions of task 3, Formula refs as text where the cache and Latex_Check accept, else picture refs) for each Disk, cut at a Section boundary near 400,000 bytes (about the size of the 10% Pack text), and require `codec <= 0.75 x zopfli gzip`. Print both sizes and the ratio.
    - `// Feature: self-opening-disk, Property 13: Codec against gzip on real text`
    - _Requirements: 7.3, 7.4_
  - [ ] 5.2 Run it. If the ratio is above 0.75, extend the Codec model (more contexts, long-repeat matcher, word pair) until it passes, change the magic to `FCM2` and the golden constants of task 1.2, keep Iteration 1 Properties 1 to 3 green, and write what was added in `design.md`, "Implementation notes". If it passes, change nothing and record the ratio. Task 13 measures the real 10% Pack text again.
    - _Requirements: 7.2, 7.3, 7.5, 7.6_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy-codec && RAYON_NUM_THREADS=2 TMPDIR=$PWD/target/tmp cargo test -p flopdy --release codec_vs_gzip -- --ignored && sh scripts/baseline-guard.sh`

- [ ] 6. Bilevel bitmaps and 1-bit PNG
  - [ ] 6.1 Tests first: Property 8 (random grey and alpha images, trim, full height, threshold 140, `png1` decodes with the `png` dev-dependency to the same pixels), blank picture gives one column, `png1` chunk layout (IHDR colour type 0, depth 1, one IDAT, IEND). Function names start with `img_`.
    - `// Feature: self-opening-disk, Property 8: Bilevel conversion`
    - _Requirements: 11.1, 11.2, 11.6_
  - [ ] 6.2 Implement `img::bilevel(src) -> Result<Bitmap, ImgError>` and a hand-written `img::png1(&Bitmap) -> Vec<u8>` (signature, IHDR, one IDAT through zopfli zlib, IEND; CRC-32 and Adler-32 are small local functions). Add `bitmap(path)` to the `PictureSource` trait (the test double returns a fixed bitmap per path). `png` goes in `[dev-dependencies]` only. Formula bitmaps are not cached on disk.
    - _Requirements: 11.1, 11.2, 11.6_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy img_ && sh scripts/baseline-guard.sh`

- [ ] 7. Open_Template and Node tests
  - [ ] 7.1 Tests first: `crates/flopdy/tests/open_template.rs` (functions `open_template_*`: no `http://` or `https://`, `@KEY@` and `@PAYLOAD@` once, marker pairs, ASCII) and `crates/flopdy/tests/open_check.js` (cp1252 table equals `TextDecoder("windows-1252")` for 256 bytes; `openPayload` on a built page; `parseContainer`; `sections`; `mathml` over `latex_cases.tsv` and the cache with the same verdicts as Rust; well-formed output; `2a` decode with `DecompressionStream("gzip")`). The Rust wrapper test fails when `node` is missing unless `FLOPDY_SKIP_NODE=1`.
    - _Requirements: 6.1, 6.2, 6.3, 10.6, 10.7, 5.6_
  - [ ] 7.2 Write `reader/open.html`: styles, nav (`<book> · <stem>` titles as the Packer writes them), `openPayload`, `parseContainer`, `decodeText`, `formulaPics`, `sections`, `show` (text nodes only, `data:` URLs, MathML for `x`/`X`, raw LaTeX in `<code>` when MathML is unsupported or `mathml` throws), error messages that name the minimum browsers, Carried_Block (WASM start, Codec text, `decode_bitmaps` table), Math_Block. Export functions under `typeof module !== "undefined"`.
    - _Requirements: 6.1 to 6.12, 8.4, 10.6_
  - [ ] 7.3 Example `crates/flopdy/examples/mathcheck.rs` (includes `src/latex.rs` with `#[path]`): reads the cache, runs `latex::check`, takes the Math_Block text from `include_str!("../../../reader/open.html")`, writes one HTML page with number, LaTeX, verdict and rendering per line.
    - _Requirements: 10.8_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy --test open_template && TMPDIR=$PWD/target/tmp cargo test -p flopdy open_check && cargo run -p flopdy --release --example mathcheck -- formulas/gr10-maths.tsv target/tmp/math.html && wc -c reader/open.html target/tmp/math.html`
  - PENDING HUMAN: look at `target/tmp/math.html` and check the 250 readings by eye.

- [ ] 8. Decoder_Wasm
  - [ ] 8.1 Tests first: host tests in `crates/reader-wasm` for `decode_bitmaps_slice` and the C ABI (garbage, prefixes, valid data, error code 5); `crates/flopdy/tests/wasm_check.js` plus the Rust test `reader_wasm_in_node` (encode a text and a bitmap list with the current Codec, decode with `reader/reader.wasm` in Node, compare; same Node rule as 7.1).
    - _Requirements: 8.5, 8.6, 8.7_
  - [ ] 8.2 Add `decode_bitmaps` to `crates/reader-wasm/src/lib.rs`. Write `scripts/build-reader.sh` (design.md), run it, commit `reader/reader.wasm`. Update `crates/reader-wasm/README.md` with the command. The Codec is final here (task 5), so the wasm is not rebuilt for a model change.
    - _Requirements: 8.1 to 8.3, 8.5_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p reader-wasm && sh scripts/build-reader.sh && TMPDIR=$PWD/target/tmp cargo test -p flopdy reader_wasm_in_node`
  - Record the raw size and, after task 9, the carried size (deflate-raw) for `docs/BENCHMARKS.md`.

- [ ] 9. Packer: pipelines 2a, 2b, 2c
  - [ ] 9.1 Tests first (test double for `PictureSource` with `figure`, `formula` and `bitmap`; small cache map): Property 10 (Prefix_Search with a size function that is non-monotone by a few bytes; one root file; clusters equal `ceil(len/512)` and `fat::write_image`; 285 free clusters at 10%), Property 11 (determinism per Pipeline), Property 12 (reference decoder returns the Section texts byte for byte for `2a`, `2b`, `2c`; every Figure present with equal bytes and ids matching the Refs, requirements 3.7, 3.8), Property 14 (text or picture decision, distinct counting), an escape-overhead test on a real-like payload (requirement 5.9; the real Disks are checked in task 13), examples: unknown stem stays a picture, empty LaTeX stays a picture, rejected LaTeX stays a picture, a Section with a reserved byte, `2a` page has no `WebAssembly` and `2b` page has it, `2c` root is `DATA.FLP`, `NothingFits`, unknown Pipeline lists four names, baseline output unchanged (hash of a fixed fake Pack equals the value from before the change). Function names start with `pack_`. 24 cases for Properties 10 to 12.
    - `// Feature: self-opening-disk, Property 10: Prefix_Search result` (and 11, 12, 14 likewise)
    - _Requirements: 1.1 to 1.5, 3.1 to 3.9, 4.7, 5.9, 10.1 to 10.3, 10.9, 12.1 to 12.8, 6.3, 6.4_
  - [ ] 9.2 Implement `Assets`, `PIPELINES`, `single_file`, the memoised `fits` and per-picture memo of PNGs, bitmaps and AVIF by picture key, the Prefix_Search and the stats in `pack.rs`; `run` takes `&Assets`; update the callers and the baseline tests mechanically; the baseline function body is not changed. `Assets.formulas` is looked up only, never iterated for output.
    - _Requirements: 1.1 to 1.5, 3.1 to 3.9, 12.1 to 12.8_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy pack_ && sh scripts/baseline-guard.sh`

- [ ] 10. `flopdy read`
  - [ ] 10.1 Tests first: `read` of a `2c` file from a small Pack gives a page whose decoded Text_Stream equals the Packer's (Property 12); usage exit 2; a missing file, a bad Container, a wrong magic byte and a damaged Codec stream exit 1 and name the file; the page has no `WebAssembly`; default output path is in the temp dir. Names start with `read_`.
    - _Requirements: 9.2 to 9.7_
  - [ ] 10.2 Implement `crates/flopdy/src/read.rs` and the `read` branch in `main.rs`.
    - _Requirements: 9.1 to 9.7_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy read_`
  - PENDING HUMAN: open the written page in a browser.

- [ ] 11. Bench for the new Pipelines
  - [ ] 11.1 Tests first: Property 15 (V2 cells and the sum Reader + Text + Figures + Formulas = file length; baseline table text unchanged), CLI: `1` exits 2 and lists `baseline, 2a, 2b, 2c`, missing arguments, missing dir; note-line format. Names start with `bench_`.
    - `// Feature: self-opening-disk, Property 15: Bench cells and baseline stability`
    - _Requirements: 1.2, 1.3, 1.7, 13.1 to 13.6_
  - [ ] 11.2 Implement `Bench_Table_V2` in `bench.rs`: `formulas_text`, `COLUMNS_V2`, notes with key, overhead, distinct LaTeX, Codec and zopfli sizes; embed `formulas/gr10-maths.tsv` and `reader/open.html` with `include_str!` and `reader/reader.wasm` with `include_bytes!`; call `ingest_with(.., Fine)` for `2a`, `2b`, `2c` and `Chapter` for `baseline`; update the real-image read-back test for one root file.
    - _Requirements: 13.1 to 13.6, 1.1_
  - [ ] 11.3 Ignored real-data tests: baseline hashes equal the four Iteration 1 SHA-1 values; each new Pipeline's four images read back with `fatfs` (one root file, 1,474,560 bytes, boot signature, used clusters equal the model and within budget); `OPEN.HTM` of every `2a` and `2b` image passes `open_check.js` (V8 and the cp1252 `TextDecoder`). One Pipeline per run.
    - _Requirements: 1.4, 3.1, 3.2, 12.6_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy bench_ && sh scripts/baseline-guard.sh` (the ignored read-back tests run per Pipeline in task 13 with `RAYON_NUM_THREADS=2`)

- [ ] 12. Docs, steering and hook
  - [ ] 12.1 Update `formulas/README.md` (names are file stems; read by `2a`, `2b`, `2c`, not by the baseline; the Latex_Subset and how to add a reading; the review step for new lines). Update `.kiro/steering/structure.md` (new files: `container.rs`, `page.rs`, `read.rs`, `latex.rs`, `bitmap.rs`, `open.html`, `reader.wasm`, `build-reader.sh`, `baseline-guard.sh`, `browser-smoke.sh`, examples) and `.kiro/steering/disk-budget.md` (the root file rule per Pipeline: `baseline` `OPEN.HTM` + `I/`; `2a`, `2b` `OPEN.HTM`; `2c` `DATA.FLP`; the 51,200-byte rule is for `builtin.html` only; `open.html` size is a report line). Update `scripts/disk-budget-check.sh`: also report `reader/open.html`, and skip the bench for saves of `reader/reader.wasm`. Check `.kiro/hooks/disk-budget-check.json` still matches the files it watches.
    - _Requirements: 10.10, 15.1_
  - [ ] 12.2 Add to `GLOSSARY.md` the terms Container, Fine Section and Escape key, only if they appear in `docs/BENCHMARKS.md` after task 13 (decide at the end of task 13; if they do, this step is a follow-up commit named "Glossary: Iteration 2 terms").
    - _Requirements: 15.1_
  - Verify: `grep -q "file stem" formulas/README.md && grep -q "DATA.FLP" .kiro/steering/disk-budget.md && grep -q "open.html" .kiro/steering/structure.md && grep -q "open.html" scripts/disk-budget-check.sh && TMPDIR=$PWD/target/tmp cargo test -p flopdy formula_cache`

- [ ] 13. Run the benchmark and write `docs/BENCHMARKS.md`
  - Run, in this order, one command at a time with `RAYON_NUM_THREADS=2`, and keep each output:
    - `cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1b baseline` and compare the four SHA-1 values with Iteration 1 (must be identical; also `sh scripts/baseline-guard.sh`).
    - `cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it2a 2a`, then `.../out-it2b 2b`, then `.../out-it2c 2c`.
    - Each of the three again into a second folder (`out-it2a-again` and so on); compare `shasum` of the images and the printed tables (must be identical). Once, move the AVIF cache aside (`../data/cache` to a spare name) for one cold run of `2a` to show that cold encoding is deterministic, then put it back.
  - Append `## Iteration 2: self-opening disk` to `docs/BENCHMARKS.md` (never edit the Iteration 1 section): one Bench_Table_V2 per Pipeline (4 rows each), commands, date, commit, Cluster_Budgets, first Section not fitted, Fine_Section counts, sizes in bytes (template, page code, Decoder_Wasm raw and carried, escape overhead and its percentage of the payload), Codec against zopfli ratios on the real Pack text, cost per unread Formula (bitmap stream, 1-bit PNG, Iteration 1 greyscale PNG), peak memory and open time of the native decoder (`/usr/bin/time -l` on `flopdy read`), comparison with the baseline at 10%, the prototype targets next to the measured values (2b science about 64,000 Words and 294 Figures; 2b maths about 50,000 Words, 485 Figures, 5,561 Formulas of which 245 as text; Codec about 30% under max gzip), with the reason when a number is far off (never faked), the minimum browser versions, a Checks table, and the PENDING HUMAN list (browser open for `2a` and `2b`, `fsck.fat -n`, OS mount, page of `flopdy read`, `mathcheck` by eye, 20 bitmaps by eye, the five undefined windows-1252 bytes in all three browsers, any headless smoke test that could not run). Run the ignored read-back tests of 11.3 on every new image. Decide step 12.2.
  - _Requirements: 13.1 to 13.5, 14.1 to 14.7, 1.4, 5.9, 11.8_
  - Verify: `git diff $(git rev-parse HEAD) -- docs/BENCHMARKS.md | grep '^-[^-]' | wc -l` prints 0 before the commit (nothing removed; HEAD is the commit before this task), and `shasum ../data/out-it2a/*.img ../data/out-it2a-again/*.img` shows equal pairs (repeat for 2b and 2c).

- [ ] 14. Final check
  - Run `cargo build --workspace`, `cargo test --workspace` and, per module, `cargo test -p flopdy --release -- --ignored` (with `RAYON_NUM_THREADS=2`); confirm `git status` shows no change to `.kiro/agents/flopdy-builder.json` or its `.bak`, `reader/builtin.html` or the Iteration 1 section of `docs/BENCHMARKS.md`; add the final line to `docs/KIRO_LOG.md`.
  - _Requirements: 15.1, 15.4_
  - Verify: `TMPDIR=$PWD/target/tmp cargo build --workspace && TMPDIR=$PWD/target/tmp cargo test --workspace`

- [ ] 15. Review with flopdy-reviewer
  - Start the agent `flopdy-reviewer` for the spec `self-opening-disk` (it reads, runs tests and the bench, and never writes). Save its report as `docs/REVIEW_it2.md` (the developer or the conductor writes the file; the reviewer does not) and list in `docs/KIRO_LOG.md` that the review ran and what it found.
  - _Requirements: 15.3_
  - Verify: `test -s docs/REVIEW_it2.md && git log --oneline -1 -- docs/REVIEW_it2.md`

- [ ] 16. Answer the reviewer's findings
  - For every finding under Wrong, Missing and Unverified in `docs/REVIEW_it2.md`: fix it with a test first, or say in `docs/REVIEW_it2.md` why it stands (one line, with evidence), or mark it PENDING HUMAN. Re-run the Verify commands of the tasks touched; re-run the bench if a number could change and then append a correction under `## Iteration 2` (never edit earlier text). One commit per fix.
  - _Requirements: 15.3, 15.4_
  - Verify: `TMPDIR=$PWD/target/tmp cargo test --workspace` and `grep -c '^### ' docs/REVIEW_it2.md` equals `grep -c '^Answer:' docs/REVIEW_it2.md` (every finding heading has an `Answer:` line).
