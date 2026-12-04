# Design Document

## Overview

Iteration 1 builds the baseline pipeline of Flopdy and measures Content per disk on the two Benchmark disks under two Reserve settings. The pipeline:

1. reads the extracted Siyavula ePubs (`../data/extracted/<Book>/`) into Sections, Figures and Formulas, in spine order;
2. compresses each Section's text with zopfli gzip and base64-encodes it;
3. encodes Figures as AVIF (longest side 320 px, quality 35) and Formulas as greyscale PNG;
4. packs whole Sections in book order into an `OPEN.HTM` reader file plus a numbered picture directory `I/`, counting the budget in real FAT12 clusters;
5. writes a 1,474,560-byte FAT12 image per pack run, and prints the Bench_Table.

Besides the baseline, the Iteration delivers a pure-integer context-mixing text codec (built and tested, not used by the baseline), a WASM decoder skeleton for it, the Formula cache file with a tested parser and printer, and the Built-in reader template.

The design follows `docs/RESEARCH.md` §6.2, §6.5 and §6.9: gateway-side zopfli and AVIF encoding, browser-side decoding with `DecompressionStream`, `OPEN.HTM` as the self-opening reader (≤ 50 KB), and plain `extern "C"` WASM with no `wasm-bindgen` to keep decoder cost small. Where requirements leave a choice open, the choice and its alternatives are in "Decisions and Alternatives".

Research summary that shaped the design:

- The `fatfs` crate formats and writes FAT12 on any `Read + Write + Seek` stream, so an in-memory `Cursor<Vec<u8>>` is enough, and `FileSystem::stats()` reports total and free clusters. With the `chrono` feature off it uses a null time provider, which gives byte-identical images.
- `zopfli` (pure Rust) writes gzip. `DecompressionStream('gzip')` is built into Chrome, Edge and Firefox.
- `ravif` (rav1e) encodes AVIF; `image` decodes JPEG/PNG, resizes (Lanczos3) and writes PNG.
- `scraper` (html5ever) parses the ePub XHTML tolerantly; `roxmltree` reads the OPF.

## Architecture

```mermaid
flowchart LR
    EX[../data/extracted/Book/OPS] --> ING[ingest.rs]
    ING -->|Sections| PACK[pack.rs]
    ING -->|picture paths| IMG[img.rs]
    CACHE[(../data/cache)] <--> IMG
    IMG -->|AVIF / PNG bytes| PACK
    TPL[reader/builtin.html] --> PACK
    PACK -->|"Pack files + stats"| FAT[fat.rs]
    FAT --> IMGF[(science-r10.img etc.)]
    PACK --> BENCH[bench.rs: Bench_Table]
    CODEC[crates/codec] -.not used by baseline.-> WASM[crates/reader-wasm]
    FC[formulas/gr10-maths.tsv] -.parser/printer only.-> FCM[formula_cache.rs]
```

Workspace layout:

```
Cargo.toml                     workspace, [profile.test] opt-level = 3
crates/codec/                  flopdy-codec  (lib + examples cm, enc)
crates/flopdy/                 binary flopdy: main.rs, ingest.rs, img.rs, pack.rs,
                               fat.rs, formula_cache.rs, bench.rs
crates/reader-wasm/            cdylib + rlib, extern "C" decode
reader/builtin.html            Builtin_Reader_Template
formulas/gr10-maths.tsv        Formula_Cache_File (may start empty)
formulas/README.md
docs/BENCHMARKS.md
```

Data flow of one pack run (`Disk`, `Reserve_Setting`): `ingest(books)` → `Vec<Section>` → `Packer::run(sections, budget)` → `Pack` → `fat::write_image(pack.files)` → `.img`. The ingest result, the compressed text and the encoded pictures are computed once per Disk and shared by the two Reserve runs.

## Components and Interfaces

### Codec (`crates/codec`, package `flopdy-codec`)

```rust
pub fn encode(input: &[u8]) -> Vec<u8>;
pub fn decode(data: &[u8]) -> Result<Vec<u8>, CodecError>;
pub enum CodecError { BadMagic, Truncated, LengthTooLarge, ChecksumMismatch }
```

Stream format: magic `FCM1` (4 bytes), original length (LEB128 varint), arithmetic-coded payload, CRC-32 of the original (4 bytes LE). The CRC and the length cap (2^28) let `decode` reject truncated or foreign input with an error instead of returning garbage or panicking. All arithmetic is integer only (no floats), so native and `wasm32` produce identical results. The code uses `std` only and no threads, files or clock.

Model (lpaq1-style, simplified): bitwise prediction with context models of order 1, 2, 3, 4, 6 and a word model. Each model maps a hashed context plus the partial byte to a 12-bit probability counter in a table of 2^20 `u16` entries (2 MB, 12 MB in total; constants, tuned by the benchmark later). Predictions are stretched (`ln(p/(1-p))` lookup table), combined by a logistic mixer with a weight set chosen by the partial byte, refined by one APM keyed on order 1, and coded with a 32-bit binary arithmetic coder (carryless, 12-bit probabilities). Counters have no bit-history state machines.

