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

## Iteration 2: self-opening disk

- Pipelines: `2a` (Built-in reader: `OPEN.HTM`, text as zopfli gzip, unread Formulas as 1-bit PNG), `2b` (Carried reader: `OPEN.HTM`, text as Codec stream, unread Formulas as one Bitmap_Stream, a WASM decoder inside the page) and `2c` (Installed reader: `DATA.FLP`, same Codec data, no page). Each writes the whole Pack as one file. The `baseline` stays as it was (its four images are identical to Iteration 1, see Checks).
- Cluster_Budget: "10% Reserve held back" = 2,562 clusters (1,311,744 bytes). "0% (whole disk)" = 2,847 clusters (1,457,664 bytes).
- Sections: Fine Sections (the sub-sections of a chapter are Sections of their own). Science_Disk 169 Sections (55 chapters), Maths_Disk 96 (every maths chapter has exactly one sub-section, so none is split). The first Section that does not fit stops the Pack; nothing later is taken.
- Figures: unchanged (AVIF, longest side 320 px, quality 35, speed 4). Formulas whose picture name (file stem) is in `formulas/gr10-maths.tsv` and whose LaTeX the Latex_Check accepts travel as text (250 pictures, 245 distinct LaTeX strings; all 250 lines are accepted). Every other Formula is a pure black-and-white bitmap (ink below grey 140, full height, empty side columns dropped).
- Date of run: 2026-12-04 (macOS, Apple M1 Pro, rustc 1.94.0). Code at commit `79fcc93` (the `2a` and `2c` images were made at `35a8ef3`, which differs only by the `2b`-side fix described under Checks). `RAYON_NUM_THREADS=2`, warm picture cache `../data/cache`.
- Commands (one Pipeline at a time, each run twice into a second folder):

```sh
cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it2a 2a    # also 2b, 2c; again: out-it2a-again
```

### Bench_Table_V2

Pipeline `2a`:

| Disk | Reserve | Sections | Words | Figures | Formulas | Formulas (as text) | Reader KB | Text KB | Figures KB | Formulas KB | Used / budget KB |
|---|---|---|---|---|---|---|---|---|---|---|---|
| science | 10% Reserve held back | 53/169 | 63687 | 293 | 0 | 0 | 28.2 | 108.2 | 1143.0 | 0.0 | 1279.5 / 1281.0 |
| science | 0% (whole disk) | 55/169 | 67489 | 316 | 0 | 0 | 29.5 | 114.2 | 1226.8 | 0.0 | 1371.0 / 1423.5 |
| maths | 10% Reserve held back | 26/96 | 17303 | 37 | 2792 | 250 | 30.3 | 32.5 | 64.5 | 1091.0 | 1218.5 / 1281.0 |
| maths | 0% (whole disk) | 28/96 | 18144 | 62 | 2894 | 250 | 30.8 | 33.8 | 89.9 | 1128.8 | 1283.5 / 1423.5 |

Pipeline `2b`:

| Disk | Reserve | Sections | Words | Figures | Formulas | Formulas (as text) | Reader KB | Text KB | Figures KB | Formulas KB | Used / budget KB |
|---|---|---|---|---|---|---|---|---|---|---|---|
| science | 10% Reserve held back | 54/169 | 63827 | 295 | 0 | 0 | 41.5 | 77.2 | 1152.7 | 0.0 | 1271.5 / 1281.0 |
| science | 0% (whole disk) | 57/169 | 70858 | 327 | 0 | 0 | 43.5 | 85.1 | 1276.9 | 0.0 | 1406.0 / 1423.5 |
| maths | 10% Reserve held back | 51/96 | 47900 | 455 | 5446 | 250 | 40.7 | 50.0 | 748.7 | 417.1 | 1256.5 / 1281.0 |
| maths | 0% (whole disk) | 54/96 | 51920 | 549 | 5751 | 250 | 43.0 | 53.0 | 883.2 | 437.7 | 1417.0 / 1423.5 |

