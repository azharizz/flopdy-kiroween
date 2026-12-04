# Design Document

## Overview

Iteration 2 adds three Pipelines (`2a`, `2b`, `2c`) beside the unchanged `baseline`. All three write the whole Pack as one file. They share one chain:

1. `ingest` with the Fine_Split gives Sections, Figures and Formulas.
2. The Packer decides for each Formula picture: Formula_Text (stem in the Formula cache and LaTeX accepted by the Latex_Check) or Formula_Picture (a Bilevel_Bitmap).
3. The Packer builds the Text_Stream (titles, text, Ref_Tokens), compresses it (`2a`: zopfli gzip; `2b`, `2c`: Codec), codes all Bilevel_Bitmaps as one Bitmap_Stream (`2a`: as 1-bit PNGs), adds the AVIF Figures, and builds one Container.
4. `2a`, `2b`: the Container becomes the Page_Payload inside `OPEN.HTM` (XOR with the Escape_Key, windows-1252 escapes). `2c`: the Container is the file `DATA.FLP`.
5. The Prefix_Search repeats step 3 and 4 for candidate prefixes of the Section list until the file fits the Cluster_Budget.
6. `fat::write_image` writes the Disk_Image; the Bench_Table_V2 is printed.

Sources used: `docs/RESEARCH.md` §6.2 (browser built-ins first, a carried decoder only if it pays for itself), §6.5 (plain `extern "C"` WASM, own container), §6.9 (self-opening HTML that only reads). The earlier prototype of this design (`../Flopdy`, commit `a566683`) gave the escape idea, the key choice, the pixel-context coder and the reference numbers. The code is written for this repository's modules, not copied.

Research summary that shaped the design:

- HTML input preprocessing turns CR and CRLF into LF before tokenizing, and the script-data state turns NUL into U+FFFD and ends at `</script`. A template literal keeps LF and allows any other character, so it needs the fewest escapes. A double-quoted string would also need LF escaped.
- The Encoding Standard defines windows-1252 for all 256 bytes: 0x00 to 0x7F as ASCII, 0xA0 to 0xFF as U+00A0 to U+00FF, 0x80 to 0x9F as 27 punctuation and letter code points plus five C1 controls (U+0081, U+008D, U+008F, U+0090, U+009D). So a char below 256 is its own byte value and 27 chars need a table.
- `DecompressionStream` supports `gzip`, `deflate` and `deflate-raw`. The zopfli crate writes all three formats. `2a` uses gzip, because its CRC-32 checks the words; the Decoder_Wasm uses deflate-raw.
- Firefox does not show AVIF from a `blob:` URL on a `file://` page (seen in the prototype). `data:` URLs work in all three browsers.
- This repository's `ingest.rs` produces plain text with U+FFFC markers and a separate picture list; the Section text must stay byte-identical, so picture references go after the marker in a Ref_Token and the baseline representation stays untouched.

## Architecture

```mermaid
flowchart LR
    EX[../data/extracted] --> ING["ingest.rs (Chapter | Fine)"]
    ING -->|Sections| PACK["pack.rs: 2a / 2b / 2c"]
    FC[formulas/gr10-maths.tsv] -->|include_str| PACK
    LC["flopdy::latex::check"] --> PACK
    IMG["img.rs: AVIF, Bilevel, png1"] --> PACK
    CODEC["codec: encode, bitmap::encode"] --> PACK
    PACK --> CONT["container.rs"]
    CONT -->|2c| FLP[DATA.FLP]
    CONT -->|2a, 2b| PAGE["page.rs: XOR + escape + template"]
    TPL[reader/open.html] --> PAGE
    WASM[reader/reader.wasm] -->|2b only| CONT
    PAGE --> OPEN[OPEN.HTM]
    FLP --> READ["flopdy read (native decode)"]
    READ --> PAGE
    OPEN --> FAT[fat.rs]
    FLP --> FAT
    FAT --> IMGF[(science-r10.img ...)]
    PACK --> BENCH[bench.rs: Bench_Table_V2]
```

New and changed files:

```
crates/codec/src/bitmap.rs          Bilevel_Bitmap, Bitmap_Stream encode/decode, BMP writer
crates/flopdy/src/latex.rs          Latex_Check (bytes only)
crates/codec/src/lib.rs             pub mod bitmap; Codec model extended only if Req 7.3 needs it
crates/flopdy/examples/mathcheck.rs  HTML page of the 250 readings (includes latex.rs with #[path])
crates/reader-wasm/src/lib.rs       + decode_bitmaps
scripts/build-reader.sh             builds reader/reader.wasm
reader/open.html                    Open_Template (Carried_Block, Math_Block)
reader/reader.wasm                  committed Decoder_Wasm
crates/flopdy/src/container.rs      Container build/parse, Text_Stream build/split
crates/flopdy/src/page.rs           Escape_Key, escape, unescape (test oracle), page assembly
crates/flopdy/src/ingest.rs         + Granularity::Fine
crates/flopdy/src/img.rs            + bilevel(), png1()
crates/flopdy/src/pack.rs           + pipelines 2a, 2b, 2c, Assets, Prefix_Search
crates/flopdy/src/bench.rs          + Bench_Table_V2, note lines
crates/flopdy/src/read.rs           flopdy read
crates/flopdy/src/main.rs           + `read`
crates/flopdy/tests/                open_check.js, wasm_check.js, fixtures/latex_cases.tsv
```

`reader/builtin.html`, `fat.rs`, `formula_cache.rs` and the `baseline` function do not change.

## Components and Interfaces

### Ingester: Fine_Split (`ingest.rs`)

```rust
pub enum Granularity { Chapter, Fine }
pub fn ingest(extracted: &Path, books: &[Book]) -> Result<Vec<Section>, IngestError>;      // Chapter, unchanged
pub fn ingest_with(extracted: &Path, books: &[Book], g: Granularity) -> Result<Vec<Section>, IngestError>;
```

`ingest` calls `ingest_with(.., Chapter)`. Under `Fine`, the walker handles a chapter container (the chapter div, or `body` when a spine document has no chapter div) like this:

1. Count the direct child elements `div.section` of the container. If the count is 0 or 1, the container stays one Section (rules of Iteration 1).
2. Otherwise walk the children in order. Each direct child `div.section` closes the Section being built (if it has text or pictures) and becomes its own Section. Everything else (the `h1`, intro paragraphs, text between sub-sections, text after the last one) is collected into a run; a run closes at the next sub-section and is a Section if it has text or pictures.
3. Title: the first non-empty heading among `h1`, `h2`, `h3` in document order inside the Section, else the file stem. Under `Chapter` the rule stays `h1` or `h2`.
4. Blocks are joined with `\n\n` as before, so joining the Fine_Sections of one chapter with `\n\n` equals the chapter text (Property 6). Pictures keep their order.