Examples: `cm <file>` encodes, decodes, prints original size, compressed size and ratio, and exits 0 only when bytes match. `enc <file>` prints the compressed size only.

### Fat_Writer (`fat.rs`)

```rust
pub const CLUSTER: usize = 512;
pub const DATA_CLUSTERS: usize = 2847;
pub const IMAGE_BYTES: usize = 1_474_560;

pub struct DiskFiles { pub root: Vec<(String, Vec<u8>)>,   // 8.3 uppercase names
                       pub pics: Vec<(u32, Vec<u8>)> }     // I/<decimal>, ascending number
pub fn clusters_needed(files: &DiskFiles) -> usize;        // pure model
pub fn write_image(files: &DiskFiles) -> Result<(Vec<u8>, DiskStats), FatError>;
pub fn read_back(image: &[u8]) -> Result<DiskFiles, FatError>; // for tests and checks
pub struct DiskStats { pub total_clusters: usize, pub used_clusters: usize }
```

- Format options: FAT12, 512 B/sector, 1 sector/cluster, 2 FATs, 224 root entries, 2,880 sectors, media `0xF0`, 18 sectors/track, 2 heads, label `FLOPDY`, fixed volume id. `fatfs` is built with `default-features = false, features = ["std"]` (no `chrono`, no `alloc`, so no LFN entries), using its null time provider, so the image has no clock input.
- Write order is fixed: root files in the given order, then directory `I`, then pictures by ascending number.
- `used_clusters = total_clusters − free_clusters` from `fs.stats()`, taken after the files are written and the file system is flushed.
- Pure model `clusters_needed`: `Σ ceil(size/512)` over root files and pictures (0 for an empty file), plus the Picture_Dir clusters `ceil((n_pics + 2) · 32 / 512)` when `n_pics > 0` (the `.` and `..` entries share the first cluster; 16 entries per cluster), else 0. Found in task 3: `fatfs` with its `alloc` feature writes a long-name entry for every file, so every picture takes two entries and the directory grows one cluster per 8 pictures (about 400 KB lost on the Maths_Disk). The crate is therefore built with `features = ["std"]` only, which writes plain 8.3 entries. Tests assert the model equals `fatfs` for random sets, so the Packer can use the cheap model while packing and `write_image` re-verifies at the end.
- If `clusters_needed > 2847`, `write_image` returns `FatError::DiskFull { needed, limit: 2847 }` before writing anything.
- `fatfs` may limit entries in a subdirectory (FAT directories cap at 65,536 entries). The pictures per Disk stay far below this; the design records the cap and `write_image` returns an error if exceeded.

### Ingester (`ingest.rs`)

```rust
pub struct Book { pub name: &'static str, pub dir: &'static str }
pub fn benchmark_books(disk: DiskKind) -> Vec<Book>;       // science: Gr6, Gr5, Gr4; maths: Gr10
pub fn ingest(extracted: &Path, books: &[Book]) -> Result<Vec<Section>, IngestError>;
pub fn classify(class_attr: Option<&str>, src: &str) -> PictureKind;
```

Book directories (under the Extracted_Dir): `Gr6_NaturalSciences_Learner_Eng`, `Gr5_NaturalSciences_Learner_Eng`, `Gr4_NaturalSciences_Learner_Eng`, `Gr10_Mathematics_Learner_Eng`. The Gr5 and Gr4 names follow the Gr6 pattern (assumption; a wrong name produces the "missing directory" error that names it). The OPF is the single `*.opf` under `<book>/OPS/`.

Rules (the single documented classification and sectioning rules):

1. **Spine.** Read the OPF manifest (id → href) and spine (itemrefs in order). Skip items whose id is `nav` or starts with `fm`, whose href contains `frontmatter`, `imageAttrib` or `nav`, or whose media type is not XHTML. All other items are parsed in spine order.
2. **Sections (one per chapter).** In each spine document, every `<div class="section">` that has an `<h1>` as a direct child element is one Section; it runs from that div to the next such div. Content before the first such div joins the first Section. A document with no such div is a single Section. The title is the text of the Section's first non-empty `<h1>` or `<h2>`, else the file stem. All other headings (`h1`–`h6` inside the chapter) stay in the Section as text lines. A Section with no text and no pictures is dropped. On the real books this gives 55 Sections for the Science_Disk (Grade 6: 20, Grade 5: 17, Grade 4: 18) and 96 for the Maths_Disk (one per spine document); an ignored test checks both numbers. The first version split at every `h1`/`h2` (595 and 870 Sections), which cut worked examples into Sections such as "Write the final answer"; it was replaced after review on 2026-12-04.
3. **Text extraction.** Walk the DOM, skip `head`, `script`, `style`, `nav`; emit a blank line between block elements (`p`, `div`, `li`, `tr`, `h3`–`h6`, `table`, `ul`, `ol`, `figure`, `br`); collapse runs of whitespace within a block to one space; trim. The result is the Section text (UTF-8, `\n\n` between blocks).
   Before parsing, every self-closing tag that is not an HTML void element (`<a .../>`, `<h1/>`, `<p/>`, `<div/>`) is rewritten as `<x ...></x>`. The books are XHTML, where `<a/>` is an empty element; an HTML parser reads it as an open tag and re-opens it inside later blocks, which hid two chapter `h1`s (Grade 6 "Nutrition", Grade 5 "Skeletons as structures") inside an `<a>`.