Pipeline `2c`:

| Disk | Reserve | Sections | Words | Figures | Formulas | Formulas (as text) | Reader KB | Text KB | Figures KB | Formulas KB | Used / budget KB |
|---|---|---|---|---|---|---|---|---|---|---|---|
| science | 10% Reserve held back | 54/169 | 63827 | 295 | 0 | 0 | 0.6 | 77.2 | 1152.7 | 0.0 | 1231.0 / 1281.0 |
| science | 0% (whole disk) | 57/169 | 70858 | 327 | 0 | 0 | 0.6 | 85.1 | 1276.9 | 0.0 | 1363.0 / 1423.5 |
| maths | 10% Reserve held back | 53/96 | 49585 | 489 | 5566 | 250 | 1.0 | 51.2 | 799.6 | 423.8 | 1276.0 / 1281.0 |
| maths | 0% (whole disk) | 55/96 | 52651 | 559 | 5768 | 250 | 1.1 | 53.7 | 924.5 | 438.1 | 1417.5 / 1423.5 |

Formulas counts distinct Formula pictures of the packed Sections, whether carried as text or as bitmap. Formulas KB is the sum of the 1-bit PNGs (`2a`) or the length of the Bitmap_Stream (`2b`, `2c`). Reader KB is the file length minus Text, Figures and Formulas KB: the page code, the Container header, the carried Decoder_Wasm (`2b`) and the escape overhead. Figures were encoded once and taken from the warm cache.

### First Section not fitted

| Disk | Reserve | `2a` | `2b` | `2c` |
|---|---|---|---|---|
| science | 10% Reserve held back | Vehicles used on the Moon | Design and make a vehicle to collect Moon rocks | Design and make a vehicle to collect Moon rocks |
| science | 0% (whole disk) | Systems for looking into Space | Many different plants and animals | Many different plants and animals |
| maths | 10% Reserve held back | 4.7 Solving linear inequalities | 7.4 The mid-point theorem | 07-euclidean-geometry-05 (a Section with no heading, titled with its file stem) |
| maths | 0% (whole disk) | 04-equations-and-inequalities-08 (file stem) | Chapter 8: Analytical geometry | 8.2 Distance between two points |

At 10% the `2a` Maths Disk stops 62.5 KB under budget (1,218.5 of 1,281.0 KB): the next Section is larger than what is left.

### Comparison with the baseline (10% Reserve)

| Disk | Pipeline | Sections | Words | Figures | Formulas |
|---|---|---|---|---|---|
| science | baseline | 15/55 | 50,694 | 238 | 0 |
| science | `2a` | 53/169 | 63,687 | 293 | 0 |
| science | `2b` | 54/169 | 63,827 | 295 | 0 |
| science | `2c` | 54/169 | 63,827 | 295 | 0 |
| maths | baseline | 7/96 | 5,584 | 7 | 822 |
| maths | `2a` | 26/96 | 17,303 | 37 | 2,792 |
| maths | `2b` | 51/96 | 47,900 | 455 | 5,446 |
| maths | `2c` | 53/96 | 49,585 | 489 | 5,566 |

### Reference numbers of the earlier prototype

These are targets, not pass or fail.

| Target (10% Reserve) | Measured | Why it differs |
|---|---|---|
| `2b` science about 64,000 Words, 294 Figures | 63,827 Words, 295 Figures | within 0.3% |
| `2b` maths about 50,000 Words, 485 Figures, 5,561 Formulas (245 as text) | 47,900 Words, 455 Figures, 5,446 Formulas (250 as text, 245 distinct LaTeX strings) | 4% fewer Words. `2b` pays 40.7 KB of Reader KB (3.2% of the budget): page code 10.1 KB, carried Decoder_Wasm 13.0 KB, escape overhead 17.7 KB. `2c`, which carries no page, gets 49,585 Words, 489 Figures, 5,566 Formulas: within 1% of the target. The "250 as text" counts pictures; the prototype counted distinct LaTeX strings (245). |
| Codec about 30% under max gzip | ratio 0.712 (science) and 0.652 (maths), i.e. 28.8% and 34.8% under, on the Text_Stream of the 10% Pack; 0.708 and 0.648 at 0% | the first Codec (`FCM1`) gave 0.759 and 0.767 and was extended, see below |

