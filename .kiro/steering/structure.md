---
inclusion: always
---
# Structure

```
Cargo.toml                      workspace
crates/codec/                   flopdy-codec: src/lib.rs (text codec), src/bitmap.rs (Bitmap_Stream), examples/{cm,enc}.rs, tests/
crates/flopdy/src/main.rs       CLI entry: `flopdy bench <extracted-dir> <out-dir> [pipeline]`, `flopdy read <DATA.FLP> [<out.html>]`
crates/flopdy/src/ingest.rs     books -> Sections (Chapter or Fine granularity), Figures, Formulas
crates/flopdy/src/img.rs        Figures -> AVIF, Formulas -> greyscale PNG, Bilevel_Bitmap, 1-bit PNG, on-disk cache
crates/flopdy/src/pack.rs       pipelines (`baseline`, `2a`, `2b`, `2c`), Prefix_Search, budget in clusters
crates/flopdy/src/container.rs  Container (magic 0xF2) and Text_Stream with Ref_Tokens
crates/flopdy/src/page.rs       Escape_Key, escaping, OPEN.HTM assembly from reader/open.html
crates/flopdy/src/latex.rs      Latex_Check (the LaTeX subset the page draws)
crates/flopdy/src/read.rs       `flopdy read`: DATA.FLP -> a 2a-style page
crates/flopdy/src/fat.rs        FAT12 1.44 MB image writer and reader (fatfs)
crates/flopdy/src/formula_cache.rs  parser/printer for formulas/*.tsv (read by 2a, 2b, 2c; not by baseline)
crates/flopdy/src/bench.rs      runs both Benchmark disks x both Reserve settings, prints the table (V2 for 2a, 2b, 2c)
crates/flopdy/tests/            integration tests, open_check.js / wasm_check.js (Node), fixtures/latex_cases.tsv
crates/flopdy/examples/mathcheck.rs  HTML page of the 250 Formula readings
crates/flopdy/proptest-regressions/  saved failing cases, committed
crates/reader-wasm/             WASM decoders (text, bitmaps) + README
reader/builtin.html             Built-in reader template of the baseline, embedded with include_str!
reader/open.html               Open_Template of 2a and 2b (Math_Block, Carried_Block), embedded with include_str!
reader/reader.wasm              built Decoder_Wasm (scripts/build-reader.sh), committed, embedded with include_bytes!
scripts/                        build-reader.sh, baseline-guard.sh, browser-smoke.sh, disk-budget-check.sh, pre-commit-gate.sh
formulas/                       gr10-maths.tsv (Formula cache) + README.md
docs/                           PLAN, RESEARCH, REALITY, BENCHMARKS, KIRO_LOG
GLOSSARY.md                     the terms, exact meanings
.kiro/specs/<feature>/          requirements.md, design.md, tasks.md per Iteration
.kiro/steering/ .kiro/agents/ .kiro/hooks/
```

Outside the repo (never committed): `../data/extracted/` (the four Siyavula books),
`../data/cache/` (encoded pictures), `../data/out-it1/`, `out-it2a`, `out-it2b`, `out-it2c` (Disk_Images).

- An approved `requirements.md` is never edited; changes go into `design.md` with the reason.
- New pipelines are added to `pack.rs`'s registry by name; `baseline` stays as the reference.