4. **Picture markers.** Every `<img>` that resolves to a picture inserts the marker `U+FFFC` at its position in the text. The N-th marker belongs to the N-th entry of the Section's picture list. `img` elements without `src` are ignored.
5. **Classification.** An image is a Formula iff its `class` contains `math-inline` or `math-block`, or its `src` has a path component `equation`. Every other image is a Figure. Exactly one kind per image.
6. **Resolution.** `src` is resolved relative to the XHTML file, normalised, and made relative to the book directory. The key of a picture is `<book dir>/<normalised path>`.
7. **Words.** The Word count is the number of whitespace-separated runs in the text, not counting the `U+FFFC` markers.

Errors: missing book directory names it; a picture file that does not exist names the Section title and the path.

### Image_Encoder (`img.rs`)

```rust
pub fn target_size(w: u32, h: u32) -> (u32, u32);          // longest side min(320, longest)
pub fn encode_figure(src: &Path, cache: &Cache) -> Result<Vec<u8>, ImgError>;   // AVIF
pub fn encode_formula(src: &Path, cache: &Cache) -> Result<Vec<u8>, ImgError>;  // greyscale PNG
pub struct Cache { dir: PathBuf }   // ../data/cache/<sha256(source bytes + settings id)>.bin
```

- Decode with `image`. Transparent pixels are composited on white first, so the encoded result does not depend on viewer background.
- Figure: if the longest side is more than 320, resize to a longest side of 320 with Lanczos3, keeping the aspect ratio (other side `round(side·320/longest)`, at least 1). Otherwise keep the size. Encode AVIF with `ravif` at quality 35, fixed speed 4, fixed settings, 8-bit 4:2:0.
- Formula: convert to 8-bit luma, encode with the `image` PNG encoder at best compression and adaptive filter.
- Cache key: SHA-256 of the source bytes plus a settings string (`fig-q35-s4-320`, `formula-l8-png-best`). A hit returns the stored bytes without decoding. Both kinds use the cache; the requirement names only Formulas. Cache writes are atomic (temp file then rename). Pictures of one Section are encoded in parallel with `rayon`; the output order is the input order, so results do not depend on thread timing.
- A source that cannot be decoded returns `ImgError::Decode { path }`.

### Formula cache (`formula_cache.rs`)

```rust
pub struct FormulaCache { pub entries: Vec<(String, String)> }   // (picture name, LaTeX), file order
pub fn parse(text: &str) -> Result<FormulaCache, FormulaCacheError>;
pub fn print(cache: &FormulaCache) -> String;
pub enum FormulaCacheError { MissingTab{line:usize}, EmptyName{line:usize},
                             Duplicate{name:String, first:usize, second:usize} }
```

Each line is `name TAB latex`, split at the first TAB; LF terminates lines; every non-empty file ends with LF. A line without TAB (including an empty line) is `MissingTab`. The LaTeX may be empty and may contain further TABs, but not LF. The Packer never imports this module (Requirement 7.19). `formulas/gr10-maths.tsv` starts empty; `formulas/README.md` documents the format, the source book, the production method (to be recorded per entry batch), how to add entries, and that the baseline does not use the file.

### Packer (`pack.rs`)

```rust
pub struct Budget { pub clusters: usize }                   // 2562 or 2847
pub struct Pack { pub files: DiskFiles, pub sections: Vec<SectionStat>,
                  pub used_clusters: usize, pub first_unfit: Option<String>,
                  pub reader_bytes: usize, pub text_bytes: usize }
pub struct SectionStat { pub id: usize, pub words: usize, pub figures: usize,
                         pub formulas: usize, pub text_bytes: usize,
                         pub figure_bytes: usize, pub formula_bytes: usize }
pub fn run(pipeline: &str, sections: &[Section], enc: &dyn PictureSource,
           template: &str, budget: Budget) -> Result<Pack, PackError>;
```

`baseline` algorithm:

```
state = empty (packed = [], pics = {}, files = {})
for section in sections (book order):
    gz  = base64(zopfli_gzip(section.text, iterations = 15))       // memoised per section
    new = pictures of section whose key is not in state.pics, in first-use order
    bytes = encoded bytes of each new picture (Image_Encoder)
    cand = state + section + new pictures numbered next..next+len(new)-1
    html = render(template, cand)                                    // OPEN.HTM
    used = fat::clusters_needed({OPEN.HTM: html, pics: cand.pics})
    if used > budget.clusters: first_unfit = section.title; break    // stop at first miss
    state = cand
```

