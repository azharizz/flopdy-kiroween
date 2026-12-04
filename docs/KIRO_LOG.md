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
- Note: Kiro Crew does not enforce agent tool limits. The reviewer's no-write rule is instructions plus allowed and denied shell lists.

Add an entry for every Kiro run that changes code, specs or results.
