# Implementation Plan: pictures (Iteration 3)

Run the tasks in order. One commit per task, no push, no co-author or AI lines. Each task has a `Verify:` command. Write all code of a task first, then build and test once. Setup: `mkdir -p target/tmp`; prefix cargo with `TMPDIR=$PWD/target/tmp`; real-data runs use `RAYON_NUM_THREADS=2`, `timeout 900`, output saved to `target/tmp`. Warm picture cache only is not possible for the new AVIF settings (new settings id): the first run of `3b` encodes the Figures once, later runs read the cache.

Do not touch `.kiro/agents/flopdy-builder.json` or its `.bak`, `reader/builtin.html`, `reader/open.html`, `fat.rs`, `formula_cache.rs`, the `baseline` function body. Notes where the spec was unclear are in `design.md`.

## Tasks

- [x] 1. Drawings
  - [x] 1.1 Tests first (`crates/codec/tests/drawing_props.rs`, names start `drawing_`): round trip, determinism, prefixes and garbage never panic, a repeated shape is cheaper the second time, `to_bmp` length. Then `crates/codec/src/drawing.rs` (`Drawing`, `encode`, `decode`, `DrawingDecoder`, `to_bmp`), and `BitmapDecoder` in `bitmap.rs` (the stream stays the same: existing bitmap tests stay green).
  - [x] 1.2 Detection in `img.rs` (`detect_drawing`), with unit tests (`img_drawing_`): a flat three-colour picture is a Drawing, noise is not, thresholds, mapping weights. Ignored real-data test that counts Drawings of the maths and science Figures.
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy-codec drawing_ && TMPDIR=$PWD/target/tmp cargo test -p flopdy-codec bitmap && TMPDIR=$PWD/target/tmp cargo test -p flopdy img_drawing_` (more than 0 tests each)

- [x] 2. AVIF with shared headers
  - [x] 2.1 `img::encode_avif3` (avifenc, fallback ravif, cache), `figure_art` (Drawing or AVIF, cached), `split_avif`, header stream build and parse; `PictureSource::art`. Tests (`img_avif_`): split on a made-up box file and on a real small file, header stream round trip, cache hit.
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy img_avif_ && sh scripts/baseline-guard.sh`

- [ ] 3. Carried reader, `3b`, `3c`
  - [ ] 3.1 Container mode 2 (tests first, `container_` names), pipelines `3b`, `3c` in `pack.rs`, wasm exports, `reader/open3.html`, rebuild `reader/reader.wasm`, `read.rs` for mode 2, Node check of the template and of the real wasm on a small Pack.
  - Verify: `TMPDIR=$PWD/target/tmp cargo test -p flopdy container_ && TMPDIR=$PWD/target/tmp cargo test -p flopdy pack_3 && TMPDIR=$PWD/target/tmp cargo test -p flopdy read_ && TMPDIR=$PWD/target/tmp cargo test -p reader-wasm && sh scripts/baseline-guard.sh`

- [ ] 4. Bench and docs
  - [ ] 4.1 Bench columns (Drawings, Figures KB, Header stream KB) for `3b`, `3c`; run both Disks at both Reserves; `docs/BENCHMARKS.md` Iteration 3 section (with "3a skipped"); `docs/KIRO_LOG.md` lines; GLOSSARY terms; full `cargo test --workspace` once; one headless Chrome check of a 3b maths page.
  - Verify: `TMPDIR=$PWD/target/tmp cargo test --workspace`
