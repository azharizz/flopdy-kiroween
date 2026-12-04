# Requirements Document

## Introduction

Iteration 2 of Flopdy turns the baseline into three Pipelines that each write the whole Pack as ONE file, so no cluster is left half empty. It adds three things the baseline lacks: finer Sections, Formulas carried as text, and unread Formulas carried as pure black-and-white bitmaps. It also puts the context-mixing Codec to real use for the text.

The three new Pipelines differ only in how the Reader decodes the text and the Formula pictures:

| Pipeline | Reader kind | Text | Unread Formula pictures | Files on the Disk |
|---|---|---|---|---|
| `2a` | Built-in reader (self-opening) | max gzip (zopfli, gzip format with CRC-32), decoded by the browser (`DecompressionStream("gzip")`) | 1-bit PNG | `OPEN.HTM` |
| `2b` | Carried reader (self-opening) | Codec, decoded in the page by a WASM decoder that travels inside `OPEN.HTM` | one bitmap stream | `OPEN.HTM` |
| `2c` | Installed reader | Codec, decoded by the native program `flopdy read` | one bitmap stream | `DATA.FLP` |

The Iteration 1 `baseline` Pipeline stays exactly as it is and stays re-runnable. Its images must be byte-identical to the Iteration 1 record in `docs/BENCHMARKS.md`.

On a self-opening Disk (`2a`, `2b`) the binary payload sits inside `OPEN.HTM` as a JavaScript string in a windows-1252 page. Only bytes that the HTML parser or the JavaScript parser would change are escaped (about 1.5% overhead, against 33% for base64). The payload is XORed with the one-byte key that needs the fewest escapes. The exact escape rules and the byte-to-character mapping are fixed in Requirement 5.

Where the brief was unclear, this spec follows `docs/RESEARCH.md` §6.2 (browser built-ins first, a codec only when it pays for its decoder), §6.5 (plain `extern "C"` WASM, own container format) and §6.9 (the reader travels on the Disk as HTML and uses only browser built-ins). Each such choice is listed in the Assumptions at the end and in the Decisions table of `design.md`.

The Disk rules that never bend apply to every Pipeline: the textbook's words are never changed (decoded text is byte-identical to the ingested text); every byte on the Disk earns its place (the Reader KB column reports what is not content); `2a` and `2b` open with nothing installed; the budget is counted in clusters of a real FAT12 image (2,847 data clusters, 2,562 with the 10% Reserve).

Reference results from the author's earlier prototype of this design (10% Reserve) are recorded as targets, not as pass or fail: `2b` science about 64,000 Words and 294 Figures; `2b` maths about 50,000 Words, 485 Figures and 5,561 Formulas (245 as text).

Terms from `GLOSSARY.md` (Disk, Disk budget, Reserve, Pack, Reader, Built-in reader, Carried reader, Installed reader, Self-opening, Section, Formula, Formula cache, Figure, Readable floor, Content per disk, Iteration, Benchmark disks) keep their exact meanings. Terms of `.kiro/specs/baseline-pipeline/requirements.md` (Cluster, Used_Clusters, Cluster_Budget, Reserve_Setting, Science_Disk, Maths_Disk, Disk_Image, Word, Picture_Index, Fat_Writer, Ingester, Image_Encoder, Packer, Codec, Reader_Wasm, Flopdy_CLI, Bench_Table) also apply.

## Glossary

Terms below are specific to this spec.