### Codec against zopfli gzip (requirement 7.3)

Text_Stream of the 10% Reserve Pack of `2b`, bytes:

| Disk | Codec | zopfli gzip | Ratio |
|---|---|---|---|
| science | 79,075 | 111,066 | 0.712 |
| maths | 51,160 | 78,464 | 0.652 |

The gate (at most 0.75) passed, after the model was extended (2^22-slot tables, a word-pair context, a sparse context, a match model and a second mixer; stream magic `FCM2`). The first measurement, before the extension, was 0.759 (science) and 0.767 (maths) on the first 400,000 bytes of each Disk's Text_Stream. Steps are in `design.md`, "Implementation notes: task 5". The decoder uses about 94 MB of memory (64 MB of tables).

### Cost of an unread Formula

Maths Disk, 10% Reserve, bytes per distinct Formula picture carried as a picture:

| Carrier | Bytes per Formula | Prototype reference |
|---|---|---|
| Bitmap_Stream (`2b`, `2c`; 5,316 pictures, 75.1 million pixels, 423.8 KB in `2c`) | 82 | 62 |
| 1-bit PNG (`2a`; 2,542 pictures, 1,091.0 KB) | 439 | 466 |
| Iteration 1 greyscale PNG (baseline; 822 pictures, 767.0 KB) | 955 | 930 |

### Sizes in bytes

| Item | Bytes |
|---|---|
| Open_Template `reader/open.html` (a report line, no limit) | 10,125 |
| Page code of `OPEN.HTM` without payload, `2a` (Carried_Block removed), maths 10% | 9,314 |
| Page code of `OPEN.HTM` without payload, `2b`, maths 10% | 10,077 |
| Decoder_Wasm `reader/reader.wasm`, raw (target 25,000: not met) | 32,097 |
| Decoder_Wasm as carried (zopfli deflate-raw) | 13,023 |
| Escape overhead, `2a` maths 10% | 16,720 (1.37% of the 1,221,589-byte Payload) |
| Escape overhead, `2b` maths 10% | 17,651 (1.40% of the 1,258,879-byte Payload) |
| Escape overhead, all eight `OPEN.HTM` runs | 1.32% to 1.48% (limit 2.0%) |

The Decoder_Wasm stays above its target because the standard library's panic and formatting code is linked in; `lto = "fat"` made it 186 bytes larger. Not pursued.

### Native and browser decoding

| Item | Value |
|---|---|
| `flopdy read` of the maths 10% `DATA.FLP` (1,306,214 bytes) | 5.96 s, 235 MB peak memory |
| Decoder_Wasm in Node, maths 10%: text | 0.66 s |
| Decoder_Wasm in Node, maths 10%: 5,316 bitmaps (10.4 MB of BMP) | 7.5 s, 94 MB of WASM memory |
| `flopdy bench` peak memory (`RAYON_NUM_THREADS=2`) | `2a` 211 MB, `2b` 565 MB, `2c` 540 MB |
| Wall time of a bench run (warm cache) | `2a` 185 s and 227 s, `2b` 79 s, `2c` 69 s |
| Cold-cache timing (no encoded pictures cached) | not measured |

### Checks