- Adding a Section commits the text, the new picture files and the Picture_Index entries together, or none (the candidate state replaces the old state only on success).
- The root holds `OPEN.HTM` and the Picture_Dir only.
- Picture numbers start at 0, increase in first-use order, and have no gaps. A picture key seen again reuses its number.
- After the loop, `fat::write_image` re-checks that `fatfs` reports the same `used_clusters` as the model; a mismatch is `PackError::ClusterModelMismatch` (a bug, not a data condition).
- Stats per Section: words; Figure and Formula **uses** in that Section; `text_bytes` is the base64 length; `figure_bytes` and `formula_bytes` count only pictures first used in that Section.
- `render` builds `OPEN.HTM` by replacing the two placeholders in the template (see Data Models). The Reader_Code size is `len(OPEN.HTM) − Σ base64 lengths`.
- The pipeline registry holds `["baseline"]`. An unknown name returns `PackError::UnknownPipeline { given, available }`.
- Determinism: iteration order is the input order, maps used for lookup are `HashMap` only for lookup (never iterated), and zopfli, AVIF, PNG and the FAT writer are deterministic.

### Bench (`bench.rs`, `main.rs`)

`flopdy bench <extracted-dir> <out-dir> [pipeline]` uses `std::env::args` (no `clap`; the binary stays small and there is one subcommand). Steps: validate arguments (usage line on error), validate pipeline name, create `<out-dir>`, then for `science` and `maths`: ingest once, and for `r10` (2,562 clusters) and `r00` (2,847 clusters) run the Packer and write `<disk>-<r10|r00>.img`. Print the Bench_Table (columns in the order of Requirement 9.4), then one note line per row with the first Section that did not fit. Exit codes: 0 on success, 2 on usage or argument errors, 1 on other errors; messages go to stderr.

Cell formats: `Sections` is `n/total`; KB values are `bytes / 1024.0` with one decimal; `Used / budget KB` is `used·512/1024 / budget·512/1024`, for example `1280.5 / 1281.0`. `Reserve` is `10% Reserve held back` or `0% (whole disk)`. The template is read from `reader/builtin.html` relative to the workspace root (embedded into the binary with `include_str!`, so the binary does not depend on the current directory).

### Reader_Wasm (`crates/reader-wasm`)

`crate-type = ["cdylib", "rlib"]`, depends on `flopdy-codec`, `[profile.release] opt-level = "z", lto = true, panic = "abort", strip = true`. Exports:

```rust
#[no_mangle] pub extern "C" fn alloc(len: usize) -> *mut u8;
#[no_mangle] pub extern "C" fn dealloc(ptr: *mut u8, len: usize);
#[no_mangle] pub extern "C" fn decode(ptr: *const u8, len: usize, out_len: *mut usize) -> *mut u8;
```

`decode` returns a pointer to the decoded bytes and writes their length to `out_len`. On a codec error it returns null and writes the error code (1 = bad magic, 2 = truncated, 3 = too large, 4 = checksum) to `out_len`; it never traps (the decode path has no `unwrap`). The caller frees results with `dealloc`. A safe Rust function `decode_slice(&[u8]) -> Result<Vec<u8>, CodecError>` backs the exports so host tests run without WASM. Size is reported with `wc -c target/wasm32-unknown-unknown/release/reader_wasm.wasm`, documented in the crate `README.md`. The baseline Pack does not include this file.

### Built-in reader (`reader/builtin.html`)

One HTML file, no network references, at most 51,200 bytes, with two placeholders inside a single `<script type="application/json" id="flopdy-data">` element: `/*FLOPDY:DATA*/null`. The Packer replaces the whole placeholder with the data JSON. The page script:

1. parses the JSON and lists Sections in order (title and word count) in a sidebar;
2. on selection: base64 → `Uint8Array` → `new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))` → text via `TextDecoder`;
3. splits the text on `\n\n` into paragraphs and replaces the N-th `U+FFFC` with an `<img src="I/<n>" data-kind data-fmt>`, where `n`, kind and format come from the Section's picture list and the Picture_Index, not from the file name;
4. if decoding fails, shows `Section "<title>" could not be decoded: <message>` in the content area and leaves the other Sections selectable; an image `error` event shows a placeholder that names `I/<n>`.

Formulas are shown as their greyscale PNG with `image-rendering: auto`; they are inline in paragraphs (class `math-inline`) or on their own line (`math-block`, from the picture list kind plus a block flag, see Data Models).

## Data Models

```rust
pub struct Section { pub id: usize, pub title: String, pub text: String,
                     pub words: usize, pub pictures: Vec<PictureRef> }   // marker order
pub struct PictureRef { pub key: String, pub path: PathBuf,
                        pub kind: PictureKind, pub block: bool }
pub enum PictureKind { Figure, Formula }
```

OPEN.HTM data JSON (replaces the placeholder; UTF-8; sorted by construction, no whitespace):

```json
{"v":1,
 "pics":[{"n":0,"k":"f","t":"avif"},{"n":1,"k":"m","t":"png"}],
 "sections":[{"id":0,"title":"...","words":123,"gz":"<base64 of zopfli gzip>",
              "p":[0,1,1],"b":[0,0,1]}]}
```

