# Review of Iteration 2 (self-opening-disk), flopdy-reviewer

The reviewer read the spec and the code, ran `cargo test --workspace`, the ignored real-data tests and the warm bench.
The full original text was not available to the writer of this file. The findings below are rebuilt from the reviewer's list, one heading each.

Passed: `cargo test --workspace` exit 0 (flopdy 112 passed, 11 ignored). The ignored real-data tests pass. The warm bench numbers for baseline, 2a, 2b and 2c match `docs/BENCHMARKS.md`. The 10% image SHA-1 values equal the recorded ones.

## Wrong

### 1. requirements.md was edited after the build started
Commit 79fcc93 changed 11.5 (2^24 to 2^28). Commit 6b180bd changed 5.4 and 5.8.
Answer: Approved by the user, 2026-12-04. The edits stay. `requirements.md` has a new "## Amendments" section listing each change, its commit and its reason.

### 2. disk-budget.md says reader.wasm is 32,096 bytes, the real size is 32,097
Answer: Fixed in `.kiro/steering/disk-budget.md`: 32,097 bytes.

### 3. The disk-budget-check hook matcher misses files and names a path that does not exist
It misses `crates/codec` and `ingest`, `img`, `bench`, `read.rs`. It names `crates/flopdy/reader/`, which does not exist.
Answer: Fixed. The matcher in `.kiro/hooks/disk-budget-check.json` is `(crates/codec/.*|crates/flopdy/src/(pack|fat|container|page|ingest|img|bench|read)\.rs|reader/.*)$`. The `fileMatchPattern` in `.kiro/steering/disk-budget.md` covers the same set. `crates/flopdy/reader/` is gone.

### 4. "first Section not fitted" prints a bare file stem without "<book> · "
Answer: Kept as is and documented. A note was appended under "## Iteration 2" in `docs/BENCHMARKS.md`. Earlier text was not edited.

### 5. Three dead-code warnings in fat.rs (lines 157, 163, 168)
`image_stats`, `short_name`, `read_back`.
Answer: Fixed with a scoped `#[allow(dead_code)]` on those three items only.

## Missing

### 6. No test that the baseline never reads the Formula cache (bench.rs:210)
Answer: Fixed. The load moved into `load_formulas` in `bench.rs`. Test `bench_baseline_never_reads_the_formula_cache` checks the baseline gets an empty map and `2a` gets entries.

### 7. Ignored real-image tests read `../data/out-it*`, not freshly built images
Answer: Skipped by the user's decision. The tests stay as they are.

### 8. Tasks 15 and 16 are not ticked
Answer: Done in this commit. Both are ticked in `.kiro/specs/self-opening-disk/tasks.md`.

## Unverified

### 9. fsck.fat on the images
Answer: PENDING HUMAN.

### 10. OS mount of the images
Answer: PENDING HUMAN.

### 11. OPEN.HTM of 2a and 2b from a mounted Disk in Chrome, Edge and Firefox
Answer: PENDING HUMAN.

### 12. The `flopdy read` page for a real 2c DATA.FLP
Answer: PENDING HUMAN.

### 13. The 250 mathcheck readings, by eye
Answer: PENDING HUMAN.

### 14. 20 unread Formulas of each kind as bitmaps (Readable floor)
Answer: PENDING HUMAN.

### 15. The five undefined cp1252 bytes in Edge and on a mounted Disk
Answer: PENDING HUMAN.

### 16. browser-smoke.sh and baseline-guard.sh were not re-run by the reviewer
Answer: The builder ran both scripts in tasks 13 and 14. The reviewer did not re-run them. Re-running is PENDING HUMAN.

### 17. Wall time and peak memory not re-measured
Answer: The cold-cache timing was not measured, by the user's decision. PENDING HUMAN.
