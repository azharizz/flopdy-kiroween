# Benchmarks

Each Iteration adds its own section below. Do not edit an earlier section; add a new `## Iteration N` section (or a new column table inside it).

## Iteration 1: baseline

- Pipeline: `baseline` (book order, zopfli gzip text, stop at the first Section that does not fit).
- Cluster_Budget: "10% Reserve held back" = 2,562 clusters (1,311,744 bytes). "0% (whole disk)" = 2,847 clusters (1,457,664 bytes).
- Figure settings: AVIF, longest side 320 px, never enlarged, quality 35, speed 4. Formulas: 8-bit greyscale PNG.
- Date of run: 2026-12-04 (macOS, Apple M1 Pro, rustc 1.94.0, commit `708765d` plus the bench read-back test).
- Command:

```sh
cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1
```

### Bench_Table

| Disk | Reserve | Sections | Words | Figures | Formulas | Reader KB | Text KB | Figures KB | Formulas KB | Used / budget KB |
|---|---|---|---|---|---|---|---|---|---|---|
| science | 10% Reserve held back | 157/595 | 53825 | 254 | 0 | 30.2 | 179.0 | 998.5 | 0.0 | 1277.0 / 1281.0 |
| science | 0% (whole disk) | 177/595 | 60307 | 284 | 0 | 33.6 | 200.3 | 1110.1 | 0.0 | 1422.0 / 1423.5 |
| maths | 10% Reserve held back | 89/870 | 5815 | 7 | 1118 | 42.2 | 21.5 | 13.0 | 790.5 | 1099.5 / 1281.0 |
| maths | 0% (whole disk) | 89/870 | 5815 | 7 | 1118 | 42.2 | 21.5 | 13.0 | 790.5 | 1099.5 / 1423.5 |

Words, Figures and Formulas count uses in packed Sections. Figures KB and Formulas KB count each picture once (in the Section that first uses it). Maths has 1,118 Formula uses but 855 stored pictures.

### First Section not fitted

| Disk | Reserve | First Section not fitted |
|---|---|---|
| science | 10% Reserve held back | crust, mantle, core |
| science | 0% (whole disk) | Make a model of the Earth revolving around the Sun |
| maths | 10% Reserve held back | Write the final answer |
| maths | 0% (whole disk) | Write the final answer |

The maths disk stops with 1,099.5 of 1,281.0 KB used: the next Section (with its pictures) needs more than the 181.5 KB left, and the baseline never skips ahead.

### Sizes in bytes

| Item | Bytes |
|---|---|
| Reader_Code, science 10% | 30,916 |
| Reader_Code, science 0% | 34,455 |
| Reader_Code, maths (both) | 43,171 |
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
1f55470df4315333c1354570d2c334bb1fbcda74  maths-r00.img
1f55470df4315333c1354570d2c334bb1fbcda74  maths-r10.img
f15bcde123139cc5b0e62348f3765c7c64c988dc  science-r00.img
fa9eff492654023c630c7278f58b230c8543b17c  science-r10.img
```