- `pics` is the Picture_Index: `n` = Picture_Number, `k` = `f` (Figure) or `m` (Formula), `t` = `avif` or `png`.
- `p` lists the Picture_Numbers of the Section's pictures in marker order (a picture used twice appears twice); `b` marks block-level uses.
- Embedded_Text is the concatenation of all `gz` strings (base64 alphabet only, so no JSON escaping inflates it). Reader_Code = `len(OPEN.HTM) − Σ len(gz)`, including the Picture_Index and the rest of the JSON, so Reader KB + Text KB = size of `OPEN.HTM`.
- `title` is JSON-escaped; `</script` inside titles is escaped as `<\/script`.

Disk layout: `OPEN.HTM`, and `I/0`, `I/1`, … with no extension. Constants: `DATA_CLUSTERS = 2847`, `BUDGET_R10 = floor(2847 · 0.9) = 2562`, `BUDGET_R00 = 2847`, `RESERVE_MIN_FREE_R10 = 285`.

Bench row:

```rust
pub struct BenchRow { disk: &'static str, reserve: &'static str, packed: usize, total: usize,
                      words: usize, figures: usize, formulas: usize,
                      reader_b: usize, text_b: usize, figures_b: usize, formulas_b: usize,
                      used_clusters: usize, budget_clusters: usize, first_unfit: Option<String> }
```

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

Reflection notes: the round-trip and "empty input" criteria (2.3, 2.4) merge into Property 1. Budget, reserve, cluster-counting and stop-at-first-miss criteria (7.1, 7.2, 7.10, 7.12, 7.13, 7.14) merge into Property 12. Determinism criteria (3.10, 4.7, 5.6, 7.16, 9.11) are split by layer: Property 4 for the FAT writer, Property 15 for the whole pipeline (which includes ingest and the encoders).

### Property 1: Codec round trip

For any byte sequence of up to 1 MiB, including the empty sequence, `decode(encode(b))` returns `b`.

**Validates: Requirements 2.3, 2.4**

### Property 2: Codec encode is deterministic

For any byte sequence `b`, two calls of `encode(b)` return byte-identical output.

**Validates: Requirements 2.5**

### Property 3: Codec decode rejects bad input without panicking

For any byte sequence `d`, `decode(d)` returns either `Ok` or `Err` and does not panic; and for any non-empty `b`, every strict prefix of `encode(b)` makes `decode` return `Err`.

**Validates: Requirements 2.6, 10.4**

### Property 4: FAT image is deterministic and fixed size

For any valid set of root files and pictures, `write_image` returns an image of exactly 1,474,560 bytes, and two calls with the same input return byte-identical images.

**Validates: Requirements 3.1, 3.10**

### Property 5: FAT write/read round trip

For any valid set of 8.3 root files and numbered pictures whose cluster need is at most 2,847, reading the written image returns the same names, directories and bytes.

**Validates: Requirements 3.4, 3.5, 3.13**

### Property 6: Cluster model matches fatfs

For any valid set of files, `clusters_needed` equals the `used_clusters` that `fatfs` reports for the written image, and a set with `clusters_needed > 2847` is rejected with an error that states the number needed and the limit 2847.

**Validates: Requirements 3.6, 3.9, 7.2**

### Property 7: Picture classification is exclusive and follows the rule

For any `class` attribute and `src` path, `classify` returns Formula exactly when the class contains `math-inline` or `math-block` or the path has an `equation` component, and Figure otherwise.

**Validates: Requirements 4.5**

### Property 8: Resize rule

For any image dimensions `(w, h)` with `w, h ≥ 1`, `target_size` returns the same size when `max(w, h) ≤ 320`, and otherwise a size whose longest side is exactly 320, whose sides are at least 1, and whose aspect ratio differs from the original by at most the rounding of one pixel; it never returns a side larger than the input side.

**Validates: Requirements 5.1, 5.2**

### Property 9: Formula pictures become greyscale PNG

For any RGB or RGBA image, `encode_formula` returns a PNG that decodes to a single-channel image with the same width and height, and a second call (cache hit or not) returns identical bytes.

**Validates: Requirements 5.4, 5.5, 5.6**

### Property 10: Formula cache round trip

For any list of entries with unique, non-empty names without TAB or LF and LaTeX without LF, `parse(print(c))` equals `c`, and `print(parse(t))` equals `t` for any text `t` that `parse` accepts.

**Validates: Requirements 6.1, 6.2, 6.5**

### Property 11: Formula cache errors carry line numbers

For any text with a line that has no TAB or an empty name, `parse` returns an error with that line number; for any text where two lines share a name, `parse` returns an error with both line numbers.

**Validates: Requirements 6.6, 6.7**

### Property 12: Pack respects the budget and stops at the first miss

For any list of Sections with picture sources and any budget `B` of 2,562 or 2,847 clusters, the Pack holds a prefix of the Sections, its `fatfs` used-cluster count (Picture_Dir and slack included) is at most `B`, and if the prefix is shorter than the list, adding the next Section would need more than `B` clusters. For `B = 2,562` at least 285 clusters stay unused.