- **Pipeline_Name**: One of `baseline`, `2a`, `2b`, `2c`. The default is `baseline`. The name `1` is not a Pipeline_Name.
- **Single_File_Pack**: A Pack whose files are exactly one file in the root of the Disk_Image and no directory (`OPEN.HTM` for `2a` and `2b`, `DATA.FLP` for `2c`).
- **Container**: The binary format that holds all content of a Single_File_Pack. It is the whole of `DATA.FLP` and the Payload of `OPEN.HTM`. Layout in `design.md`.
- **Container_Mode**: The first byte of the Container. `0` = browser-coded (text as gzip, Formula pictures as 1-bit PNG). `1` = Codec-coded (text as Codec stream, Formula pictures as one Bitmap_Stream).
- **Payload**: The Container bytes of a self-opening Disk, before XOR and escaping.
- **Page_Payload**: The Payload after XOR with the Escape_Key and after escaping, as written inside the JavaScript string of `OPEN.HTM`.
- **Escape_Key**: The one-byte XOR key, 0 to 255, chosen by Requirement 5.3.
- **Open_Template**: The file `reader/open.html`, from which the Packer produces `OPEN.HTM` for `2a` and `2b`. The Iteration 1 file `reader/builtin.html` is not changed and is used only by `baseline`.
- **Carried_Block**: The part of the Open_Template between the markers `/*@CARRIED*/` and `/*@END*/`. The Packer removes it for `2a`.
- **Math_Block**: The part of the Open_Template between the markers `/*@MATH*/` and `/*@END*/`. It holds the Math_Renderer.
- **Text_Stream**: The text of all packed Sections, with titles and Ref_Tokens, in the format of Requirement 4. It is the only input of the text compressor.
- **Ref_Token**: The short code that follows each U+FFFC marker in the Text_Stream and says which picture or Formula text sits there.
- **Fine_Section**: A Section made by the Fine_Split. The baseline keeps whole chapters.
- **Fine_Split**: The Section rule of Requirement 2, used by `2a`, `2b` and `2c`.
- **Formula_Text**: A Formula carried as its LaTeX string inside the Text_Stream.
- **Formula_Picture**: A Formula carried as a picture (`2a`: 1-bit PNG; `2b`, `2c`: one Bilevel_Bitmap in the Bitmap_Stream).
- **Latex_Subset**: The LaTeX commands and characters that the Math_Renderer draws, defined in Requirement 10. A Formula whose LaTeX is outside it is a Formula_Picture.
- **Latex_Check**: The Rust function `flopdy::latex::check` (in the `flopdy` crate) that accepts exactly the Latex_Subset.
- **Math_Renderer**: The JavaScript function in the Math_Block that turns an accepted LaTeX string into MathML.
- **Bilevel_Bitmap**: A pure black-and-white picture of an unread Formula: ink or paper per pixel, full source height, empty left and right columns trimmed.
- **Bitmap_Stream**: All Bilevel_Bitmaps of a Pack coded in ONE arithmetic-coded stream by a pixel-context model in the Codec crate.
- **Decoder_Wasm**: The file `reader/reader.wasm`: the Reader_Wasm decoder built for size and committed to the repository.
- **Reader_Script**: `scripts/build-reader.sh`. It builds the Decoder_Wasm.
- **Bench_Table_V2**: The Bench_Table of Iteration 2 Pipelines: the 11 columns of Iteration 1 plus the column "Formulas (as text)" directly after "Formulas".
- **Prefix_Search**: The rule of Requirement 12 that picks the longest run of Sections, from the first, that fits the Cluster_Budget.

## Requirements

### Requirement 1: Pipelines and names

**User Story:** As a researcher, I want three new Pipelines next to the untouched baseline, so that each Reader kind is measured on the same two Disks.

#### Acceptance Criteria

1. THE Flopdy_CLI SHALL accept the Pipeline_Names `baseline`, `2a`, `2b` and `2c` in `flopdy bench <extracted-dir> <out-dir> [pipeline]`.
2. WHERE the `[pipeline]` argument is omitted, THE Flopdy_CLI SHALL use `baseline`.
3. IF the `[pipeline]` argument is `1` or any other name outside the four Pipeline_Names, THEN THE Flopdy_CLI SHALL exit with status 2, print the name given and print the list `baseline, 2a, 2b, 2c`.
4. WHEN `flopdy bench ../data/extracted <out-dir> baseline` runs, THE Flopdy_CLI SHALL write four Disk_Images whose SHA-1 hashes equal the four hashes recorded in the Iteration 1 section of `docs/BENCHMARKS.md`, and SHALL print the Iteration 1 Bench_Table of 11 columns unchanged.
5. THE Packer SHALL NOT read the Formula_Cache_File, the Open_Template or the Decoder_Wasm when the Pipeline is `baseline`.
6. THE Flopdy_CLI SHALL provide the subcommand `flopdy read <DATA.FLP> [<out.html>]` of Requirement 9.
7. THE `flopdy bench` argument rules of Iteration 1 (usage line, exit status 2 for missing arguments, exit status 1 for a missing directory, creation of `<out-dir>`) SHALL stay as they are.

### Requirement 2: Finer Sections

**User Story:** As a researcher, I want chapters split into sub-sections for the new Pipelines, so that a Disk fills to its last few kilobytes instead of stopping before a large chapter.

#### Acceptance Criteria

1. THE Ingester SHALL provide the Fine_Split as an option of `ingest`, selected by the caller. The default and the baseline SHALL keep one Section per chapter exactly as in Iteration 1.
2. WHEN the Fine_Split is selected and a chapter has more than one direct child `<div class="section">`, THE Ingester SHALL make one Section for each such child.
3. WHEN the Fine_Split is selected, THE Ingester SHALL make the content before the first sub-section a Section of its own, and SHALL make the content between two sub-sections, and after the last one, a Section of its own, in document order. A run with no text and no picture SHALL NOT make a Section.
4. WHEN a chapter has exactly one direct child `<div class="section">` or none, THE Ingester SHALL keep the chapter as one Section, also under the Fine_Split.
5. WHEN a spine document has no chapter div, THE Ingester SHALL apply rules 2 to 4 to the direct children of its `body`.
6. WHEN the Fine_Split is selected, THE Ingester SHALL take the title of a Section from its first non-empty `h1`, `h2` or `h3` in document order, and SHALL otherwise use the file stem as in Iteration 1.
7. FOR ALL chapters, THE texts of the Fine_Sections of the chapter, joined with a blank line (`\n\n`), SHALL equal the text of the whole chapter, and the pictures of the Fine_Sections joined in order SHALL equal the pictures of the whole chapter (nothing lost, nothing added, order kept).
8. THE Ingester SHALL return the Fine_Sections in book order with ids from 0, and the same Extracted_Dir read twice SHALL give identical Fine_Sections.
9. THE Bench_Table_V2 SHALL use the Fine_Section count as the total in the Sections column for `2a`, `2b` and `2c`.

