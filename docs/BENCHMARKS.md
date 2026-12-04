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


## Iteration 3: pictures (`3b`, `3c`)

Spec: `.kiro/specs/pictures/`. Only pictures changed: Figures of a few flat colours are Drawings (palette picture up to 640 px, one shared context-mixing model per Disk); other Figures are AVIF made by `avifenc -s 2 -q 32 --yuv 420 -d 8 -a tune=iq` at 320 px, split at the final `mdat` box, with all headers as one Codec stream. `3a` skipped: it would be `2a` again, because both new parts need decoder code the browser does not have. `baseline`, `2a`, `2b`, `2c` were not changed (`reader/open.html` untouched; `2b` embeds the frozen `reader/reader-it2.wasm`). Warm cache for the old settings; the new AVIF settings were encoded once during the first `3b` run. Run: `RAYON_NUM_THREADS=2 flopdy bench ../data/extracted ../data/out-it3b 3b` (and `3c`). "Figures KB" holds all Figures: Drawings, AVIF Picture data and the Header stream.

### `3b` (Carried reader, `OPEN.HTM`)

| Disk | Reserve | Sections | Words | Figures | Drawings | Formulas | Formulas (as text) | Reader KB | Text KB | Figures KB | Header stream KB | Formulas KB | Used / budget KB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| science | 10% Reserve held back | 59/169 | 75524 | 373 | 15 | 0 | 0 | 47.0 | 91.2 | 1058.0 | 2.8 | 0.0 | 1196.5 / 1281.0 |
| science | 0% (whole disk) | 66/169 | 84654 | 440 | 16 | 0 | 0 | 50.6 | 102.2 | 1269.9 | 3.2 | 0.0 | 1423.0 / 1423.5 |
| maths | 10% Reserve held back | 73/96 | 78127 | 668 | 573 | 7408 | 250 | 48.0 | 75.9 | 560.7 | 1.0 | 583.6 | 1268.5 / 1281.0 |
| maths | 0% (whole disk) | 81/96 | 86767 | 780 | 668 | 7895 | 250 | 50.3 | 83.6 | 646.2 | 1.2 | 631.3 | 1411.5 / 1423.5 |
science / 10% Reserve held back: first Section not fitted: Animal types; Formula uses shown: 0; Formulas as text: 0 (0 distinct LaTeX strings); Escape_Key 217, escape overhead 18620 B (1.56%); Codec 93440 B, zopfli 132462 B, ratio 0.705; Drawings: 15, Header stream 2879 B
science / 0% (whole disk): first Section not fitted: Food chains; Formula uses shown: 0; Formulas as text: 0 (0 distinct LaTeX strings); Escape_Key 48, escape overhead 22192 B (1.56%); Codec 104609 B, zopfli 149717 B, ratio 0.699; Drawings: 16, Header stream 3319 B
maths / 10% Reserve held back: first Section not fitted: 10-statistics-06; Formula uses shown: 13887; Formulas as text: 250 (245 distinct LaTeX strings); Escape_Key 111, escape overhead 19624 B (1.55%); Codec 77690 B, zopfli 120530 B, ratio 0.645; Drawings: 573, Header stream 1075 B
maths / 0% (whole disk): first Section not fitted: 13.2 Right prisms and cylinders; Formula uses shown: 14865; Formulas as text: 250 (245 distinct LaTeX strings); Escape_Key 111, escape overhead 21855 B (1.55%); Codec 85626 B, zopfli 134109 B, ratio 0.638; Drawings: 668, Header stream 1215 B

### `3c` (Installed reader, `DATA.FLP`)

| Disk | Reserve | Sections | Words | Figures | Drawings | Formulas | Formulas (as text) | Reader KB | Text KB | Figures KB | Header stream KB | Formulas KB | Used / budget KB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| science | 10% Reserve held back | 61/169 | 77758 | 397 | 15 | 0 | 0 | 0.8 | 94.2 | 1138.7 | 3.0 | 0.0 | 1234.0 / 1281.0 |
| science | 0% (whole disk) | 71/169 | 87231 | 445 | 16 | 0 | 0 | 0.9 | 105.1 | 1282.6 | 3.3 | 0.0 | 1389.0 / 1423.5 |
| maths | 10% Reserve held back | 76/96 | 83154 | 701 | 594 | 7626 | 250 | 0.8 | 80.2 | 592.4 | 1.1 | 602.7 | 1276.5 / 1281.0 |
| maths | 0% (whole disk) | 82/96 | 88129 | 821 | 706 | 7935 | 250 | 0.9 | 84.8 | 677.2 | 1.2 | 641.0 | 1404.0 / 1423.5 |
science / 10% Reserve held back: first Section not fitted: Skeletons of vertebrates; Formula uses shown: 0; Formulas as text: 0 (0 distinct LaTeX strings); Codec 96470 B, zopfli 137077 B, ratio 0.704; Drawings: 15, Header stream 3028 B
science / 0% (whole disk): first Section not fitted: Plant life cycles; Formula uses shown: 0; Formulas as text: 0 (0 distinct LaTeX strings); Codec 107670 B, zopfli 154336 B, ratio 0.698; Drawings: 16, Header stream 3357 B
maths / 10% Reserve held back: first Section not fitted: 11-trigonometry-02; Formula uses shown: 14359; Formulas as text: 250 (245 distinct LaTeX strings); Codec 82123 B, zopfli 128079 B, ratio 0.641; Drawings: 594, Header stream 1175 B
maths / 0% (whole disk): first Section not fitted: 13.3 Right pyramids, right cones and spheres; Formula uses shown: 14930; Formulas as text: 250 (245 distinct LaTeX strings); Codec 86814 B, zopfli 135964 B, ratio 0.639; Drawings: 706, Header stream 1223 B

