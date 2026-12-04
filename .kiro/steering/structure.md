---
inclusion: always
---
# Structure

```
Cargo.toml                      workspace
crates/codec/                   flopdy-codec: src/lib.rs, examples/{cm,enc}.rs, tests/
crates/flopdy/src/main.rs       CLI entry: `flopdy bench <extracted-dir> <out-dir> [pipeline]`
crates/flopdy/src/ingest.rs     books -> Sections (one per chapter), Figures, Formulas
crates/flopdy/src/img.rs        Figures -> AVIF, Formulas -> greyscale PNG, on-disk cache
crates/flopdy/src/pack.rs       pipelines (`baseline`), OPEN.HTM data, budget in clusters
crates/flopdy/src/fat.rs        FAT12 1.44 MB image writer and reader (fatfs)
crates/flopdy/src/formula_cache.rs  parser/printer for formulas/*.tsv (not used by baseline)
crates/flopdy/src/bench.rs      runs both Benchmark disks x both Reserve settings, prints the table
crates/flopdy/tests/            integration tests (reader template)
crates/flopdy/proptest-regressions/  saved failing cases, committed
crates/reader-wasm/             WASM decoder skeleton + README (size command)
reader/builtin.html             Built-in reader template, embedded with include_str!
formulas/                       gr10-maths.tsv (Formula cache) + README.md
docs/                           PLAN, RESEARCH, REALITY, BENCHMARKS, KIRO_LOG
GLOSSARY.md                     the terms, exact meanings
.kiro/specs/<feature>/          requirements.md, design.md, tasks.md per Iteration
.kiro/steering/ .kiro/agents/ .kiro/hooks/
```

Outside the repo (never committed): `../data/extracted/` (the four Siyavula books),
`../data/cache/` (encoded pictures), `../data/out-it1/` (Disk_Images).

- An approved `requirements.md` is never edited; changes go into `design.md` with the reason.
- New pipelines are added to `pack.rs`'s registry by name; `baseline` stays as the reference.