**Validates: Requirements 7.1, 7.2, 7.10, 7.12, 7.13, 7.14, 7.15**

### Property 13: Section text round trip

For any Section text (any valid UTF-8 string), base64-decoding, gunzipping and UTF-8 decoding the `gz` field the Packer wrote returns the original text.

**Validates: Requirements 7.3, 8.1**

### Property 14: Picture numbering, dedup and layout

For any list of Sections, the Picture_Numbers in the Pack are exactly `0..n-1` in order of first use, each distinct picture key appears once, each Picture_Index entry has the kind and format of its file (Figure → AVIF, Formula → PNG), the root holds exactly `OPEN.HTM` and `I/`, and every `I/<n>` file name is a decimal number without extension.

**Validates: Requirements 7.4, 7.5, 7.6, 7.7, 7.8, 7.9**

### Property 15: Whole sections are carried completely

For any packed Section, the Pack contains its text and every one of its Figures and Formulas (no picture omitted), and the per-Section stats equal the sums computed independently from the Pack files (words, Figure uses, Formula uses, text bytes, picture bytes of first use).

**Validates: Requirements 7.11, 7.17, 8.2, 8.4**

### Property 16: Pipeline is deterministic

For any list of Sections and fixed inputs, two pack runs produce byte-identical `DiskFiles`, Disk_Images and Bench_Tables; and two ingests of the same fixture directory produce identical Sections.

**Validates: Requirements 4.7, 7.16, 9.11**

### Property 17: Bench cells are formatted per the specification

For any `BenchRow`, the printed row has the 11 columns in the specified order, KB cells equal `bytes / 1024` to one decimal, `Sections` equals `packed/total`, and `Reader KB + Text KB` equals the size of `OPEN.HTM` in KB (within one-decimal rounding).

**Validates: Requirements 9.4, 9.5**

## Error Handling

| Condition | Component | Behavior |
|---|---|---|
| Truncated, foreign or corrupted codec data | Codec, Reader_Wasm | `Err(CodecError)`; WASM returns null and an error code, never traps |
| Files need more than 2,847 clusters | Fat_Writer | `FatError::DiskFull { needed, limit }`, no image written |
| Invalid file name (not uppercase 8.3, picture name not decimal) | Fat_Writer | `FatError::BadName` |
| Missing book directory | Ingester | `IngestError::MissingBook(path)`; CLI exits 1 and prints the path |
| Picture file missing | Ingester | `IngestError::MissingPicture { section, path }` |
| Malformed OPF or unreadable XHTML | Ingester | `IngestError::Parse { file }` naming the file |
| Picture cannot be decoded | Image_Encoder | `ImgError::Decode { path }` |
| Cache file unreadable or corrupt | Image_Encoder | The entry is ignored and re-encoded; the cache is a pure optimisation |
| Malformed Formula cache line | Formula cache | `MissingTab`, `EmptyName`, `Duplicate` with line numbers |
| Unknown pipeline name | Packer, CLI | Exit 1; print the name given and `available: baseline` |
| Missing or too few arguments | CLI | Exit 2; print `usage: flopdy bench <extracted-dir> <out-dir> [pipeline]` |
| Model and `fatfs` cluster counts differ | Packer | `PackError::ClusterModelMismatch`; exit 1 (internal bug) |
| Section does not fit | Packer | Not an error: the run stops, `first_unfit` is recorded |
| Section fails to decompress in the browser | Reader | Message naming the Section; other Sections stay usable |

Library crates return typed errors (`thiserror`); `main` prints them to stderr with their cause chain.

## Testing Strategy

Property-based testing applies: the codec, the FAT writer (against `fatfs` as an oracle), the parsers, the resize and classification rules and the packing logic are pure functions or deterministic in-memory logic with a large input space. The reader HTML, `fsck`, OS mounting and browser behaviour are not property-testable and use example, smoke and manual checks.

**Property tests.** Library: `proptest`. Each property is one `proptest!` test with at least 100 cases (`ProptestConfig::with_cases(100)`; the codec and AVIF-free tests keep this default, 1 MiB codec inputs use a size strategy skewed to small values plus a fixed 1 MiB example). Each test carries a comment `// Feature: baseline-pipeline, Property N: <title>`. The workspace sets `[profile.test] opt-level = 3` so the codec runs fast. Packer properties (12 to 16) use small synthetic Sections and tiny synthetic pictures through a `PictureSource` test double (fixed bytes of random size), so the budget limit is reached quickly; a reduced test budget constant is injected for them while one fixed case uses the real 2,562 and 2,847 budgets with large synthetic pictures.

**Unit and example tests.**