### Requirement 3: One file, one Container

**User Story:** As a developer, I want the whole Pack in one file, so that no cluster is half empty and the file system holds no directory.

#### Acceptance Criteria

1. THE Packer SHALL write the Pack of `2a` and `2b` as exactly one root file `OPEN.HTM`, and the Pack of `2c` as exactly one root file `DATA.FLP`, with no `I/` directory and no other entry.
2. THE Packer SHALL count the Used_Clusters of a Single_File_Pack as `ceil(file length / 512)`, and `fat::write_image` SHALL report the same number (the Fat_Writer is the oracle).
3. THE Container SHALL start with one magic byte `0xF2` (format version 2), then the byte Container_Mode, then the byte lengths of its parts as unsigned LEB128 varints, then the parts, in the layout fixed in `design.md`.
4. FOR ALL valid part lists, THE Container parser SHALL return the parts that the Container builder was given (round-trip property).
5. IF a Container is truncated, has a length that runs past its end, has an unknown Container_Mode or has a varint longer than 10 bytes, THEN THE Container parser SHALL return an error and SHALL NOT panic.
6. THE Container SHALL hold, in this order: the Decoder_Wasm (Container_Mode 1 inside `OPEN.HTM` only, else zero bytes), the compressed Text_Stream, the Bitmap_Stream (Container_Mode 1) or nothing (Container_Mode 0), every Figure as its AVIF bytes in Figure number order, and every 1-bit PNG in Formula picture number order (Container_Mode 0 only).
7. THE Packer SHALL carry each Figure as one AVIF file made with the Iteration 1 settings (longest side 320 px, never enlarged, quality 35), stored once per distinct Figure.
8. THE Packer SHALL carry every Figure of every packed Section and SHALL NOT omit a Figure to save space.
9. WHEN the same inputs are used twice, THE Packer SHALL produce byte-identical files.

### Requirement 4: Text_Stream and Ref_Tokens

**User Story:** As a teacher, I want the words exactly as in the book, so that nothing a child reads has been changed.

#### Acceptance Criteria

1. THE Text_Stream SHALL be the UTF-8 bytes of, for each packed Section in book order, `title`, the byte U+0001, then the body, with the Sections separated by the byte U+0000.
2. THE body SHALL be the Section text with every U+FFFC marker followed at once by one Ref_Token. Apart from the Ref_Tokens, the body SHALL equal the Section text byte for byte.
3. THE Ref_Token SHALL have one of these forms, where `id` is a decimal number without leading zeros and `latex` is a LaTeX string: `F<id>;` (Figure), `m<id>;` (Formula_Picture, inline), `M<id>;` (Formula_Picture, block), `x<latex>` followed by the byte U+0003 (Formula_Text, inline), `X<latex>` followed by the byte U+0003 (Formula_Text, block).
4. THE Packer SHALL number Figures from 0 and Formula_Pictures from 0, each in order of first use in book order and without gaps. A picture used again keeps its number.
5. IF a Section title or text contains the byte U+0000, U+0001 or U+0003, THEN THE Packer SHALL return an error that names the Section, and SHALL NOT change the text.
6. FOR ALL Sections, removing the Ref_Tokens from the body SHALL give the Section text, and splitting the Text_Stream SHALL give back the titles and bodies (round-trip property).
7. WHEN a Reader decodes the text of a Pack, THE Reader SHALL return text byte-identical to the Text_Stream the Packer built (wording exact), for the browser-coded text of `2a` and for the Codec-coded text of `2b` and `2c`.

### Requirement 5: Page Payload in a windows-1252 page

**User Story:** As a developer, I want the binary payload inside `OPEN.HTM` with almost no overhead, so that bytes go to the textbook and not to encoding.

#### Acceptance Criteria

