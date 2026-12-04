# Benchmarks

Each Iteration adds its own section below. Do not edit an earlier section; add a new `## Iteration N` section (or a new column table inside it).

## Iteration 1: baseline

- Pipeline: `baseline` (book order, zopfli gzip text, stop at the first Section that does not fit).
- Cluster_Budget: "10% Reserve held back" = 2,562 clusters (1,311,744 bytes). "0% (whole disk)" = 2,847 clusters (1,457,664 bytes).
- Figure settings: AVIF, longest side 320 px, never enlarged, quality 35, speed 4. Formulas: 8-bit greyscale PNG.
- Section rule: one Section per chapter (each `<div class="section">` with an `h1`, or the whole spine document when it has none). Science_Disk 55 Sections, Maths_Disk 96.
- Date of run: 2026-12-04 (macOS, Apple M1 Pro, rustc 1.94.0, commit `00603ef`, after the chapter fix `ea209cc`).
- Command:

```sh
cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1
```

### Bench_Table

| Disk | Reserve | Sections | Words | Figures | Formulas | Reader KB | Text KB | Figures KB | Formulas KB | Used / budget KB |
|---|---|---|---|---|---|---|---|---|---|---|
| science | 10% Reserve held back | 15/55 | 50694 | 238 | 0 | 13.5 | 129.6 | 937.4 | 0.0 | 1146.0 / 1281.0 |
| science | 0% (whole disk) | 18/55 | 62075 | 289 | 0 | 15.4 | 156.2 | 1124.4 | 0.0 | 1376.0 / 1423.5 |
| maths | 10% Reserve held back | 7/96 | 5584 | 7 | 822 | 33.7 | 11.9 | 13.0 | 767.0 | 1049.5 / 1281.0 |
| maths | 0% (whole disk) | 9/96 | 6229 | 7 | 1014 | 40.4 | 13.8 | 13.0 | 1069.6 | 1413.0 / 1423.5 |

Formulas counts distinct Formulas: a Formula shown more than once is stored once and counted once (since commit "Bench: count distinct Formulas"). Formula uses shown, printed by `flopdy bench` in the note lines: maths 1,091 (10%) and 1,310 (0%). Words and Figures count uses in packed Sections. Figures KB and Formulas KB count each picture once (in the Section that first uses it). Stored pictures: science 238 and 288, maths 828 and 1,020.

### First Section not fitted

| Disk | Reserve | First Section not fitted |
|---|---|---|
| science | 10% Reserve held back | The solar system |
| science | 0% (whole disk) | Systems to explore the Moon and Mars |
| maths | 10% Reserve held back | 1.8 Simplification of fractions |
| maths | 0% (whole disk) | 01-algebraic-expressions-09 (a spine document with no `h1`/`h2`, titled with its file stem) |

With whole chapters as Sections, the 10% runs stop 135 KB (science) and 231.5 KB (maths) under budget: the next chapter is larger than what is left, and the baseline never skips ahead.

### Sizes in bytes

| Item | Bytes |
|---|---|
| Reader_Code, science 10% | 13,809 |
| Reader_Code, science 0% | 15,801 |
| Reader_Code, maths 10% | 34,541 |
| Reader_Code, maths 0% | 41,404 |
| Builtin_Reader_Template (`reader/builtin.html`, limit 51,200) | 4,590 |
| Reader_Wasm `reader_wasm.wasm` | 30,392 |

Reader_Code is `OPEN.HTM` minus the Embedded_Text. It includes the template, the Picture_Index and the Section list, so it grows with the number of Sections and pictures. The `.wasm` size comes from `wc -c target/wasm32-unknown-unknown/release/reader_wasm.wasm` and is not part of the baseline Pack.

### Checks

| Check | Result |
|---|---|
| Two runs, same inputs: SHA-1 of the four images (`shasum`) | identical |
| Two runs: printed table | identical |
| Read-back with `fatfs` (`cargo test -p flopdy --release real_images_read_back -- --ignored`): 1,474,560 bytes, boot signature 0x55AA, root holds only `OPEN.HTM` and `I/`, pictures numbered 0..n-1 with PNG or AVIF headers, used clusters equal the model and are within budget | pass for all four images |
| `fsck.fat -n` on each image | PENDING HUMAN (needs `dosfstools`, Linux or Docker) |
| Mount in macOS, Windows and Linux | PENDING HUMAN |
| Open `OPEN.HTM` in Chrome, Edge and Firefox (Section list, text, AVIF and PNG pictures from `file://`) | PENDING HUMAN |

Image hashes (SHA-1):

```
72e80ca3af32377f7ee40a1e9c9c13595ebaaec3  maths-r00.img
ac082655ab74b6bcdb6db04de92dccf36d9e94a9  maths-r10.img
7f150de62af055c177ef8178cda9ac973a5621b1  science-r00.img
c34c0919161c71c7794a330101a0a2ba3e9d10ae  science-r10.img
```

### Correction (2026-12-04)

The first run split a Section at every `h1` and `h2` (595 science and 870 maths Sections). That cut chapters into fragments: "Write the final answer" is a heading inside a worked example, and both maths rows stopped on it with the same result (89/870). The Ingester now packs one Section per chapter (commit `ea209cc`); the tables above replace the first run's numbers.