- Fat: empty image reports 2,847 total and 0 used clusters (3.7); `A.TXT` of 513 bytes plus `I/0` of 1 byte gives 4 used clusters (3.8); geometry fields in the boot sector (3.2) and label `FLOPDY` (3.3); a single file of 2,848 clusters fails with the right message (3.9).
- Ingest: a small fixture ePub tree under `crates/flopdy/tests/fixtures/` with OPF, nav, front matter, `h1`/`h2` sections, math and figure images; checks spine order, skipped items, one Section per chapter div, self-closing tags, markers, counts, and the missing-book and missing-picture errors (4.1 to 4.9).
- Image: AVIF output starts with an `ftyp avif` box; a Formula cache hit does not call the encoder (counter in a test double); undecodable file error names the file (5.3, 5.5, 5.7).
- Packer: Packer does not open `formulas/gr10-maths.tsv` (a test runs with that file made unreadable, 7.19); unknown pipeline error (7.18).
- CLI: missing argument prints usage and exits 2; unknown pipeline exits non-zero; missing extracted dir prints the path (9.7 to 9.9).
- Reader template: a test checks size ≤ 51,200 bytes, no `http://` or `https://` references and that both placeholders occur once (11.1, 11.2).
- Reader_Wasm: host test of `decode_slice` on garbage input (10.4).

**Integration and manual checks.** Run `fsck.fat -n` on each image (Linux or `dosfstools`); mount an image on macOS and Windows; open `OPEN.HTM` in Chrome, Edge and Firefox from the mounted image and check Section list, text, Figures and Formulas (11.4 to 11.8, 3.11, 3.12). Real-data tests that need `../data/extracted` are `#[ignore]` and run explicitly.

**Verify commands.**

```
cargo build --workspace
cargo test --workspace
cargo test -p flopdy-codec
cargo test -p flopdy fat
cargo test -p flopdy ingest
cargo test -p flopdy img
cargo test -p flopdy formula_cache
cargo test -p flopdy pack
cargo test -p flopdy bench
cargo test -p flopdy -- --ignored            # real data, needs ../data/extracted
cargo run -p flopdy-codec --release --example cm -- ../data/extracted/Gr6_NaturalSciences_Learner_Eng/OPS/xhtml/ll.xhtml
cargo build -p reader-wasm --target wasm32-unknown-unknown --release
wc -c target/wasm32-unknown-unknown/release/reader_wasm.wasm
cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1
fsck.fat -n ../data/out-it1/science-r10.img
```

## Decisions and Alternatives

