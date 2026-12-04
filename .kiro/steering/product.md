---
inclusion: always
---
# Product: Flopdy

Flopdy carries school content to places with no internet, on a 3.5" floppy disk (1.44 MB).
Teachers ask for what their class needs; a connected computer in town packs the answer onto
the disk; a carrier brings it back. Full story: `docs/PLAN.md`, `docs/RESEARCH.md`, `docs/REALITY.md`.
Terms (Disk, Reserve, Pack, Section, Formula, Figure, Readable floor, Content per disk, Iteration,
Benchmark disks) mean exactly what `GLOSSARY.md` says. Use them, and only in that sense.

The work is a series of Iterations. Each one is a full pipeline, built and measured on both
Benchmark disks. Results go in `docs/BENCHMARKS.md`; a later Iteration appends, never rewrites.

## Rules that never bend

1. **The textbook's words are never changed.** Wording is exact: decoded text must be
   byte-identical to the ingested text. No summarising, rewording, translating or "cleaning up"
   to save space. Structure stays clean and every Figure stays understandable (the Readable floor).
2. **Every byte on the disk must earn its place.** A byte spent on reader code, padding,
   metadata or a file name is a byte of textbook a child cannot read. Any change that adds bytes
   to every Disk says how many and what content it displaces. Sizes are measured on a real FAT12
   image, never guessed from file lengths.
3. **The disk opens with nothing installed.** `OPEN.HTM` works from the mounted Disk in an
   ordinary browser (Chrome, Edge, Firefox): no network, no install, no external script, font
   or style. A Carried reader must bring its own decoder on the Disk.

When a rule and a size win conflict, the rule wins.
