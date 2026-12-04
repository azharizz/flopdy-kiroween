# Implementation Plan: post-office (Iteration 4)

One commit per task, no push, no co-author lines. Write all the code of a task, then build and test once. `TMPDIR=$PWD/target/tmp`, `RAYON_NUM_THREADS=2`, warm cache, `timeout` on long commands.

- [x] 0. Full Formula cache: copy 8,364 readings, `latex::check_wide`, `open3.html` draws them, `latex_whole_cache_is_accepted` checks every entry, re-bench `3b` maths 10%.
  - Verify: `cargo test -p flopdy latex_ && cargo test -p flopdy open_check`
- [x] 1. Request format and Library (`library.rs`), property tests for ranges and requests, never-panic parser.
  - Verify: `cargo test -p flopdy library_`
- [x] 2. Reply disk and `flopdy answer` (`post.rs`, `main.rs`), property test: never sends a Section in `have` or not picked.
  - Verify: `cargo test -p flopdy post_`, one real `answer` run
- [x] 3. "Ask the town" in `reader/open3.html`, Node check.
  - Verify: `cargo test -p flopdy ask_`
- [x] 4. `flopdy serve` (`serve.rs`) and `Dockerfile`.
  - Verify: `cargo test -p flopdy serve_`
- [ ] 5. Website `site/index.html`, iterations table, one headless flow check; full `cargo test --workspace` once; reviewer at the end.