Sub-sections are split one level deep only (a sub-section's own `div.section` children stay inside it).

### Bilevel_Bitmap and Bitmap_Stream (`crates/codec/src/bitmap.rs`)

```rust
pub struct Bitmap { pub w: usize, pub h: usize, pub px: Vec<u8> }   // px: w*h bytes, 1 = ink, 0 = paper
pub fn encode(pics: &[Bitmap]) -> Vec<u8>;
pub fn decode(data: &[u8]) -> Result<Vec<Bitmap>, CodecError>;
pub fn to_bmp(b: &Bitmap) -> Vec<u8>;                  // 1-bit BMP, 62-byte header
pub fn decode_to_bmp_table(data: &[u8]) -> Result<Vec<u8>, CodecError>;   // used by Reader_Wasm
```

Stream format (no magic: the Container already knows what the part is):

```
varint n                         number of pictures
n x (varint w, varint h)         1 <= w, h <= 4096
arithmetic-coded pixels          all pictures one after another, row by row
```

Model: each pixel is predicted from the pixels above and to the left. Two contexts: a *near* template of about 16 pixels (2 rows above, same row to the left) as a direct 16-bit index, and a *wide* template of about 30 pixels hashed to 2^20 slots of 16-bit probabilities. The two predictions and a bias go to a small logistic mixer whose weight set is picked by 8 bits of the near template. All math is integer. The coder is the binary arithmetic coder of the Codec. The tables are never reset between pictures: that is the point of ONE stream. The picture edge counts as paper.

`decode` first checks `n <= data.len() / 2`, each `w, h` within 1..=4096 and the running pixel total at most 2^28, and only then allocates. It returns `CodecError` (no panic, no big allocation from a lie).

BMP output (`to_bmp`): `BM` header, 40-byte BITMAPINFOHEADER (1 plane, 1 bit, no compression, positive height = bottom-up rows), a two-colour palette (white, black), rows padded to 4 bytes, 1 = ink. `decode_to_bmp_table` returns `u32 LE n`, `n+1` `u32 LE` offsets (from the start of the buffer, the last one is the end), then the BMP files. The page cuts the table with `subarray`.

### Latex_Check (`crates/flopdy/src/latex.rs`)

```rust
pub enum LatexError { Unsupported { at: usize, what: &'static str }, Unbalanced { at: usize }, TooDeep }
pub fn check(src: &[u8]) -> Result<(), LatexError>;
```

Recursive-descent over bytes with an explicit depth counter (limit 8). Grammar, informal:

```
line      := (item)*
item      := atom ( '^' arg | '_' arg )* | '&' | '\\'
atom      := letter | digit | one of  space , . ; + - = < ( ) [ ] | '
           | '\frac' group group | '\sqrt' ('[' (item)* ']')? group
           | '\overline' group | '\dot' group | '\text' textgroup
           | '\mathbb' '{' [NZQR] '}' | '\left(' | '\right)'
           | '\ldots' | '\pi' | '\approx' | '\ne' | '\therefore'
           | '\,' | '\{' | '\}'
group     := '{' (item)* '}'
arg       := one atom (not a command with arguments) | group
textgroup := '{' [^{}\\]* '}'
```

The set is what the 250 readings of `formulas/gr10-maths.tsv` use (counted: `\frac` 123, `\\` 79, `\sqrt` 37, `\overline` 26, `\dot` 23, `\text` 22, `\ldots` 19, `\pi` 16, `\approx` 10, `\mathbb` 8, `\therefore` 6, `\left`/`\right` 5/5, `\ne` 1, `\,` 14, `\{`/`\}` 5/5). The Latex_Check works on `&[u8]` and never slices a `str`, so it cannot panic on odd input and adds no panic-format code to any wasm build.

### Math_Renderer (`reader/open.html`, Math_Block)

```js
/*@MATH*/
function mathml(tex) { ... returns "<math>...</math>" ... }
/*@END*/
```

A recursive parser over the same grammar. Output rules: letters `<mi>`, digits and `.` `,` runs `<mn>`, operators and brackets `<mo>`, `\frac` `<mfrac>`, `\sqrt` `<msqrt>`, `\sqrt[n]` `<mroot>`, `\overline` `<mover>` with U+00AF, `\dot` `<mover>` with U+02D9, `^` `<msup>`, `_` `<msub>`, both `<msubsup>`, `\text` `<mtext>`, `\mathbb{N}` the character U+2115 (ℕ, ℤ U+2124, ℚ U+211A, ℝ U+211D), `\ldots` U+2026, `\pi` U+03C0, `\approx` U+2248, `\ne` U+2260, `\therefore` U+2234. A string with `\\` or `&` becomes `<mtable>` with one `<mtr>` per line and one `<mtd>` per `&`-separated cell; display style for block Formulas. Text characters `<`, `>`, `&` are escaped. The function throws on anything the Latex_Check would reject; the page then shows the raw LaTeX in a `<code>` element (a visible gap, not a silent error); it does the same when the browser has no MathML (`document.createElementNS` test on `<math>`).

The page sets `innerHTML` only on a `<span>` that holds this string: the string is made from fixed tags and escaped text, and the LaTeX comes from the committed cache.

### Open_Template (`reader/open.html`)

One file, ASCII (its size is a report line, not a limit), with three placeholders and two marker pairs:

- `@KEY@`: the Escape_Key (once). `@PAYLOAD@`: the Page_Payload inside `` const P=`@PAYLOAD@`; `` (once).
- `/*@CARRIED*/ ... /*@END*/`: the Carried_Block (WASM start, Codec text, bitmap table). The Packer removes the block, with its markers, for `2a`.
- `/*@MATH*/ ... /*@END*/`: the Math_Block.

Flow in the page (functions are also exported when `typeof module !== "undefined"`, as in `builtin.html`, so Node can test them):

```
openPayload(P, key)  -> Uint8Array          chars -> bytes (mapping of Req 5.6) -> XOR key
parseContainer(B)    -> {mode, wasm, text, bits, figs[], pngs[]}
decodeText(c)        -> Promise<Uint8Array>    mode 0: inflate-raw   | Carried_Block, mode 1: wasm.decode
formulaPics(c)       -> array of {type, bytes}  mode 0: pngs[i] "image/png" | mode 1: wasm.decode_bitmaps table, "image/bmp"
sections(text)       -> [{title, body}]        split on U+0000, then U+0001
show(section)        -> DOM                    split body on U+FFFC; parse the Ref_Token; text nodes only
mathml(tex)          -> string                 Math_Block
```

`show` renders paragraphs from `\n\n`; for each U+FFFC it reads the Ref_Token at once after it: `F` an `<img>` with a `data:image/avif;base64,` URL, `m` and `M` an `<img>` from the Formula_Picture (inline or block), `x` and `X` a `<span>` or `<div>` with the MathML. Images are made when a Section is shown and cached in a map. The Section list is the nav, as in `builtin.html`. Error paths: Payload mapping error, container error, codec error each give a visible message (Req 6.8, 6.9). A `data:` URL is built from the bytes with `btoa` in chunks of 8,192 bytes.

CSS, fonts and the nav are plain; the template carries no external reference.

### Container (`container.rs`)

```rust
pub enum Mode { Browser = 0, Codec = 1 }
pub struct Parts { pub mode: Mode, pub wasm: Vec<u8>, pub text: Vec<u8>, pub bits: Vec<u8>,
                   pub figures: Vec<Vec<u8>>, pub pngs: Vec<Vec<u8>> }
pub fn build(p: &Parts) -> Vec<u8>;
pub fn parse(data: &[u8]) -> Result<Parts, ContainerError>;
pub fn text_stream(sections: &[(String, String)]) -> ...   // see below
```

Layout (all numbers unsigned LEB128, at most 10 bytes):

```
u8       magic                        0xF2 (format version 2)
u8       mode                         0 or 1
varint   wasm_len                     bytes of the Decoder_Wasm, deflate-raw (0 unless 2b)
varint   text_len                     compressed Text_Stream
varint   bits_len                     Bitmap_Stream bytes (mode 1); 0 in mode 0
varint   n_figures
varint   n_pngs                       mode 0 only; 0 in mode 1
varint   len[i]  for i in 0 .. n_figures + n_pngs
bytes    wasm | text | bits | figure_0 .. figure_{n-1} | png_0 .. png_{m-1}
```

`parse` checks every length against what is left (using checked arithmetic), rejects an unknown mode, `bits_len > 0` or `n_pngs > 0` in the wrong mode, a varint over 10 bytes, and trailing bytes. A part count is bounded by the bytes left (each length varint is at least one byte) before any `Vec` is reserved.

The header costs `7 + 1 or 2 bytes per picture`. It is counted in Reader KB.

### Text_Stream (`container.rs`)

```rust
pub struct StreamSection<'a> { pub title: &'a str, pub text: &'a str, pub refs: Vec<Ref> }
pub enum Ref { Figure(u32), FormulaPic { id: u32, block: bool }, FormulaText { latex: String, block: bool } }
pub fn build_text_stream(s: &[StreamSection]) -> Result<Vec<u8>, PackError>;
pub fn split_text_stream(b: &[u8]) -> Result<Vec<(String, String)>, ContainerError>;   // body still has Ref_Tokens
pub fn strip_refs(body: &str) -> Result<String, ContainerError>;                         // the original Section text
```

`build_text_stream` walks the text; at the n-th U+FFFC it appends the n-th Ref as its token (`F12;`, `m3;`, `M3;`, `x\frac{1}{2}\u{3}`, `X..\u{3}`). It returns `PackError::ReservedByte { section }` if a title or text holds U+0000, U+0001 or U+0003. The number of Refs must equal the number of markers, else `PackError::MarkerCount`.

### Page assembly (`page.rs`)

```rust
pub fn escape_key(payload: &[u8]) -> u8;
pub fn escape(coded: &[u8]) -> Vec<u8>;                         // coded = payload XOR key
pub fn unescape(esc: &[u8]) -> Result<Vec<u8>, EscapeError>;    // reference reader for tests
pub fn build_page(template: &str, payload: &[u8], carried: bool) -> Result<Vec<u8>, PackError>;
pub const CP1252: [(u8, u32); 27];
```

`escape_key`: count the 256 byte values of the payload once (histogram `H`), then for each key k sum `H[b]` over the four values `b` with `b XOR k` in `{0x00, 0x0D, 0x5C, 0x60}`, and take the smallest sum, the smallest k on ties. The `$` and `<` escapes depend on the next byte and are rare, so they are not in the key cost. Cost: 256 x 4 additions after one pass.

`escape` (single pass over `coded`, looking at the next byte):

| Byte | Written as | Why |
|---|---|---|
| 0x5C `\` | `\\` | template literal escape |
| 0x60 `` ` `` | `` \` `` | ends the template literal |
| 0x0D CR | `\r` | the HTML parser turns CR into LF before the script runs; the literal also normalises CR |
| 0x00 NUL | `\0`, or `\x00` if the next coded byte is `0` to `9` | the script-data state replaces NUL with U+FFFD; `\0` before a digit is a syntax error in a template |
| 0x24 `$` | `\$` if the next coded byte is 0x7B `{` | `${` starts a substitution |
| 0x2F `/` or 0x21 `!` | `\/` or `\!` if the previous coded byte is 0x3C `<` | `</script` ends the script and `<!--` changes the tokenizer state. The escape must sit after the `<`: the HTML tokenizer ignores JavaScript escapes, so `\<` would leave `</` intact (found in task 3; the first draft and review point 12 had this wrong). `\/` is `/` in a template literal |
| everything else | unchanged | including 0x0A LF, 0x80 to 0xFF |

The expected cost is 4 values in 256, about 1.56% of the bytes, one extra byte each; the key choice finds a better value than that average on real payloads (picture and codec bytes are not uniform).

windows-1252 mapping (byte to code point; all other bytes 0x80 to 0x9F are not here):

| Byte | Code point | Byte | Code point | Byte | Code point |
|---|---|---|---|---|---|
| 0x80 | U+20AC | 0x8E | U+017D | 0x9A | U+0161 |
| 0x82 | U+201A | 0x91 | U+2018 | 0x9B | U+203A |
| 0x83 | U+0192 | 0x92 | U+2019 | 0x9C | U+0153 |
| 0x84 | U+201E | 0x93 | U+201C | 0x9E | U+017E |
| 0x85 | U+2026 | 0x94 | U+201D | 0x9F | U+0178 |
| 0x86 | U+2020 | 0x95 | U+2022 | | |
| 0x87 | U+2021 | 0x96 | U+2013 | | |
| 0x88 | U+02C6 | 0x97 | U+2014 | | |
| 0x89 | U+2030 | 0x98 | U+02DC | | |
| 0x8A | U+0160 | 0x99 | U+2122 | | |
| 0x8B | U+2039 | | | | |
| 0x8C | U+0152 | | | | |

Undefined bytes 0x81, 0x8D, 0x8F, 0x90, 0x9D map to U+0081, U+008D, U+008F, U+0090, U+009D (Encoding Standard index for `windows-1252`). The page code does not hold this table: it builds the reverse map once with `new TextDecoder("windows-1252").decode(new Uint8Array([b]))` for b = 0x80 to 0x9F, so the browser's own table is the source. The Rust constant `CP1252` is the test oracle; a Node test checks that it equals `TextDecoder("windows-1252")` for all 256 bytes. If a browser does not follow the standard for the five bytes, the page fails visibly (Req 5.6) and the fallback is to escape those five bytes as `\x81` style (cost about 5 x 3 / 256 = 5.9% more); this is a PENDING HUMAN check.

`build_page`: asserts the template and the document text around the payload are ASCII; checks `@KEY@` and `@PAYLOAD@` occur once; removes the Carried_Block for `carried == false` (markers included; a test checks that the page then has no `WebAssembly` string); replaces `@KEY@` by the decimal key and `@PAYLOAD@` by the escaped bytes. It works on `Vec<u8>`, not `String`, because the payload is not valid UTF-8.

### Reader_Wasm (`crates/reader-wasm`) and `scripts/build-reader.sh`

New export: `decode_bitmaps(ptr, len, out_len) -> *mut u8` with the same memory protocol as `decode` (null pointer and a code in `out_len` on error; codes 1 to 4 as Iteration 1, 5 = bad bitmap stream). `alloc`, `dealloc`, `decode` stay. Safe cores `decode_slice` and `decode_bitmaps_slice` are tested on the host.

```sh
#!/bin/sh
# Rebuild the WASM decoder that travels on Carried-reader Disks.
set -e
cd "$(dirname "$0")/.."
cargo build -q -p reader-wasm --target wasm32-unknown-unknown --release
wasm-opt -Oz --strip-debug --strip-producers \
  target/wasm32-unknown-unknown/release/reader_wasm.wasm -o reader/reader.wasm
wc -c reader/reader.wasm
```

(This block is the intended script; it is written in the task, not here.) `wasm-opt` flags such as `--enable-bulk-memory` are added only if the build needs them. The Packer deflates the file with zopfli before putting it in the Container; the page inflates and instantiates it. The size goes to `docs/BENCHMARKS.md` raw and as carried.

### Packer (`pack.rs`)

```rust
pub const PIPELINES: &[&str] = &["baseline", "2a", "2b", "2c"];

pub struct Assets<'a> {
    pub builtin_template: &'a str,        // reader/builtin.html  (baseline only)
    pub open_template: &'a str,           // reader/open.html     (2a, 2b)
    pub reader_wasm: &'a [u8],            // reader/reader.wasm   (2b)
    pub formulas: &'a HashMap<String, String>,   // stem -> LaTeX, from formulas/gr10-maths.tsv
}
pub fn run(pipeline: &str, sections: &[Section], enc: &dyn PictureSource,
           assets: &Assets, budget: Budget) -> Result<Pack, PackError>;
```

`run` replaces the `template: &str` argument by `assets` (callers and baseline tests are updated mechanically); `baseline` keeps its own signature and body and receives only `assets.builtin_template`. `PIPELINES` grows to four names; the unknown-name error lists all four. `Pack` gets `formulas_text: usize` and the escape facts (`key`, `overhead`), `Packed`/`SectionStat` get `formulas_text`.

New function:

```rust
fn single_file(kind: Kind /* A | B | C */, sections: &[Section], enc, assets, budget) -> Result<Pack, PackError>
```

1. **Decide Formulas.** For each Formula picture, `stem = file stem of PictureRef.path`. If `assets.formulas[stem]` exists, is non-empty and `latex::check` accepts it: Formula_Text. Else Formula_Picture.
2. **Prepare pictures once.** Distinct Figures are encoded with the Iteration 1 `encode_figure` (AVIF; same cache). Distinct Formula_Pictures go through `img::bilevel`. Both are memoised by picture key in this run.
3. **`build(k)`**: take the first k Sections; number Figures and Formula_Pictures by first use; make Refs; `build_text_stream`; compress: `2a` zopfli gzip, `2b`/`2c` `flopdy_codec::encode`; Formula_Pictures: `2a` PNGs via `img::png1`, `2b`/`2c` `bitmap::encode`; Container (`2b` with the deflated Decoder_Wasm); `2a`/`2b`: `build_page`; `2c`: the Container is the file. Returns the file bytes and the stats.
4. **`fits(k)`**: `ceil(file.len() / 512) <= budget.clusters`. Memoised.
5. **Prefix_Search**: `lo = 0` (empty Pack; if it does not fit, return `PackError::NothingFits`), `hi = n + 1` as a sentinel. Binary search while `hi - lo > 1` on `fits(mid)`. Then repair for non-monotone sizes: `while lo < n && fits(lo + 1) { lo += 1 }`, then `while lo > 0 && !fits(lo) { lo -= 1 }`. The result obeys Requirement 12.2.
6. `first_unfit = title of Section lo` when `lo < n`.
7. `Pack.files = DiskFiles { root: [(name, file)], pics: [] }`. `used_clusters = fat::clusters_needed(&files)`; `run` re-checks with `fat::write_image` (as for the baseline).

Reader KB = file length − Text KB − Figures KB − Formulas KB, where Text KB is the compressed Text_Stream length, Figures KB the AVIF bytes, Formulas KB the PNG bytes (`2a`) or the Bitmap_Stream length (`2b`, `2c`).

Time: one probe costs one Codec run over the candidate text (for 2b/2c about a second per 100 KB if the Codec runs at 100 KB/s; to be measured). The search needs about log2(n) + 3 probes.

### `flopdy read` (`read.rs`)

```
flopdy read <DATA.FLP> [<out.html>]
```

1. Read the file, `container::parse`. A wrong magic byte, mode other than 1, or non-empty `wasm` gives the error "not a DATA.FLP of this version".
2. `flopdy_codec::decode(text)` gives the Text_Stream; `bitmap::decode(bits)` gives the Bilevel_Bitmaps; `img::png1` makes a 1-bit PNG of each.
3. Build Container_Mode 0 `Parts` with the Text_Stream compressed by zopfli gzip (few iterations; nobody pays disk bytes for this page, review point 35), the PNGs, the same Figures.
4. `page::build_page(open_template, payload, carried = false)` and write the page. Default path `std::env::temp_dir()/flopdy-read.html`. Print the path.

The page is exactly a `2a` page, so there is one viewer to maintain.

### Bench (`bench.rs`)

`BenchRow` gets `formulas_text` and the Pipeline decides the format: `format_table(rows, v2: bool)`. For the baseline (`v2 = false`) the output is byte for byte what Iteration 1 prints. `COLUMNS_V2` has 12 entries. The note line of a V2 row adds `key`, `escape overhead`, `distinct LaTeX`, and for `2b`/`2c` `codec`/`zopfli`/`ratio`. The Codec and zopfli sizes of the same Text_Stream come from the Packer (one extra zopfli pass per final Pack, not per probe). Image names stay `science-r10.img` and so on; the out-dir per Pipeline is the user's choice (`../data/out-it2a`, `-it2b`, `-it2c`).

## Data Models

```rust
pub enum Kind { A, B, C }                                // 2a, 2b, 2c
pub struct Pack { /* Iteration 1 fields */ pub formulas_text: usize, pub escape_key: Option<u8>,
                  pub escape_overhead: usize, pub codec_bytes: Option<usize>, pub zopfli_bytes: Option<usize> }
pub enum PackError { /* Iteration 1 variants */ ReservedByte { section: String }, MarkerCount { section: String },
                     NothingFits, NonAscii(&'static str), Template(&'static str) }
```

The stats count a Formula once by picture key. `formulas_text` is the number of distinct picture keys carried as Formula_Text. The note line also prints the number of distinct LaTeX strings.

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system. Properties are the bridge between the requirements and machine-checked tests.*

Reflection: the Iteration 1 Properties 1 to 3 (Codec round trip, determinism, no panic) still apply to the Codec and are kept as they are; Property 13 below adds the real-data check. The page, the template and the browser are not property targets; they are checked by Node tests and by people (see Testing Strategy).

### Property 1: Escape round trip
For any byte string `b` and any key `k`, `unescape(escape(b XOR k))`, mapped through the windows-1252 inverse and XORed with `k`, returns `b`. `unescape` is a separate reference reader of the template-literal rules.
**Validates: Requirements 5.2, 5.4, 5.5, 5.6, 5.7**

### Property 2: Escaped payload is safe for the HTML and JavaScript parsers
For any byte string, `escape(b)` contains no `</`, no `<!`, no CR, no NUL, no `${`, and every backquote and backslash in it is part of an escape pair; the page built around it is ASCII outside the payload.
**Validates: Requirements 5.1, 5.4, 5.8**

### Property 3: Escape_Key minimises the four-value cost
For any payload, `escape_key` returns the smallest k whose count of bytes `b` with `b XOR k` in `{0x00, 0x0D, 0x5C, 0x60}` is minimal, and the escaped length equals `len + count + (number of NUL before a digit x 2) + (number of `$` before `{`) + (number of `/` or `!` after `<`)`.
**Validates: Requirements 5.3, 5.9**

### Property 4: Container round trip and rejection
For any `Parts`, `parse(build(p)) == p`. For any byte string that is a prefix of a valid Container or random bytes, `parse` returns `Ok` or `Err` and never panics; a Container with a length past its end is an error.
**Validates: Requirements 3.3, 3.4, 3.5**

### Property 5: Text_Stream keeps the words
For any Sections with titles, text containing U+FFFC markers, and matching Refs, `split_text_stream(build_text_stream(..))` returns the titles and bodies, and `strip_refs(body)` equals the original text byte for byte. A title or text with U+0000, U+0001 or U+0003 is an error. Picture ids are dense and in order of first use.
**Validates: Requirements 4.1 to 4.6, 3.8**

### Property 6: Fine_Split loses nothing
For any generated chapter (intro, sub-sections, text between them, pictures in any block), the Fine_Sections joined with `\n\n` equal the chapter text from `Chapter`, their pictures in order equal the chapter pictures, a chapter with 0 or 1 sub-sections is one Section, and `Chapter` output is the same as before the change.
**Validates: Requirements 2.1 to 2.7**

### Property 7: Bitmap_Stream round trip and rejection
For any list of bitmaps with 1 <= w, h <= 64 (including the empty list), `decode(encode(l)) == l`, and `encode` is deterministic. For any prefix of a valid stream or random bytes, `decode` returns `Ok` or `Err`, never panics, and never allocates more than the bound of Requirement 11.5. `to_bmp` has `62 + h x ceil(w/32) x 4` bytes and its pixel rows equal the bitmap.
**Validates: Requirements 11.3, 11.4, 11.5, 11.7**

### Property 8: Bilevel conversion
For any source image (random grey and alpha values, size 1 to 40), `bilevel` has the source height, its width equals the span from the first to the last column that holds a pixel below 140 (or 1 when none), every pixel equals `grey < 140`, and `png1` decoded with the `png` crate returns the same pixels.
**Validates: Requirements 11.1, 11.2, 11.6, 6.4**

### Property 9: Latex_Check and Math_Renderer agree
For any string made by the grammar generator, `check` accepts it; for any string made by mutating one character of an accepted string or by random bytes, `check` returns `Ok` or `Err` and never panics; and, on the shared corpus `latex_cases.tsv` and on the whole Formula cache, the Rust verdict equals the Node verdict of `mathml`. For every accepted string, `mathml` returns well-formed output (balanced tags, no raw `<` or `&` in text).
**Validates: Requirements 10.4 to 10.7**

### Property 10: Prefix_Search result
For any Section list and any budget, with a test double for the picture source and a size function that may be non-monotone by a few bytes, the Pack holds the first k Sections, `fits(k)` is true, and `k == n` or `fits(k + 1)` is false; the number of Used_Clusters equals `ceil(len / 512)` and equals what `fat::write_image` reports; the root holds one file and no directory; at least 285 clusters stay free at the 10% Reserve.
**Validates: Requirements 12.1 to 12.6, 3.1, 3.2**

### Property 11: Pipelines are deterministic
For any Section list, two runs of each of `2a`, `2b`, `2c` give byte-identical files and identical stats.
**Validates: Requirements 3.9, 13.5**

### Property 12: Carried words are the ingested words
For any Sections, the file of each Pipeline, read back with the Rust reference decoder (parse the page or the Container, undo the escapes and the XOR, decompress, split the Text_Stream, strip the Refs), gives the Section text byte for byte; for `2c` the same through `flopdy read`'s decoding. In Node, `open_check.js` does the same with the page code and gets the same bytes.
**Validates: Requirements 4.7, 6.3, 9.2, 9.7**

### Property 13: Codec against gzip on real text (ignored, real data)
On the Text_Stream of the 10% Reserve Pack of `2b` for the Science_Disk and the Maths_Disk, `codec_bytes <= 0.75 x zopfli_bytes`. The measured values go to `docs/BENCHMARKS.md`.
**Validates: Requirement 7.3**

### Property 14: Formula accounting
For any Section list and cache, the number in the Formulas column equals the number of distinct Formula picture keys in the packed Sections; Formulas (as text) equals the number of those keys carried as Formula_Text; a Formula is carried as text if and only if its stem is in the cache and its LaTeX is accepted; no Formula is carried as both.
**Validates: Requirements 10.1 to 10.3, 10.9, 13.3**

### Property 15: Bench cells and baseline stability
For any V2 row, the 12 cells follow Requirement 13.3 and the Reader KB, Text KB, Figures KB and Formulas KB cells add up to the file length. For any baseline row the 11 cells and the table text equal what Iteration 1 printed. The four baseline images have the Iteration 1 SHA-1 hashes (ignored, real data).
**Validates: Requirements 1.4, 13.2, 13.3, 13.6**

## Error Handling

| Condition | Component | Behavior |
|---|---|---|
| Pipeline name not in `baseline, 2a, 2b, 2c` (also `1`) | CLI | Exit 2; print the name and `baseline, 2a, 2b, 2c` |
| `flopdy read` without argument | CLI | Exit 2; print `usage: flopdy read <DATA.FLP> [<out.html>]` |
| `DATA.FLP` unreadable or not a Container | `read` | Exit 1; file name and reason |
| Codec or bitmap stream damaged | `read`, Reader_Wasm | `Err(CodecError)` or null pointer with a code; no trap |
| Container truncated, length past end, bad mode, long varint, trailing bytes | `container::parse` | `ContainerError`; page shows "This disk could not be opened: <reason>" |
| Page character outside windows-1252 | Open_Template | Message with the position |
| Title or text with U+0000, U+0001, U+0003 | Packer | `PackError::ReservedByte { section }`; the text is not changed |
| Marker count differs from Ref count | Packer | `PackError::MarkerCount { section }` (internal bug) |
| Template or page outside the payload not ASCII; `@KEY@` or `@PAYLOAD@` not exactly once | `build_page` | `PackError::NonAscii` or `Template` |
| Even the empty Pack does not fit | Packer | `PackError::NothingFits` |
| Model and `fatfs` cluster counts differ | Packer | `PackError::ClusterModelMismatch` |
| Section does not fit | Packer | Not an error; `first_unfit` recorded |
| LaTeX outside the Latex_Subset | Packer, Math_Renderer | Packer: carried as a Formula_Picture. Renderer (should not happen): the raw LaTeX in `<code>` |
| Formula cache line bad | cache parser | Iteration 1 errors with line numbers (the cache is embedded, so this fails the build test) |
| One picture cannot be decoded in the browser | Open_Template | A marker naming the picture; other Sections stay usable |
| `wasm-opt` or `node` not installed | Reader_Script, tests | Script stops with a message; Node tests are skipped with a printed note |
| `reader/reader.wasm` older than the Codec | `wasm_check.js` test | Test fails with the first differing byte |

## Testing Strategy

Property-based testing applies to the escape, the key, the Container, the Text_Stream, the Fine_Split, the bitmap coder, the bilevel conversion, the Latex_Check, the Prefix_Search and the determinism of the Pipelines: pure or in-memory logic with a large input space. It does not apply to the page in a real browser, to `fsck`, to mounting, or to the look of the Formulas; those are PENDING HUMAN.

**Property tests** use `proptest`, each with at least 100 cases (bitmaps and Prefix_Search use small sizes). Each test carries a comment `// Feature: self-opening-disk, Property N: <title>`. `proptest-regressions/` files stay committed.

**Unit and example tests.**

- Escape: one example per row of the escape table; `\0` before a digit becomes `\x00`; `$` before `{` and `/` or `!` after `<`; a payload of all 256 byte values; the key for a payload of zeros is not 0.
- cp1252: the Rust `CP1252` constant equals `TextDecoder("windows-1252")` for all 256 bytes (Node test).
- Container: a hand-made vector with a known byte layout; bad mode; length past the end.
- Text_Stream: example with two Sections, two Figures, one text and one picture Formula; reserved bytes.
- Ingest: the fixture tree gets a chapter with three sub-sections and text between them; one with a single sub-section; one without chapter div; `Chapter` output equal to before; titles from `h3`.
- Img: `bilevel` on a small drawn picture; `png1` header (`IHDR` colour type 0, bit depth 1, one `IDAT`).
- Latex: one test per command of the subset; one per rejected case (`\alpha`, unbalanced braces, `\text{a\b}`, nesting 9); `latex_cases.tsv` shared with Node; the committed cache is fully accepted or the rejected lines are listed.
- Packer: `2a` page has no `WebAssembly`; `2b` page has it; `2c` root is `DATA.FLP` only; Formula with unknown stem stays a picture; empty cache; a Section with a reserved byte; unknown Pipeline list.
- Template: no `http://` or `https://`; placeholders once; Carried_Block and Math_Block markers paired.
- Reader_Wasm: host tests of `decode_slice` and `decode_bitmaps_slice` on garbage and valid data; export test through the C ABI as in Iteration 1.
- `wasm_check.js`: loads `reader/reader.wasm` in Node, decodes a Codec stream and a Bitmap_Stream made by the current encoder (the Rust test writes them to `target/tmp` and runs Node), compares the bytes.
- `open_check.js`: builds a page with a small Pack (Rust test writes it to `target/tmp`), evaluates the template literal under the windows-1252 decoding of Node's `TextDecoder`, runs `openPayload`, `parseContainer`, `decodeText` (`2a`: `DecompressionStream`; `2b`: the WASM) and `sections`, and compares with the expected Text_Stream; runs `mathml` over the cache.
- CLI: unknown name exits 2 and lists four names; `read` usage; `read` of a bad file names the file.
- Real data (`#[ignore]`, `cargo test -p flopdy --release -- --ignored`): baseline hashes equal Iteration 1; each Pipeline's four images read back with `fatfs` (one root file, size, label, boot signature, used clusters equal the model, within budget); Property 13; the ratio of the 250 Formula readings accepted by the Latex_Check; Fine_Section counts per Disk are recorded.

**PENDING HUMAN** (never written as passed without a person): open `OPEN.HTM` of `2a` and `2b` in Chrome, Edge and Firefox from a mounted Disk (Section list, text, Figures, MathML, bitmaps; the five undefined windows-1252 bytes); `fsck.fat -n` on all images; mount on macOS, Windows, Linux; open the page that `flopdy read` writes for `2c`; the by-eye check of `mathcheck` output; the by-eye check of 20 unread Formulas as bitmaps.

**Verify commands.**

```
TMPDIR=$PWD/target/tmp cargo test -p flopdy-codec
TMPDIR=$PWD/target/tmp cargo test -p flopdy <ingest|img|container|page|pack|bench|read|latex>
TMPDIR=$PWD/target/tmp cargo test -p reader-wasm
sh scripts/build-reader.sh
cargo run -p flopdy-codec --release --example mathcheck -- formulas/gr10-maths.tsv target/tmp/math.html
TMPDIR=$PWD/target/tmp cargo test --workspace
TMPDIR=$PWD/target/tmp cargo test -p flopdy --release -- --ignored
cargo run -p flopdy --release -- bench ../data/extracted ../data/out-it2a 2a      # also 2b, 2c, baseline
```

## Decisions and Alternatives

| # | Decision | Alternatives considered | Why rejected |
|---|---|---|---|
| 1 | Pipeline names `baseline`, `2a`, `2b`, `2c`; `1` is not a name | Alias `1` for `baseline`; rename `baseline` to `1` | An alias is a second name for one thing and needs its own tests; renaming breaks the Iteration 1 record, which says `baseline`. |
| 2 | Open_Template `reader/open.html` is new; `builtin.html` stays for the baseline | Change `builtin.html` | The baseline must stay byte-identical; its images are hashed. |
| 3 | One Open_Template with a Carried_Block that the Packer removes for `2a` | Two templates; one template with the WASM code always present | Two templates repeat the viewer code. Always present puts about 1 KB of unused code on every Built-in Disk, against the rule that every byte earns its place. |
| 4 | Payload as a JavaScript template literal in a windows-1252 page, XOR key, escapes for 6 byte values | base64 (+33%); a separate data file (RESEARCH §6.9 `DATA.SNK`); UTF-8 page | base64 costs 33%. A separate file breaks the one-file rule and a `file://` page cannot `fetch` it. A UTF-8 page turns every byte above 0x7F into two or more bytes. |
| 5 | Template literal, not a double-quoted string | Quoted string | A quoted string also needs LF escaped; template literals keep LF. |
| 6 | Escape key counts four values (NUL, CR, backslash, backquote) | Count all six rules with lookahead; always key 0 | `$` and `<` escapes depend on the next byte and are rare. Always 0 costs more on picture headers full of zeros. |
| 7 | The five undefined windows-1252 bytes are not escaped | Escape them as `\x81` style | The Encoding Standard maps them to U+0081 etc., so the round trip is exact; escaping adds about 5.9%. Browser check is PENDING HUMAN with the fallback written down. |
| 8 | Page builds its reverse map with `TextDecoder("windows-1252")` | A 27-entry table in the page | The browser table is the truth for how the page was parsed; saves about 150 bytes. A Node test ties the Rust constant to it. |
| 9 | Text_Stream with `title`, U+0001, body, Ref_Tokens after each U+FFFC; sections split by U+0000 | JSON; HTML fragments; a separate picture list | JSON and HTML add quotes and tags to every Section. A separate list would need its own compression and a second index. Control bytes cannot appear in book text (checked, error if they do). Same idea as Iteration 1 decision 4. |
| 10 | Formula_Text carries the LaTeX at every use | A table of LaTeX with ids | The Codec codes a repeat in a few bits; a table costs ids and a second parser. |
| 11 | One text stream for all Sections | One stream per Section (baseline) | One stream compresses better; the page shows "Opening disk…" while it decodes. A damaged stream loses the Disk, as it would at the Reserve level anyway. |
| 12 | `2a` text as zopfli gzip | deflate-raw | Raw deflate saves 18 bytes but loses the CRC-32 that protects the words (rule 1); the user asked for max gzip. Review point 3. |
| 13 | Container with mode byte and varint lengths | Fixed 32-bit lengths; JSON manifest | Varints cost 1 to 3 bytes per part; fixed lengths cost 4. JSON needs a parser and quotes. |
| 14 | Figures and PNGs sit in the Container as raw bytes; the page builds `data:` URLs | `blob:` URLs; `<img src="I/n">` files | `blob:` AVIF fails in Firefox on `file://` (prototype). Separate files break the one-file rule. |
| 15 | Math_Renderer in JavaScript in the page; Rust holds Latex_Check only; shared corpus ties them | MathML made in Rust and carried; Rust renderer in the WASM | Carried MathML is about 10 times the LaTeX before compression. A WASM renderer cannot serve `2a`. The cost of two parsers is paid by a corpus test. |
| 16 | Latex_Subset = what the 250 readings use | The prototype's symbol table (about 60 symbols) | YAGNI. Unlisted commands fall back to pictures, which is safe. |
| 17 | Formula key = file stem | Full picture path (what the Iteration 1 README says) | The committed file has stems. Path would need a rewrite of 250 lines for no gain. |
| 18 | Formula cache embedded with `include_str!` | Read at run time | Same reason as decision 23 of Iteration 1; the bench runs from any directory and stays deterministic. |
| 19 | Bilevel threshold 140, full height, trim empty columns | Keep greys; threshold 128; trim rows too | Greys cost about 930 bytes per Formula. Full height keeps the Formula on the text line. Threshold from the prototype; the look is checked by eye. |
| 20 | One Bitmap_Stream for all bitmaps, two-template pixel model with a mixer, no reset | One stream per picture; PNG | A shape learned once helps all later ones; this is where the 62 bytes against 466 bytes comes from. |
| 21 | `2a` uses the same bitmaps as 1-bit PNG, from a hand-written writer (signature, IHDR, one zopfli IDAT, IEND; CRC-32 from the codec crate or a 10-line table). `png` is a dev-dependency only, for the round trip test | `png` as a direct dependency; `image` grey 8-bit | Keeps the dependency list of tech.md. 8-bit grey is what costs 930 bytes. Review point 31. |
| 22 | BMP out of the WASM `decode_bitmaps` for `2b` | Canvas drawing; PNG made in WASM | BMP is the simplest file all three browsers show; a PNG writer in WASM is more bytes. |
| 23 | WASM exports `alloc`, `dealloc`, `decode`, `decode_bitmaps`; `wasm-opt -Oz`; the built file is committed | Build in `build.rs`; `wasm-bindgen` | `build.rs` would need the WASM toolchain on every machine. `wasm-bindgen` glue costs tens of KB. |
| 24 | Prefix_Search by binary search plus repair, memoised `fits` | Add Section by Section and rebuild each time; estimate the size | Rebuilding per Section runs the Codec hundreds of times. Estimates break the exact cluster rule. Repair keeps rule 2 true when sizes are not monotone. |
| 25 | Stop at the first Section that does not fit (contiguous prefix) | Skip and fill with later Sections | Keeps Iteration 1's fairness rule; finer Sections already remove most of the unused space. |
| 26 | `flopdy read` makes a `2a` page and prints its path | Open the browser itself; a second viewer | Opening is platform specific. One viewer is one thing to test. |
| 27 | `Assets` struct replaces the `template` argument of `run` | A second `run_v2`; globals | One entry point, one unknown-name check; the baseline body does not change. |
| 28 | Bench: V2 table has 12 columns, the baseline keeps 11 | Add the column to the baseline | The baseline output must stay identical. |
| 29 | Formulas column = distinct picture keys; "as text" = subset of those | Count distinct LaTeX strings like the prototype | Matches Iteration 1's decision 15 (count by picture). The distinct-LaTeX count is printed in the note line so the prototype's 245 can be compared. |
| 30 | Codec model changes only if Requirement 7.3 fails, with magic `FCM2` | Change the Codec now | The Iteration 1 Codec may already pass; measuring first avoids dead code. A new magic stops an old stream being read with a new model. |
| 31 | The Iteration 1 AVIF settings and cache stay | Re-tune Figures | Out of scope; Figures are the next Iteration's topic. |

## Implementation notes

(Filled in during the tasks. Record every deviation from this design here with the reason; do not edit `requirements.md`.)

### Rulings after the plan review (2026-12-04, `target/review/spec-review.md`, 35 points)

The user ruled on the review before the build. `requirements.md` was not yet approved, so it was edited where a ruling needed it (6.1, 6.3, 6.11 to 6.13, 3.3, 10.8 and the Glossary/Assumption 6). `tasks.md` was rewritten (new order: the codec gate is task 5, before `reader.wasm`; steering and hook are in task 12; the baseline guard is in every task that touches ingest, img, pack, bench or the codec).

| Points | Ruling |
|---|---|
| 1, 2 | Accepted. Task 1.2 adds golden bytes before the arithmetic coder is factored out. `PictureSource` gets `bitmap(path)`; the test double returns a fixed bitmap per path. |
| 3 | `2a` text is zopfli **gzip** (`DecompressionStream("gzip")`), not deflate-raw: the user asked for max gzip and the CRC-32 protects the words. The Decoder_Wasm stays deflate-raw (WebAssembly validation catches damage; no CRC needed). |
| 4, 16 to 19 | Accepted. 4: browser-side check with html5ever in task 3.3. 16, 17: a magic byte `0xF2` opens the Container and so `DATA.FLP` (cost: 1 byte per Disk); `flopdy read` rejects a wrong magic. 18: the Node tests fail when `node` is missing, unless `FLOPDY_SKIP_NODE=1`. 19: memory and open time are measured in task 13. |
| 5, 11 | Task 4.0 prints per-chapter sub-section counts and the predicted Fine totals before the code is written; the numbers are recorded below. |
| 6 | When a Section has no heading, the Packer writes its title as `<book> · <stem>`, so equal stems of different books differ in the nav. Heading titles are unchanged. |
| 7, 15 | `scripts/baseline-guard.sh` (SHA-1 of the four baseline images against Iteration 1) is in the Verify of every task that touches ingest, img, pack, bench or the codec. |
| 8 | Minimum browsers are written down (Chrome and Edge 109, Firefox 113). The page shows raw LaTeX in `<code>` also when MathML is unsupported. |
| 9 | Task 12 updates steering and `scripts/disk-budget-check.sh`. |
| 10 | GLOSSARY.md gets Container, Fine Section, Escape key only if they appear in `docs/BENCHMARKS.md` (step 12.2). |
| 12 | Reviewed: the escape table stands. |
| 13, 14 | Task 3.3: html5ever parse of a page with all 256 bytes, plus a one-page smoke test in headless Chrome and Firefox (`scripts/browser-smoke.sh`). If headless cannot run, it is PENDING HUMAN and the work continues. |
| 20 | The codec-vs-gzip gate is task 5, right after the Text_Stream exists and before `reader.wasm` is committed. It uses the first ~400,000 bytes of the Disk's Text_Stream; task 13 measures the real Pack text. |
| 21 to 30 | Accepted. 21: task 3 tests use an in-test template. 22: `open_check.js` also runs on every `2a`/`2b` `OPEN.HTM` (task 11.3). 23: each task's commit holds its KIRO_LOG line. 24, 25: Verify lines use `grep` and `git diff` against the previous commit. 26: findings-vs-answers count. 27: `--test <file>` or function-name prefixes. 28: one Pipeline per command with `RAYON_NUM_THREADS=2`. 29: 24 cases for Properties 10 to 12. 30: 5.9 and 3.7/3.8 are tested in 9.1 and 11.3. |
| 31 | The 1-bit PNG writer is hand-written; `png` is a dev-dependency only. |
| 32 | `latex::check` is in the `flopdy` crate. `mathcheck` is therefore an example of `flopdy` (`cargo run -p flopdy --example mathcheck`), which includes `latex.rs` through `#[path]` because `flopdy` is a binary crate. |
| 33 | The `open.html` size is a report line in `docs/BENCHMARKS.md`, not a SHALL. |
| 34 | No change. |
| 35 | `flopdy read` uses few zopfli iterations. |

#### Fine_Split survey (task 4.0)

Survey run before the Fine_Split code (`ingest_survey_fine_counts`, ignored test, prints per chapter container the number of direct child `div.section`):

| Disk | Containers (chapters) | with 0 sub-sections | with 1 | with 2 | with 3 | with 4 |
|---|---|---|---|---|---|---|
| Science (Gr6, Gr5, Gr4) | 55 | 0 | 12 | 25 | 16 | 2 |
| Maths (Gr10) | 96 | 0 | 96 | 0 | 0 | 0 |

Prediction under the rules of Requirement 2: Maths stays at **96** Sections (every chapter has exactly one direct sub-section, so none is split; this matches the prototype's 96). Science: 12 chapters stay whole; 43 are split into 106 sub-sections, plus one intro Section per split chapter (the `h1` text) and any text between sub-sections: between **161 and about 169** (the prototype had 169); the hard bounds are 118 (sub-sections only) and 267.

Consequence for the targets: the maths Disk gains nothing from the Fine_Split, so a Prefix_Search on maths still stops at a chapter boundary. A target such as "2b maths about 50,000 Words" is then reached only through the cheaper Formulas, not through finer Sections. `Walk::is_chapter` needs an `h1` child, so a sub-section with its own `h1` would already be a chapter in the baseline; the survey found the sub-sections use `h2`, so the two rules do not meet.

#### Implementation notes: task 3

- **Escape of `<`: the first draft was wrong.** It wrote `<` before `/` or `!` as `\<`. The HTML tokenizer does not read JavaScript escapes, so `\</script` still shows `</script` to it. The escape now sits after the `<`: `/` and `!` after `<` are written `\/` and `\!` (both are plain `/` and `!` in a template literal). Requirements 5.4 and 5.8, the table above and Properties 2 and 3 were corrected. The html5ever test (`page_html5ever_sees_the_script_we_wrote`) checks the payload `</script><!-- <script> -->` against a real HTML tokenizer.
- `page::unescape` returns the code points the script sees (`Vec<u32>`), and `page::chars_to_bytes` is the Reader's inverse mapping (requirement 5.6); two steps, so the windows-1252 table is under test.
- `build_page` removes the marker comments (`/*@CARRIED*/`, `/*@MATH*/`, `/*@END*/`) from every page, with the Carried_Block body only for `2b`; it also requires `<meta charset=windows-1252>` in the first 1,000 template bytes. `build_page_with_key` exists for tests that need a fixed key.
- `container::parse_refs` returns the text and the Refs; `strip_refs` is its first half. Dense numbering of picture ids is the Packer's job (task 9).

Measured after the code (task 4.3, `ingest_real_fine_counts`): Science **169** Fine_Sections (55 chapters), Maths **96** (96 chapters). Science is at the top of the predicted 161 to 169 and equals the prototype's 169. The joined Fine_Sections equal the chapter text for every chapter on both Disks, and words and picture counts are equal. Content after a chapter div (outside it) becomes a Section of its own under Fine; the join check still holds.

#### Implementation notes: task 5 (Codec model FCM2)

The Iteration 1 Codec (`FCM1`) missed the 0.75 gate on the Text_Stream (first ~400,000 bytes of the Fine_Sections, Refs as the Packer will make them): Science 92,474 / 121,881 zopfli gzip = 0.759; Maths 75,489 / 98,361 = 0.767. The model was extended, measured step by step on the two saved streams (`target/tmp/stream-*.bin`), and the magic became `FCM2`:

| Step | Science | Maths |
|---|---|---|
| FCM1 (6 contexts, 2^20 slots) | 92,474 | 75,489 |
| tables 2^22 slots | 90,677 | 73,874 |
| + word-pair context and a sparse order-3 context (8 contexts) | 89,635 | 71,358 |
| + match model (last 5 bytes, longest repeat, learned confidence by length) | 87,522 | 64,553 |
| + second mixer weight set chosen by match length, averaged | **86,338** | **62,986** |

Result: Science 0.708, Maths 0.640 (gzip is zopfli, default 15 iterations). Rejected after trying: counter limit 15 and mixer rate 5 (both slightly worse). Cost: tables take 8 x 2^22 x 2 bytes = 64 MB of memory in the decoder (was 12 MB); encoding 480 KB takes under a second natively. Task 13 re-measures on the real 10% Pack text and records native peak memory. The Iteration 1 Properties 1 to 3 pass unchanged; the golden constants of `tests/golden.rs` were taken again for `FCM2`; the baseline does not use the Codec and its images are identical.

#### Implementation notes: task 7 (Open_Template)

- `reader/open.html` is 10,125 bytes (report line, no limit). It uses `@KEY@` and `@PAYLOAD@` once each. The page exports its functions (`openPayload`, `parseContainer`, `decodeText`, `formulaPics`, `sections`, `refs`, `mathml`, `P`, `K`, `carried`) under `typeof module !== "undefined"`; Node runs the script text of a page decoded as windows-1252.
- Math_Renderer: a run of digits is one `<mn>`; `.` or `,` joins it only when a digit follows (so `x_1, x_2` keeps its comma as an operator). Minus is U+2212, `'` is U+2032, all written as numeric character references so the page stays ASCII. `\sqrt[n]{x}` is `<mroot>`; a string with `&` or `\\` is an `<mtable>`.
- MathML support is tested at run time (an `<mspace>` of 23 px must measure 20 px or more); the page falls back to the raw LaTeX in `<code>` when it does not, or when `mathml` throws.
- The `open_check.js` template mode checks the Rust `byte_to_char` table against `TextDecoder("windows-1252")`, the Math_Renderer verdicts on `latex_cases.tsv` and all 250 cache lines (well-formed output), and Text_Stream splitting. Page mode is run on a built `2a` page (task 7) and on every `OPEN.HTM` of the bench images (task 11.3).
- `mathcheck` is a `flopdy` example (task 7.3). A headless Chrome screenshot of its page for the first 42 readings looks right (fractions, roots, overlines, dots, sets); the by-eye check of all 250 stays PENDING HUMAN.

#### Implementation notes: task 9 (Packer)

- `Section` got `stem_title: bool` (set by the Ingester when the title is the file stem). The Packer writes such titles as `<book> · <stem>` into the Text_Stream (ruling 6).
- `prefix_search` is a separate pure function (binary search, then walk up while the next prefix fits); it is tested with a noisy size function. `fits(k)` builds the file of the first k Sections and is memoised in a `HashMap`; pictures are encoded once per key (`Memo`), in parallel with rayon, and in first-use order so the output does not depend on thread timing. `Assets.formulas` is only looked up.
- The Decoder_Wasm is deflated once per run (zopfli, raw deflate), not per probe.
- `SectionStat.text_bytes` is 0 for single-file Pipelines (one stream for all Sections); `Pack` carries the totals (`text_bytes`, `figures_bytes`, `formulas_bytes`), the Escape_Key, the escape overhead, `formulas_text`, `distinct_latex`, and for `2b`/`2c` the Codec and zopfli sizes of the final Text_Stream.
- Pipeline properties 10 to 12 and 14 use 24 cases each. The `baseline` hash test (`pack_baseline_output_is_unchanged`) has the value that the code before this task produced (checked in a worktree of the previous commit).
- Bench: `bench.rs` was changed only as far as needed to compile (an `Assets` value and `Granularity::Fine` for the new names); the V2 table is task 11.

#### Found in task 13: the pixel limit of the Bitmap_Stream

The first draft limited the total of a Bitmap_Stream to 2^24 pixels (requirement 11.5). The real Maths Disk carries 5,316 unread Formulas of 75,139,156 pixels in total (10% Reserve), so the Decoder_Wasm answered "decoder error 5" when headless Chrome opened a real `2b` page (found by opening the extracted `OPEN.HTM`; the unit tests used small lists and the Packer only encodes). The limit is now 2^28 (the work a damaged header can ask for); a single picture is still at most 4096 x 4096 and only one picture is allocated at a time. Requirement 11.5, this design and the test were changed, `reader/reader.wasm` was rebuilt, and the `2b` images were made again.