| # | Decision | Alternatives considered | Why rejected |
|---|---|---|---|
| 1 | Section = one chapter: each `<div class="section">` with a direct `h1` child, or the whole spine document when it has none (55 Science, 96 Maths) | One Section per `h1`/`h2` (the first version); one per spine file; one per `h3` | Splitting at every `h1`/`h2` gave 595 and 870 Sections and cut worked examples into fragments ("Write the final answer"), so Content per disk counted pieces of chapters. One per spine file merges the 4 to 6 chapters of each Science file. `h3` Sections are tiny and lose context. |
| 2 | HTML parsing with `scraper` (html5ever) | Hand-written tokenizer; `quick-xml` as strict XML | A tokenizer must handle entities, void tags and malformed nesting by hand, with more bug risk. Strict XML fails on any non-well-formed file. html5ever is tolerant and compiles-time cost only affects the host binary. |
| 3 | Formula iff class has `math-inline`/`math-block` or `src` has an `equation` component; all else Figure | Classify by file name hash or by size; by directory only | Size heuristics misclassify small figures. Directory only misses images that carry the class but another path. Class OR path is simple and matches the observed data (13,348 inline, 3,040 block). |
| 4 | Picture markers `U+FFFC` in the text plus a per-Section picture list | Inline tokens like `[img:12]`; HTML fragments with `<img>` tags | A token can collide with real text and changes Word counts. HTML fragments add bytes to every picture reference and mix markup with the "wording exact" text. |
| 5 | Pictures in `I/<n>` without extension; kind and format only in the index | Names with extensions; two directories (`F/`, `M/`) | Required by the requirements; an extension costs nothing in clusters but would break the "no extension" rule, and two directories would add a second directory cluster cost. |
| 6 | Embedded data as one JSON `<script type="application/json">` with base64 `gz` strings per Section | One base64 blob for all text; `DATA.SNK` separate file (RESEARCH §6.9) | A single blob cannot be decoded per Section (a failed Section would take down all). A separate file is excluded by 11.3 for text and `file://` fetch is blocked in Chrome. |
| 7 | Count the budget with the pure model `clusters_needed`, re-verified against `fatfs` at the end and in property tests | Trial-write an image per candidate Section; use raw byte sums | A trial FAT write per Section (hundreds, each ~1.4 MB with a FAT scan) is slow. Raw byte sums ignore slack and directory clusters, which Requirement 7.2 includes. The model is exact for this geometry and checked against the oracle. |
| 8 | `fatfs` crate with in-memory `Cursor<Vec<u8>>`, no `chrono`, null time provider | Hand-written FAT12 writer; `mformat`/`mcopy` (mtools) via shell; `fscommon` file buffer | Requirement 7.2 is defined by `fatfs` allocation, so using it avoids a second implementation to keep in sync. mtools adds an external dependency and timestamps. A file buffer adds nothing for a 1.4 MB image. |
| 9 | `zopfli` crate, 15 iterations, gzip format | `flate2` best level; `brotli`; `xz` | Requirement 7.3 requires zopfli. `DecompressionStream` supports gzip and deflate-raw but not brotli or xz, so those need a carried decoder. |
| 10 | `image` + `ravif`, quality 35, speed 4, composite on white | `libavif` bindings; `webp`; JPEG XL | `ravif` is pure Rust and needs no system library. AVIF is required by 5.3. Speed 4 is a fixed trade of encode time for size; the cache removes re-encode cost, and size changes by speed are measured in later Iterations. |
| 11 | Encoded-picture cache for Figures and Formulas in `../data/cache`, keyed by SHA-256 of source bytes plus settings | Cache only Formulas (as required); no cache | AVIF encoding of hundreds of photos per run is slow and two Reserve runs plus reruns repeat it. Caching only Formulas leaves that cost. Content-hash keys stay valid when files move and invalidate on setting changes. |
| 12 | Parallel picture encoding per Section with `rayon`, ordered collect | Serial encode; thread pool per picture across Sections | Serial is slow for 13k+ Formula pictures on a cold cache. Ordered collect keeps determinism. Cross-Section parallelism complicates the stop-at-first-miss logic. |
| 13 | Greyscale Formula PNGs: 8-bit luma, best compression | 1-bit palette PNG; indexed 4-bit | Requirement 5.4 says greyscale. Fewer bits per pixel would lose antialiasing and break the Readable floor; this can be revisited in a later Iteration. |
| 14 | Stop at the first Section that does not fit | Skip and try later Sections (knapsack-like fill) | Required by 7.12 and Assumption 4: contiguous book order keeps the measurement fair and simple. |
| 15 | Figures column counts uses per Section; Formulas column counts distinct Formulas (`formulas_new`, first stored by the Section), with Formula uses kept as `SectionStat.formulas` and printed in the bench note lines; bytes count first use only | Count uses for both; count distinct pictures for both | Formulas repeat often (1,091 uses, 822 distinct on the maths 10% Disk), and a repeat costs no bytes, so uses overstate Content per disk. Figures rarely repeat (289 uses, 288 stored); the column is left as specified. |
| 16 | Codec: lpaq-style bitwise CM with orders 1–4, 6, word model, mixer, one APM, integer math, CRC-32 trailer | PPMd-style; zstd/xz wrapper; float-based mixer; bit-history state machines | PPM models are harder to make fast and exactly reproducible across wasm. Wrappers are not a new codec. Floats risk native/wasm mismatches. State machines add table code and size to the decoder; plain 12-bit counters give a smaller decoder, with a compression loss to be measured later. |
| 17 | Codec stream with magic, length and CRC-32 | Raw arithmetic stream | Without them `decode` cannot return errors for truncated or foreign input (2.6). 12 bytes of overhead is negligible for the text sizes. |
| 18 | WASM crate: plain `extern "C"` exports, `cdylib`, `opt-level = "z"`, `panic = "abort"` | `wasm-bindgen`/`wasm-pack` | `wasm-bindgen` glue adds tens of KB to the carried-reader cost, which Iteration 1 must measure honestly. Plain exports are enough for a `WebAssembly.instantiate` caller. |
| 19 | CLI with `std::env::args` | `clap` | One subcommand and three arguments; `clap` adds compile time and binary size for no benefit. |
| 20 | Reader reads pictures via `<img src="I/<n>">` and takes kind/format from the index | `fetch` + Blob with explicit MIME | `fetch` of `file://` is blocked in Chrome. `<img>` sniffs the real format, so extension-less names work. This is verified manually in Chrome, Edge and Firefox (the main open risk of the design). |
| 21 | Formula cache: split at first TAB, LF lines, empty LaTeX allowed, empty line is an error | Quoted/escaped TSV; JSON lines | Required format is `name TAB latex`. Escaping adds a second format for little gain; LaTeX has no LF in practice. |
| 22 | Bench prints extra note lines (first Section not fitted) after the table; `docs/BENCHMARKS.md` is written from this output, with the command and date | Generate the document from the CLI | Requirement 12 needs hand-written context (date, structure for later Iterations). The CLI table stays exactly as specified. |
| 23 | `reader/builtin.html` embedded in the binary with `include_str!` | Read from disk at run time | Runs correctly from any working directory, so `cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it1` works from the workspace root. |

## Implementation notes (tasks 6 to 12)

- The Cache directory is `cache` next to the extracted directory (`../data/cache` for `../data/extracted`).
- `reader/builtin.html` is checked by `crates/flopdy/tests/reader_template.rs`; the Node decode check is `tests/reader_check.js` and is skipped when `node` is missing.
- The Packer re-checks the cluster model against `fatfs` in `pack::run`; `pack::baseline` has no disk limit so tests can probe a budget above the disk.
- `flate2` is a dev-dependency, used only to gunzip in the Packer tests.
- The Property 8 test checks each side is within one pixel of the exact scaled value (a ratio check fails when a side is clamped to 1).
- The read-back check of the four real images is the ignored test `bench::tests::real_images_read_back`.