1. THE Packer SHALL write `OPEN.HTM` with these properties: no byte order mark; the declaration `<meta charset=windows-1252>` within the first 1,024 bytes; every byte outside the Page_Payload is ASCII; the Page_Payload sits inside one JavaScript template literal (backquoted string).
2. THE Packer SHALL XOR every Payload byte with the Escape_Key and write the Escape_Key into the page as a decimal number.
3. THE Packer SHALL choose the Escape_Key as the value k in 0 to 255 that minimises the number of Payload bytes `b` for which `b XOR k` is 0x00, 0x0D, 0x5C or 0x60. Ties go to the smallest k.
4. THE Packer SHALL write each coded byte `c` as a single byte, except for these escapes, which are ASCII text: 0x5C as `\\`; 0x60 as `` \` ``; 0x0D as `\r`; 0x00 as `\0` (or `\x00` when the next coded byte is an ASCII digit 0x30 to 0x39); 0x24 as `\$` when the next coded byte is 0x7B; 0x2F as `\/` and 0x21 as `\!` when the previous coded byte is 0x3C (the escape sits after the `<`, because the HTML tokenizer does not read JavaScript escapes: `\<` would leave `</` intact). A line feed (0x0A) SHALL be written as is.
5. THE Packer SHALL NOT escape any other byte. In particular the bytes 0x80 to 0x9F, 0xA0 to 0xFF and the five bytes the standard leaves without a letter (0x81, 0x8D, 0x8F, 0x90, 0x9D) are written as is.
6. THE Reader SHALL map each character of the decoded string to a byte as follows: a code point below 256 maps to the same value; the 27 code points that windows-1252 assigns to bytes 0x80, 0x82 to 0x8C, 0x8E, 0x91 to 0x9C, 0x9E and 0x9F (table in `design.md`) map back to those bytes; any other code point makes the Reader show the message "This disk could not be opened" with the position of the character. The five bytes without a letter come back as U+0081, U+008D, U+008F, U+0090 and U+009D (Encoding Standard) and map by the first rule.
7. FOR ALL byte strings and all Escape_Keys, reading the escaped text as a template literal and applying the mapping of rule 6 and the XOR SHALL return the original bytes (round-trip property).
8. THE escaped Page_Payload SHALL contain no byte sequence `</`, no `<!` (the escaped forms are `<\/` and `<\!`), no unescaped CR (0x0D), no NUL, no unescaped backquote and no `${`.
9. THE Packer SHALL report the escape overhead (escaped length minus Payload length) as part of Reader KB, and the overhead SHALL be at most 2.0% of the Payload length for the real Disks.
10. IF the Open_Template or any non-payload part of the page contains a non-ASCII byte, THEN THE Packer SHALL return an error.

### Requirement 6: Built-in reader (`2a`)

**User Story:** As a teacher, I want the Disk to open in an ordinary browser with nothing installed, so that I can read it today.

#### Acceptance Criteria

1. THE Open_Template SHALL be one HTML file (Carried_Block, Math_Block and all code included; its size is a report line in `docs/BENCHMARKS.md`, not a limit) that loads no script, style, font or image from the network and contains no `http://` or `https://` reference.
2. WHEN the Packer builds `2a`, THE Packer SHALL remove the Carried_Block from the page, so that no byte of WASM-loading code is paid for on a Built-in reader.
3. THE Packer SHALL compress the Text_Stream of `2a` as one gzip stream with zopfli (maximum compression), and the page SHALL decode it with `DecompressionStream("gzip")`, so that the CRC-32 of gzip checks the words.
4. THE Packer SHALL carry every Formula_Picture of `2a` as a 1-bit PNG, and every Formula_Picture SHALL be the same Bilevel_Bitmap that `2b` and `2c` carry.
5. WHEN `OPEN.HTM` is opened from a mounted Disk in Chrome, Edge or Firefox, THE page SHALL list the Sections in book order, and WHEN the teacher picks a Section, THE page SHALL show its text, its Figures, its Formula_Text as MathML and its Formula_Pictures. This check is PENDING HUMAN.
6. THE page SHALL show Figures and Formula_Pictures from `data:` URLs made in the page, and SHALL NOT use `fetch`, `blob:` URLs or any second file.
7. THE page SHALL put book text into the page only as text nodes (`textContent`), never as HTML.
8. IF the Payload cannot be decoded, THEN THE page SHALL show a message that says the disk could not be opened and why, instead of a blank page.
9. IF one Section's picture cannot be decoded, THEN THE page SHALL show a marker naming the picture and SHALL keep the other Sections usable.
10. THE page SHALL work with the Disk mounted read-only and SHALL write nothing.
11. THE minimum browser versions SHALL be written in `docs/BENCHMARKS.md` and in the page's error message: Chrome and Edge 109 or newer, Firefox 113 or newer (`DecompressionStream` with `gzip` and `deflate-raw`, MathML Core, `TextDecoder("windows-1252")`). Safari is not covered.
12. WHEN the browser does not support MathML or `mathml` throws, THE page SHALL show the raw LaTeX in a `<code>` element.
13. WHEN a Section title is the file stem (no heading), THE Packer SHALL write the Text_Stream title as `<book> · <stem>` (book name, space, U+00B7, space, file stem), so that the nav can tell equal stems of different books apart. The words of the book are not changed: the stem is not book text.

### Requirement 7: Codec for the text (`2b`, `2c`)

**User Story:** As a researcher, I want the context-mixing Codec to carry the text, so that its gain over gzip is measured on real books.

#### Acceptance Criteria

1. THE Packer SHALL compress the Text_Stream of `2b` and `2c` with `flopdy_codec::encode`.
2. THE Codec SHALL keep the properties of Iteration 1: round trip, determinism, errors without panic, and `std`-only code that builds for `wasm32-unknown-unknown`.
3. WHEN the Text_Stream of the 10% Reserve Pack of `2b` of the Science_Disk and of the Maths_Disk is compressed by the Codec and by zopfli gzip, THE Codec output SHALL be at most 0.75 times the zopfli output on each Disk (at least 25% smaller). The expected value is about 0.70.
4. THE Flopdy_CLI SHALL print, in the note lines of `2b` and `2c`, the Codec size, the zopfli size of the same Text_Stream and their ratio.
5. IF the Codec in its Iteration 1 form misses the threshold of 7.3, THEN THE Codec SHALL be extended (more contexts, a long-repeat matcher) until it passes, and `design.md` SHALL record what was added. A change of the model SHALL change the stream magic from `FCM1` to `FCM2`.
6. THE Codec SHALL use integer arithmetic only, so that the native decoder and the WASM decoder give identical bytes.

### Requirement 8: Carried reader and Decoder_Wasm (`2b`)

**User Story:** As a developer, I want a small decoder inside the page, so that a Disk with our own codec still opens with nothing installed.

#### Acceptance Criteria

1. THE Reader_Script `scripts/build-reader.sh` SHALL build `crates/reader-wasm` for `wasm32-unknown-unknown` in release mode, run `wasm-opt -Oz` with `--strip-debug` and `--strip-producers`, and write `reader/reader.wasm`.
2. THE repository SHALL contain the built `reader/reader.wasm` (committed), and the Packer SHALL embed it with `include_bytes!`, so that `cargo build` needs no WASM toolchain.
3. THE Reader_Script SHALL print the size of `reader/reader.wasm` in bytes. The Iteration 2 target is at most 25,000 bytes (Iteration 1: 30,392 bytes before `wasm-opt`). The size is recorded, not a pass or fail limit.
4. THE Packer SHALL carry the Decoder_Wasm in the Container of `2b` as a raw deflate stream (zopfli), and the page SHALL inflate it with `DecompressionStream("deflate-raw")` and start it with `WebAssembly.instantiate` and no imports.
5. THE Reader_Wasm SHALL export `alloc`, `dealloc`, `decode` (Codec text) and `decode_bitmaps` (Bitmap_Stream). `decode_bitmaps` SHALL return, for the Bitmap_Stream, a table of one 1-bit BMP file per picture in the format of `design.md`.
6. IF the input of `decode` or `decode_bitmaps` is not valid, THEN THE Reader_Wasm SHALL return a null pointer and an error code, and SHALL NOT trap.
7. WHEN a test encodes a text with the current Codec and decodes it with `reader/reader.wasm` in Node, THE result SHALL equal the text. This detects a Decoder_Wasm that is older than the Codec.
8. THE size of the Decoder_Wasm as carried (after deflate-raw) SHALL count in Reader KB, and Reader KB for `2b` SHALL include it.

### Requirement 9: Installed reader (`2c`)

**User Story:** As a teacher at a school with an installed program, I want the Disk to hold only data, so that no byte is spent on a page or a decoder.

#### Acceptance Criteria

1. THE Packer SHALL write the Pack of `2c` as one file `DATA.FLP` holding a Container of Container_Mode 1 with a Decoder_Wasm part of zero bytes, and no page.
2. WHEN `flopdy read <DATA.FLP> [<out.html>]` runs, THE Flopdy_CLI SHALL parse the Container, decode the Codec text and the Bitmap_Stream with the native Codec, build a Container_Mode 0 Container (text as gzip, Formula_Pictures as 1-bit PNG, Figures as they are) and write a page made from the Open_Template without the Carried_Block.
3. WHEN `<out.html>` is not given, THE Flopdy_CLI SHALL write the page to `flopdy-read.html` in the system temporary directory. THE Flopdy_CLI SHALL print the path it wrote and SHALL NOT write to the folder of `DATA.FLP`.
4. THE page from `flopdy read` SHALL show the same Sections, text, Figures and Formulas as the page of `2a` would show for the same Pack.
5. IF the file is missing, unreadable or not a valid Container, or the Codec stream is damaged, THEN THE Flopdy_CLI SHALL exit with status 1 and print the file name and the reason.
6. IF `flopdy read` has no argument, THEN THE Flopdy_CLI SHALL exit with status 2 and print `usage: flopdy read <DATA.FLP> [<out.html>]`.
7. FOR ALL Packs, the text decoded by `flopdy read` SHALL equal the Text_Stream the Packer built.
8. WHEN `flopdy read` opens the `2c` Disk_Image content in a browser, THE check that the page opens and shows the Sections is PENDING HUMAN.

### Requirement 10: Formulas as text

**User Story:** As a teacher, I want Formulas written as maths text, so that they stay sharp at any size and cost a few bytes each.

#### Acceptance Criteria

1. THE Packer SHALL look up each Formula picture of a packed Section in the Formula cache by the file stem of the picture path (the name before the extension, for example `9b3ecd4f5f0cc174717f19cec0743fcd`). The Flopdy_CLI SHALL embed `formulas/gr10-maths.tsv` with `include_str!` and parse it with the Iteration 1 parser.
2. WHEN the stem is in the Formula cache and its LaTeX is accepted by the Latex_Check, THE Packer SHALL carry the Formula as Formula_Text in the Text_Stream and SHALL NOT carry a picture for it.
3. WHEN the stem is not in the Formula cache, or its LaTeX is empty or is rejected by the Latex_Check, THE Packer SHALL carry the Formula as a Formula_Picture.
4. THE Latex_Subset SHALL be exactly: the letters, digits and the characters `space , . ; + - = < ( ) [ ] | '` (the characters the 250 readings use); the commands `\frac{}{}`, `\sqrt{}`, `\sqrt[]{}`, `\overline{}`, `\dot{}`, `\text{}`, `\mathbb{N}`, `\mathbb{Z}`, `\mathbb{Q}`, `\mathbb{R}`, `\left(`, `\right)`, `\ldots`, `\pi`, `\approx`, `\ne`, `\therefore`, `\,`, `\{`, `\}`, and the line break `\\`; `^` and `_` with one character or one `{}` group; `&` as alignment mark between lines. Braces SHALL balance, `\text{}` SHALL hold no `{`, `}` or `\`, and nesting SHALL be at most 8 levels deep.
5. THE Latex_Check SHALL return an error that names the first position and the reason for any LaTeX outside the Latex_Subset, SHALL NOT panic on any input (also not on invalid UTF-8 bytes or very deep nesting), and SHALL work on bytes, not on `str` slices.
6. THE Math_Renderer SHALL turn every string the Latex_Check accepts into well-formed MathML, escaping `<`, `>` and `&` in text, and SHALL give a multi-line string (`\\`, `&`) as an aligned table.
7. FOR ALL strings, THE Math_Renderer in Node and THE Latex_Check SHALL agree on accept or reject, over the shared corpus `crates/flopdy/tests/fixtures/latex_cases.tsv` and over all lines of the Formula cache.
8. THE `flopdy` crate SHALL provide the example `mathcheck` (it includes `latex.rs` with `#[path]`, because `flopdy` is a binary crate; the Latex_Check lives in `flopdy`, not in the Codec crate, so that it is not compiled into the Decoder_Wasm): `cargo run -p flopdy --example mathcheck -- <cache.tsv> <out.html>` writes one HTML page that shows, for every line of the cache, its number, its LaTeX, the result of the Latex_Check and the rendering by the Math_Renderer code taken from the Math_Block, so that a person can check the 250 readings by eye. The check by eye is PENDING HUMAN.
9. WHEN a Formula has several uses in the packed Sections, THE Packer SHALL write the LaTeX at each use, and the Bench_Table_V2 SHALL count the Formula once.
10. `formulas/README.md` SHALL be updated to say that the picture name in the file is the file stem, that `2a`, `2b` and `2c` read the file and the baseline does not, and how to add entries.

### Requirement 11: Unread Formulas as black-and-white bitmaps

**User Story:** As a researcher, I want Formulas that have no reading yet to cost as little as possible while staying legible, so that the maths Disk holds more than a few chapters.

#### Acceptance Criteria

1. THE Image_Encoder SHALL turn a Formula_Picture into a Bilevel_Bitmap: flatten transparency on white, convert to grey, mark a pixel as ink when its grey value is below 140.
2. THE Bilevel_Bitmap SHALL keep the full height of the source picture, so that the Formula sits on the text line, and SHALL drop every empty column at the left and the right. IF the picture has no ink, THEN THE Bilevel_Bitmap SHALL be one column wide and the full height.
3. THE Codec crate SHALL provide a pixel-context model that codes all Bilevel_Bitmaps of a Pack in ONE Bitmap_Stream, so that a shape learned in one Formula makes the next one cheaper.
4. FOR ALL lists of Bilevel_Bitmaps (including the empty list), decoding the Bitmap_Stream SHALL return the same sizes and pixels (round-trip property).
5. IF the Bitmap_Stream is truncated or not produced by the encoder, or declares a picture larger than 4,096 by 4,096 pixels or more than 2^28 pixels in total, THEN THE decoder SHALL return an error and SHALL NOT panic or allocate the declared size.
6. THE Image_Encoder SHALL write the 1-bit PNG of `2a` from the same Bilevel_Bitmap (grey 1-bit, one IDAT with zopfli, no other chunk), and decoding that PNG SHALL give back the same pixels.
7. THE Bitmap_Stream SHALL be decoded by the native Codec for `2c` and by the Decoder_Wasm for `2b`, and both SHALL return identical pictures.
8. THE measured cost of an unread Formula in the Bitmap_Stream SHALL be recorded in `docs/BENCHMARKS.md` next to the cost of the 1-bit PNG and of the Iteration 1 greyscale PNG. The prototype reference is about 62, 466 and 930 bytes.
9. THE Readable floor SHALL be judged by looking at 20 Formulas of each kind from the real books; the look is PENDING HUMAN.

### Requirement 12: Packing rule for the new Pipelines

**User Story:** As a researcher, I want each Disk filled to the last cluster in book order, so that Content per disk is fair and repeatable.

#### Acceptance Criteria

1. THE Packer SHALL use the Cluster_Budgets of Iteration 1: 2,562 Clusters for "10% Reserve held back" and 2,847 Clusters for "0% (whole disk)".
2. THE Packer SHALL pack the first k Sections of the book list, where the Single_File_Pack of the first k Sections fits the Cluster_Budget and either k is the number of all Sections or the Pack of the first k+1 Sections does not fit (Prefix_Search). THE Packer SHALL NOT skip a Section and take a later one.
3. THE Packer SHALL find k by a search whose result obeys rule 2 even when the compressed size is not exactly monotone in k (a few bytes of difference between a prefix and a longer prefix can happen with a compressor).
4. THE Packer SHALL record the title of the first Section that did not fit, or none when all Sections fit.
5. WHILE the Reserve_Setting is "10% Reserve held back", THE Packer SHALL leave at least 285 Clusters of the Disk unused.
6. THE Packer SHALL pass the final file to the Fat_Writer and SHALL compare the Used_Clusters with its own count; a difference SHALL be an error (`ClusterModelMismatch`).
7. THE Packer SHALL record per Section the Word count, the number of Figures, the number of Formulas, and the new bytes of Figures and of Formula pictures, as in Iteration 1.
8. THE Pipeline SHALL work on the same Figure encodings as Iteration 1 (the encoded-picture cache is reused for identical settings).

### Requirement 13: Benchmark tables

**User Story:** As a researcher, I want one table per Pipeline on both Disks and both Reserve settings, so that the Iteration is compared with the baseline cell by cell.

#### Acceptance Criteria

1. WHEN `flopdy bench <extracted-dir> <out-dir> 2a|2b|2c` runs, THE Flopdy_CLI SHALL build the Science_Disk and the Maths_Disk under both Reserve_Settings and write `science-r10.img`, `science-r00.img`, `maths-r10.img` and `maths-r00.img` into `<out-dir>`.
2. THE Flopdy_CLI SHALL print the Bench_Table_V2: Disk, Reserve, Sections (n/total), Words, Figures, Formulas, Formulas (as text), Reader KB, Text KB, Figures KB, Formulas KB, Used / budget KB.
3. THE Flopdy_CLI SHALL fill the columns as in Iteration 1, with these definitions: Formulas = distinct Formulas of the packed Sections, whether carried as text or as picture, counted by picture key; Formulas (as text) = how many of them are Formula_Text; Text KB = size of the compressed Text_Stream (it includes the LaTeX of Formula_Text); Figures KB = AVIF bytes; Formulas KB = bytes of the 1-bit PNGs (`2a`) or of the Bitmap_Stream (`2b`, `2c`); Reader KB = file length minus Text KB, Figures KB and Formulas KB (page, Container header, Decoder_Wasm, escaping); Used / budget KB = Used_Clusters × 512 over the budget.
4. THE Flopdy_CLI SHALL print, after the table, one note line per row with the first Section not fitted, the Formula uses, the number of distinct LaTeX strings among the Formula_Text, the Escape_Key and the escape overhead in bytes (`2a`, `2b`), and for `2b` and `2c` the Codec size, the zopfli size and the ratio.
5. WHEN `flopdy bench` runs twice on the same inputs, THE Flopdy_CLI SHALL write byte-identical Disk_Images and print an identical table.
6. THE baseline table SHALL keep its 11 columns.

### Requirement 14: Results document

**User Story:** As a researcher, I want the Iteration 2 results written next to the baseline, so that nothing of Iteration 1 is lost.

#### Acceptance Criteria

1. THE Benchmarks_Doc SHALL get a new section `## Iteration 2: self-opening disk` appended at the end. THE Iteration 1 section SHALL stay byte-identical (checked with `git diff`).
2. THE new section SHALL hold one Bench_Table_V2 per Pipeline (`2a`, `2b`, `2c`), each with four rows, the command and the date of each run, the commit, and the Cluster_Budgets.
3. THE new section SHALL record the first Section not fitted for every row, the sizes in bytes of the Open_Template, the page code without payload, the Decoder_Wasm raw and as carried, and the escape overhead.
4. THE new section SHALL compare each Pipeline with the baseline (10% Reserve) in Words, Figures and Formulas, and SHALL state the prototype reference numbers next to the measured ones without calling a difference a failure.
5. THE new section SHALL record the Codec against zopfli (Requirement 7.3) with the measured ratio, and the cost per unread Formula (Requirement 11.8).
6. THE new section SHALL list the checks that ran and the checks that are PENDING HUMAN: open `OPEN.HTM` of `2a` and `2b` in Chrome, Edge and Firefox; `fsck.fat -n` on the images; mount in macOS, Windows and Linux; open the page of `flopdy read` for `2c`; the by-eye checks of the 250 readings (`mathcheck`) and of the bitmaps. None of these SHALL be written as passed unless a person ran it.
7. WHEN `flopdy bench` is re-run on the same inputs, THE numbers in the section SHALL match the printed numbers.

### Requirement 15: Records and review

**User Story:** As the developer, I want the work logged and reviewed, so that the next session knows what happened and what is unverified.

#### Acceptance Criteria

1. WHEN a task of this Iteration changes code, specs or results, THE developer SHALL add a line to `docs/KIRO_LOG.md`.
2. THE `.kiro/specs/self-opening-disk/requirements.md` SHALL NOT be edited after it is approved. Changes go into `design.md` with the reason.
3. THE last build task SHALL be a review by the agent `flopdy-reviewer`, which reports and does not write. A later, separate task SHALL answer its findings one by one.
4. THE Iteration SHALL end with `cargo test --workspace` passing and `cargo test -p flopdy --release -- --ignored` passing or each failure listed.

## Assumptions and open points for review

1. **Pipeline names.** `baseline` stays the default and stays valid. `1` is not added as an alias: the name `baseline` is what Iteration 1 recorded and a second name for one Pipeline would need its own tests. The three new names are `2a`, `2b`, `2c`, as in the brief.
2. **Formula key is the file stem.** The committed `formulas/gr10-maths.tsv` has 250 lines whose first column is a 32-character hex name that is the file stem of `OPS/xhtml/maths10/equation/<name>.png`. `formulas/README.md` of Iteration 1 says "picture path". The real file wins; Requirement 10.10 fixes the README.
3. **Formula count of the prototype.** The prototype's "245 as text" counts distinct LaTeX strings (the 250 readings hold 245 distinct strings). Requirement 13.3 counts distinct pictures, so the measured value may be up to 5 higher. The note line prints both.
4. **Latex_Subset is what the 250 readings use.** It is the set of commands in the committed cache plus nothing else (YAGNI). A new reading with another command falls back to a picture until the subset and the Math_Renderer grow together. The prototype's longer symbol table is not copied.
5. **Math is drawn by JavaScript in the page; Rust only checks.** The Math_Renderer lives once, in the Open_Template. The Rust side holds only the Latex_Check (needed by the Packer to decide text or picture) and the `mathcheck` example. The two are tied together by a shared corpus (Requirement 10.7). The alternative, MathML made in Rust inside the WASM decoder, cannot serve `2a`.
6. **Browser-coded text uses gzip (ruling of the user, after the plan review).** The earlier draft chose deflate-raw to save 18 bytes; that loses the CRC-32 that protects the words, and the user asked for max gzip. The Decoder_Wasm stays deflate-raw (WebAssembly validation catches damage). The Iteration 1 template stays on gzip too.
7. **One text stream, not one per Section.** One stream compresses better than many, and `2a` needs no per-Section fallback because a damaged stream is a damaged Disk. The cost is that the whole text is decoded at open time (with the Codec, a few seconds; the page shows "Opening disk…").
8. **Bitmap threshold 140** is taken from the prototype. It is a fixed number; the Readable floor is judged by eye.
9. **Windows-1252 and the five undefined bytes.** The Encoding Standard maps 0x81, 0x8D, 0x8F, 0x90 and 0x9D to U+0081, U+008D, U+008F, U+0090 and U+009D, so they need no escape. The three target browsers follow the standard, but this is PENDING HUMAN. If one fails, those five bytes are written as `\x81` style escapes (about 6% more overhead) and `design.md` records the change.
10. **`flopdy read` writes a page, it does not open a browser.** Opening a program is platform specific. It prints the path.
11. **Integrity.** No checksum covers the Container or the deflate stream. The Codec stream has its own CRC-32. Repair data is the job of the Reserve in a later Iteration.
12. **Contiguous prefix.** The Prefix_Search keeps the Iteration 1 rule of stopping at the first Section that does not fit. Skipping ahead to fill the last bytes is left to a later Iteration.
13. **Figures are unchanged.** AVIF, 320 px, quality 35. Figures are now 65% to 90% of each Disk; changing them is a later Iteration.
14. **Search cost.** Each probe of the Prefix_Search runs the Codec on the whole Text_Stream of the candidate. Runs are slower than the baseline; this is accepted for the benchmark and noted in `BENCHMARKS.md`.

## Amendments

Each change below was made after the build started. Each one was approved by the user, 2026-12-04.

- **11.5** (commit 79fcc93): the Bitmap_Stream pixel limit went from 2^24 to 2^28. Reason: the real Maths Disk has 75,139,156 pixels, which gave decoder error 5.
- **5.4 and 5.8** (commit 6b180bd): the escape comes after `<` (`<\/`, `<\!`) instead of before it (`\<`). Reason: `\<` left `</` visible to the HTML tokenizer.
