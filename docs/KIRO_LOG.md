# Kiro log

What Kiro did and found, newest last.

## 2026-12-04

- 19:07 Initial commit. 19:13 plan, research notes, reality check and glossary added (`18772af`, `28648bb`).
- 20:28 Spec `baseline-pipeline` (`ed6c823`, "Spec: baseline pipeline (Iteration 1)"): `requirements.md` (approved earlier, never edited), `design.md`, and `tasks.md` with 12 tasks, each with a Verify command.
- Tasks 1-12 built, one commit each (`74ca3f4` to `475b206`). Tasks 1-5 were done by the main Kiro Crew conductor session. Tasks 6-12 were done by a Kiro Crew worker session it dispatched, because the host shell refused long file writes from the conductor.
- Found while building: `fatfs` with its `alloc` feature writes a long-name entry per file, so the picture directory grew one cluster per 8 pictures. Built with features `["std"]` only. `design.md` updated.
- Found by Proptest: a resize bug for very tall pictures (shrinks to w = 94, h = 4605). Regression file `crates/flopdy/proptest-regressions/img.txt` committed (`00603ef`).
- First benchmark (`4d37f19`): 595 science and 870 maths Sections. Maths stopped at "Write the final answer" in both rows.
- Review (Claude Code, passed to Kiro by the developer) found that every h1/h2 started a Section. Fixed to one Section per chapter (55 science, 96 maths). Also fixed XHTML self-closing tags (`<a .../>`) that hid two chapter h1s ("Nutrition", "Skeletons as structures"). Commit `ea209cc` "Ingester: one Section per chapter". Results at 10% Reserve: 15/55 science, 7/96 maths (`444b386`).
- Review (Claude Code) found that Formulas counted uses (1,091) instead of distinct Formulas (822). Fixed in `f663d46` "Bench: count distinct Formulas".
- Added steering (product, tech, structure, disk-budget) in `ac7f82c`, and the agents `flopdy-builder` and `flopdy-reviewer` (`ac6dba4`, `74888de`).
- Added hooks `disk-budget-check` and `pre-commit-gate`.
- Unverified, PENDING HUMAN: `fsck.fat -n` on each image, OS mount check, opening `OPEN.HTM` in a browser.
- 21:45 Spec `self-opening-disk` (Iteration 2, "Spec: self-opening disk (Iteration 2)"): `requirements.md` (15 requirements, EARS), `design.md` (15 properties, 31 decisions), `tasks.md` (16 tasks, tests first, each with a Verify command, last two are the `flopdy-reviewer` review and the answers to it). Written by a Kiro Crew worker with no code changes. Found while reading: the Formula cache names are file stems, not paths as `formulas/README.md` says (spec fixes the README in task 12); the prototype's "245 as text" counts distinct LaTeX strings, the spec counts distinct pictures. Unverified, PENDING HUMAN: browser handling of the five undefined windows-1252 bytes.
- 21:37 Spec `self-opening-disk` answered the 35-point plan review (`target/review/spec-review.md`) with the user rulings: `2a` text is zopfli gzip (CRC kept), 1-byte magic `0xF2` in the Container, `latex.rs` in the `flopdy` crate, codec-vs-gzip gate moved to task 5 before `reader.wasm`, baseline guard in every task that touches ingest/img/pack/bench/codec, steering and hook task added. `requirements.md` was edited (not yet approved); rulings and reasons are in `design.md`, "Rulings after the plan review". Docs only, no code.
- 21:40 Task 1 (bitmap codec): added `scripts/baseline-guard.sh`, golden `FCM1` bytes test, factored the arithmetic coder into `Encoder`/`Decoder` (text output unchanged), added `flopdy_codec::bitmap` (pixel-context model, one stream, BMP table) with Property 7 tests; `CodecError::BadBitmap` = code 5. Codec tests 17 pass, baseline guard identical.
- 21:42 Task 2 (Latex_Check): `crates/flopdy/src/latex.rs` (bytes only, depth 8) with 7 tests, the shared corpus `crates/flopdy/tests/fixtures/latex_cases.tsv` (73 lines) and Property 9 (Rust half). All 250 readings of `formulas/gr10-maths.tsv` are accepted; no rejected line to decide.
- 21:50 Task 3 (Container, Text_Stream, page): `container.rs` (magic 0xF2, parse/build, Text_Stream, Ref_Tokens) and `page.rs` (Escape_Key, escape, reference unescape, CP1252, build_page) with Properties 1 to 5, an html5ever test and `scripts/browser-smoke.sh`. Found a design error: `\<` does not hide `</script` from the HTML tokenizer, so the escape now sits after the `<` (`<\/`, `<\!`); requirements 5.4/5.8 and design corrected. Headless Chrome and Firefox (sandbox env vars needed) both read all 256 bytes and the hard sequences: OK. Edge and a real mounted Disk stay PENDING HUMAN. Correction to the task 2 line: the corpus has 72 lines, not 73.
- 21:54 Task 4 (Fine_Split): survey first (science 55 chapters with 0/12/25/16/2 sub-sections for 0/1/2/3/4, maths 96 chapters all with exactly 1, so maths stays at 96); then `Granularity`, `ingest_with` and the fine walker in `ingest.rs`; Property 6 + 6 fixture tests; real data: Science 169, Maths 96 Fine_Sections, joined text equals chapter text. Baseline guard identical.
- Note: Kiro Crew does not enforce agent tool limits. The reviewer's no-write rule is instructions plus allowed and denied shell lists.

Add an entry for every Kiro run that changes code, specs or results.
