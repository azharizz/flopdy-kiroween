---
inclusion: fileMatch
fileMatchPattern: ["crates/codec/**", "crates/flopdy/src/pack.rs", "crates/flopdy/src/fat.rs", "crates/flopdy/src/container.rs", "crates/flopdy/src/page.rs", "crates/flopdy/src/ingest.rs", "crates/flopdy/src/img.rs", "crates/flopdy/src/bench.rs", "crates/flopdy/src/read.rs", "reader/**"]
---
# Disk budget

Every byte here is paid for in textbook pages a child can no longer read.

- The Disk is a real 1.44 MB FAT12 image: 1,474,560 bytes, 512-byte clusters, **2,847 data clusters**
  (1,457,664 bytes, File_Capacity).
- The **Reserve is 10%**, held back for repair data and the signature: the budget is
  floor(2,847 x 0.9) = **2,562 clusters** (1,311,744 bytes, 1,281 KB). The "0% (whole disk)" run
  may use all 2,847. With the Reserve held back, at least 285 clusters stay free.
- Count in **clusters, not bytes**. A file costs ceil(size / 512) clusters (slack included; empty
  file = 0). The picture directory `I/` costs ceil((pictures + 2) / 16) clusters. `fat::clusters_needed`
  is the model; `fat::write_image` must agree with it (fatfs is the oracle). Never add file lengths.
- What the root holds depends on the Pipeline: `baseline` holds `OPEN.HTM` and `I/`; `2a` and
  `2b` hold only `OPEN.HTM` (the whole Pack in one file); `2c` holds only `DATA.FLP`. A single file
  costs ceil(size / 512) clusters and there is no directory. Picture names in `I/` are bare
  numbers: no extensions, no long names (fatfs is built without `alloc` so no LFN entries are
  written; LFN would double directory cost).
- Reader code is budget: `reader/builtin.html` (baseline) stays at most 51,200 bytes. The size of
  `reader/open.html` is a report line, not a limit. Reader KB is reported in every bench row. The
  carried decoder `reader/reader.wasm` (32,097 bytes raw, 2b only) and the escape overhead of
  `OPEN.HTM` are reported in `docs/BENCHMARKS.md`.
- A codec or packer change re-runs `cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1`
  and states the before/after Content per disk.