### Against the prototype targets (10% Reserve, recorded, not pass or fail)

| Item | Target | `3b` here | `3c` here |
|---|---|---|---|
| Science words / Figures (Drawings) | ~78,000 / 396 (19) | 75,524 / 373 (15) | 77,758 / 397 (15) |
| Maths words / Figures (Drawings) | ~88,000 / 815 (738) | 78,127 / 668 (573) | 83,154 / 701 (594) |
| Maths Formulas | 7,930 | 7,408 | 7,626 |
| Maths Sections `3c` | 83/96 | | 76/96 |

The targets are not met on maths. The Drawings cost about 0.93 KB each (955 maths Drawings: 891,404 B in one stream, 1,001,027 B coded one by one), close to the 0.9 KB target. The gap sits in the Formula Bitmap_Stream of Iteration 2, which costs about 80 B per Formula here against 62 B in the prototype (see Iteration 2, "Cost of an unread Formula"); Formulas were out of scope. Reader KB of `3b` includes the escape overhead (1.55%) and the decoder (`reader/reader.wasm` is 42,901 B raw, was 32,097).

### Checks

| Check | Result |
|---|---|
| `cargo test --workspace` (once) | passed: flopdy 128, codec 8 + 5 + 7 + 4, reader-wasm 4, integration tests |
| `open3.html` in Node with the real wasm (`pack_3_open3_page_in_node_with_the_real_wasm`): text, then Formula bitmaps, Drawings and joined AVIF in the background, each byte-identical to the native decode | passed |
| Real `3b` maths 10% `OPEN.HTM` in headless Google Chrome (`--dump-dom`, 60 s virtual time) | passed: 73 Section buttons, the first Section text shown, no error message. Pictures of the first Section were not inspected by eye. |
| `baseline` guard (`sh scripts/baseline-guard.sh`) after tasks 2 and 3 | identical |
| `2b`, `2c` image hashes and a second run of `3b`, `3c` | not run (skipped on request; the reviewer checks them). Determinism rests on the unit tests and the code having no clock or unordered output. |
| Cold-cache timing | not measured |
| Pictures seen in a real browser on a mounted Disk (Chrome, Edge, Firefox), `flopdy read` page of a `3c` file | PENDING HUMAN |
| `fsck.fat -n`, OS mount | PENDING HUMAN |

Known limit: the page decodes pictures in book order, so a Section far ahead of the decoder shows placeholders until its turn comes.

### Iteration 3, after "Bitmap model: wider glyph context" (maths, 10% Reserve)

The Formula bitmap model of `3b` and `3c` got a wider context (version 2 of the Bitmap_Stream, first byte 2: the near template of 16 pixels as before, the wide one grows from 33 to 51 pixels hashed into 2^22 slots; the mixer and counters are unchanged). `2b` and `2c` still write and read version 1 (`reader/reader-it2.wasm`), so their outputs are unchanged by construction; `reader/reader.wasm` is now 43,996 B raw. Measured with `FLOPDY_ONLY=maths-r10` (only that Disk and Reserve), warm cache, `RAYON_NUM_THREADS=2`.

| Pipeline | Sections | Words | Figures | Drawings | Formulas | Formulas KB | Bytes per unread Formula (before, after) | Used / budget KB |
|---|---|---|---|---|---|---|---|---|
| `3b` before | 73/96 | 78,127 | 668 | 573 | 7,408 | 583.6 | 83.5 | 1268.5 / 1281.0 |
| `3b` after | 81/96 | 86,767 | 780 | 668 | 7,895 | 502.0 | 67.2 | 1280.5 / 1281.0 |
| `3c` before | 76/96 | 83,154 | 701 | 594 | 7,626 | 602.7 | 83.7 | 1276.5 / 1281.0 |
| `3c` after | 82/96 | 88,129 | 821 | 706 | 7,935 | 509.4 | 67.9 | 1272.5 / 1281.0 |

Bytes per unread Formula = Formulas KB x 1024 / (Formulas minus the 250 carried as text). Targets for maths: `3b` about 88,000 words, 815 Figures, 7,930 Formulas; `3c` 83/96 Sections. `3c` now reaches 88,129 words and 821 Figures (82/96 Sections); `3b` is 1.4% short on words. Science rows above are from before this change. Checks: `cargo test -p flopdy -p flopdy-codec -p reader-wasm` passed (the Node check of the real wasm, the `2b` page with the real wasm and the version 1 stream tests included). The image hashes of `2b` and `2c` were not re-run; the reviewer checks them.

### Iteration 3, after the full Formula cache (Iteration 4 task 0; 3b maths, 10% Reserve)

`formulas/gr10-maths.tsv` grew from 250 to 8,364 readings, and `Latex_Check` gained a wide form for the notation they use (see `.kiro/specs/post-office/design.md`). 2,457 readings the narrow check rejected now travel as text instead of as pictures; any the wide check still rejects stay pictures.

| Pipeline | Sections | Words | Figures (Drawings) | Formulas (as text) | Formulas KB | Used / budget KB |
|---|---|---|---|---|---|---|
| `3b` maths 10% | 96/96 | 102,587 | 995 (860) | 8,561 (8,364) | 28.2 | 1072.5 / 1281.0 |

The whole maths book now fits with 208 KB to spare: Formulas as text cost about 20 B each (text, shared by the Codec) against about 67 B as a bitmap. Formula pictures drop to 28.2 KB (197 Formulas stay pictures). Science is unchanged.