| Check | Result |
|---|---|
| Baseline images against Iteration 1 (`sh scripts/baseline-guard.sh`, and the ignored test `bench_real_baseline_hashes_equal_iteration_1`) | identical (four SHA-1 values above) |
| Two runs of `2a`, `2b`, `2c` (second folder `out-it2*-again`): SHA-1 of all four images and the printed table | identical for all three |
| Read-back with `fatfs` of all 12 images (`cargo test -p flopdy --release bench_real_ -- --ignored`): 1,474,560 bytes, boot signature, one root file (`OPEN.HTM` or `DATA.FLP`), no directory, used clusters equal the model and within budget, 285 or more clusters free at 10% | passed |
| `OPEN.HTM` of every `2a` and `2b` image run through `open_check.js` in Node (page code with V8 and the windows-1252 `TextDecoder`: payload, Container, text, pictures; for `2b` the real Decoder_Wasm) | passed, 8 pages |
| Real `OPEN.HTM` of `2a` and `2b` (maths 10%) opened in headless Google Chrome 158 (`--dump-dom`): the Section list was built (26 and 51 buttons), no error message | passed |
| One page with all 256 byte values and `</script`, `<!--`, `${`, CR, NUL in headless Chrome and Firefox (`scripts/browser-smoke.sh`) | passed in both, including the five bytes windows-1252 leaves undefined |
| `flopdy read` of a `2c` file: Codec text and pictures equal to the Packer's | passed (unit tests); the page written for the real maths 10% `DATA.FLP` was not opened in a browser (PENDING HUMAN) |
| Cold-cache bench (no encoded pictures cached) | not run: cold-cache timing not measured |
| `fsck.fat -n` on each image | PENDING HUMAN (needs `dosfstools`, Linux or Docker) |
| Mount in macOS, Windows and Linux | PENDING HUMAN |

Minimum browsers for `OPEN.HTM` (`DecompressionStream` with `gzip` and `deflate-raw`, MathML Core, `TextDecoder("windows-1252")`): Chrome and Edge 109, Firefox 113. Safari is not covered.

### Found while running

The first `2b` page opened in headless Chrome showed "decoder error 5": the Bitmap_Stream limit of 2^24 pixels in total was below the real Maths Disk (75,139,156 pixels). The limit is now 2^28, `reader/reader.wasm` was rebuilt and the `2b` images were made again (the numbers above are from the second run). `flopdy read` first took 160 s because zopfli spends about 25 ms per tiny PNG; read pages use stored 1-bit PNGs now. Details: `design.md`, "Found in task 13".

### PENDING HUMAN

- Open `OPEN.HTM` of `2a` and `2b` from a mounted Disk in Chrome, Edge and Firefox and look at the text, Figures, MathML and bitmaps (only headless Chrome from a file and the Node checks ran).
- Open the page that `flopdy read` writes for `2c` in a browser.
- `fsck.fat -n` on all images; mount on macOS, Windows and Linux.
- Look at all 250 readings in the page made by `cargo run -p flopdy --release --example mathcheck -- formulas/gr10-maths.tsv target/tmp/math.html` (the first 42 were looked at in a screenshot and looked right).
- Look at 20 unread Formulas of each kind as bitmaps (Readable floor).
- The five undefined windows-1252 bytes in Edge and in a real mounted-Disk open (headless Chrome and Firefox passed).

Image hashes (SHA-1), 10% Reserve, for the record:

```
a1e77ea3c278deaf1445266430cb3e376a74b7e2  2a science-r10.img
a549a6174bf4a8599f65f1ef71a14ae7d6fd3fe1  2a maths-r10.img
281baa72d10a9dda8b61f25c8edf27305d5b806f  2b science-r10.img
0b0ac1b0523b815ad37ad0484e3bf8e310d3a798  2b maths-r10.img
f6187929ad3d717ed51c679de1ebcaa8e2cc239b  2c science-r10.img
bb04e830bdc53ffe32f219643a3b5c742c500d7c  2c maths-r10.img
```

Note (review fix, Iteration 2): in the "first Section not fitted" notes, a title that is a bare file stem prints without the "<book> · " prefix. The Section is the same; only the label is shorter.
