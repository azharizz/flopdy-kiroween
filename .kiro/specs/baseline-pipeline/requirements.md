# Requirements Document

## Introduction

Iteration 1 of Flopdy builds the baseline pipeline. The pipeline reads the extracted school books, packs them in book order onto real 1.44 MB floppy images (the two Benchmark disks), and reports how much content fits (Content per disk). The result is the reference measurement that later Iterations must beat.

Each Benchmark disk is measured under two Reserve settings: "10% Reserve held back" and "0% (whole disk)". Each setting is a separate pack run on the same book(s) and is written as its own Disk_Image, so the pipeline produces four Disk_Images and four result rows. The budget is counted in whole 512-byte clusters of the real FAT12 image, exactly as the `fatfs` crate allocates them (file slack and directory clusters included): 2,847 data clusters (1,457,664 bytes) for the whole Disk, and 2,562 clusters (1,311,744 bytes, 1,281 KB) with the 10% Reserve held back.

The Disk root holds exactly two entries: the reader file `OPEN.HTM` and one subdirectory `I/`. The subdirectory holds every picture (Figures and Formula PNGs together) under a decimal number as file name (`I/0`, `I/1`, `I/2`, ...), with no extension. Numbers follow the order of first use, and a picture used more than once is stored once. `OPEN.HTM` carries the picture index (number, kind, format), so the reader needs no file extension.

The baseline compresses the text of each Section with maximum gzip (zopfli), encodes it as base64 and embeds it in the reader file `OPEN.HTM`. The browser decodes the text with its built-in `DecompressionStream`. Figures travel as AVIF files (longest side 320 px, quality 35, one file per distinct Figure). Every Formula travels as a cached greyscale PNG file. The Formula cache file (`formulas/gr10-maths.tsv`) is created and its parser and printer are built and tested in this Iteration, but the Packer does not use the cache to carry Formulas as text until Iteration 2.

In addition, this Iteration delivers a context-mixing text codec (built and tested, but not yet used by the baseline pipeline), a WASM decoder skeleton for that codec, and a Built-in reader template.

The deliverable is a Rust Cargo workspace with three crates (`crates/codec`, `crates/flopdy`, `crates/reader-wasm`), a Formula cache file `formulas/gr10-maths.tsv` with a README, the reader template `reader/builtin.html`, and a results document `docs/BENCHMARKS.md`.

Terms from `GLOSSARY.md` (Disk, Disk budget, Reserve, Pack, Reader, Built-in reader, Section, Formula, Formula cache, Figure, Readable floor, Content per disk, Iteration, Benchmark disks) are used with those exact meanings.

## Glossary

Terms below are specific to this spec. All terms in `GLOSSARY.md` also apply.

- **Workspace**: The Rust Cargo workspace at the repository root.
- **Flopdy_CLI**: The `flopdy` binary in `crates/flopdy`, with the subcommand `bench`.
- **Codec**: The `flopdy-codec` library in `crates/codec`. It holds the context-mixing text compressor (encode and decode).
- **Fat_Writer**: The module `fat.rs`. It writes a FAT12 floppy image using the `fatfs` crate.
- **Picture_Dir**: The single subdirectory `I/` in the root of a Disk_Image. It holds every picture file.
- **Picture_Index**: The list inside the Reader_File that holds, for each picture, its number, its kind (Figure or Formula) and its format (AVIF or PNG).
- **Picture_Number**: The decimal number that is the file name of a picture inside the Picture_Dir (for example `I/12` has Picture_Number 12). Picture_Numbers are assigned from 0 in the order of first use in book order.
- **Ingester**: The module `ingest.rs`. It reads extracted books into Sections, Figures and Formulas.
- **Image_Encoder**: The module `img.rs`. It resizes and encodes Figures and Formula pictures.
- **Packer**: The module `pack.rs`. It runs a pipeline and fills one Disk.
- **Reader_Wasm**: The `reader-wasm` crate in `crates/reader-wasm`. It is a WASM decoder skeleton for the Codec.
- **Builtin_Reader_Template**: The file `reader/builtin.html`. It is the template from which the Packer produces `OPEN.HTM`.
- **Reader_File**: The file `OPEN.HTM` on a Disk. It is the Built-in reader: the Builtin_Reader_Template plus the embedded text of all packed Sections.
- **Embedded_Text**: The base64 text inside the Reader_File, holding the zopfli gzip data of every packed Section.
- **Reader_Code**: The part of the Reader_File that is not Embedded_Text. Its size in bytes is the size of the Reader_File minus the size of the Embedded_Text.
- **Extracted_Dir**: The directory that holds the extracted books (`../data/extracted` by default). The layout under it is fixed by the Ingester design.
- **Disk_Image**: A file of exactly 1,474,560 bytes holding a FAT12 file system with the volume label `FLOPDY`.
- **File_Capacity**: 1,457,664 bytes, the space for file content on a FAT-formatted Disk (from `GLOSSARY.md`).
- **Cluster**: One FAT12 allocation unit of 512 bytes (1 sector per cluster). A Disk_Image has 2,847 data clusters (2,847 × 512 = File_Capacity). The root directory area is not part of the data clusters; the Picture_Dir is a subdirectory and occupies data clusters.
- **Used_Clusters**: The number of data Clusters that `fatfs` has allocated on a Disk_Image, counting file content (with slack up to the next whole Cluster) and the Clusters of the Picture_Dir. A file of zero bytes uses zero Clusters.
- **Reserve_Setting**: One of two budget settings for a pack run: "10% Reserve held back" (Cluster budget 2,562) and "0% (whole disk)" (Cluster budget 2,847).
- **Cluster_Budget**: The maximum Used_Clusters that a pack run may use under a Reserve_Setting. For the 10% setting it is floor(2,847 × 0.9) = 2,562 Clusters (1,311,744 bytes, 1,281 KB). For the 0% setting it is 2,847 Clusters (1,457,664 bytes).
- **Pipeline**: A named recipe that turns Sections, Figures and Formulas into a Pack. This Iteration has one, named `baseline`.
- **Science_Disk**: The Benchmark disk built from Natural Sciences Grade 6, then Natural Sciences Grade 5, then Natural Sciences Grade 4, with the books concatenated in that order (photo-heavy).
- **Maths_Disk**: The Benchmark disk built from Mathematics Grade 10 (formula-heavy).
- **Formula_Cache_File**: The file `formulas/gr10-maths.tsv`. One line per Formula picture: picture name, TAB, LaTeX.
- **Formula_PNG_Cache**: The on-disk cache of encoded greyscale PNG results for Formula pictures.
- **Benchmarks_Doc**: The file `docs/BENCHMARKS.md`.
- **Word**: A maximal run of non-whitespace characters in the text of a Section.
- **Bench_Table**: The table printed by `flopdy bench` and recorded in the Benchmarks_Doc, with exactly these columns in this order: Disk, Reserve, Sections (n/total), Words, Figures, Formulas, Reader KB, Text KB, Figures KB, Formulas KB, Used / budget KB.

## Requirements

### Requirement 1: Cargo workspace

**User Story:** As a developer, I want one Cargo workspace with three crates, so that the codec, the pipeline and the reader build and test together.

#### Acceptance Criteria

1. THE Workspace SHALL contain exactly three member crates: `crates/codec` (package `flopdy-codec`), `crates/flopdy` (binary `flopdy`) and `crates/reader-wasm`.
2. WHEN `cargo build --workspace` runs on a clean checkout, THE Workspace SHALL build the `codec` and `flopdy` crates without errors.
3. WHEN `cargo test --workspace` runs on a clean checkout, THE Workspace SHALL run all tests and report zero failures.
4. THE `flopdy` crate SHALL depend on the `flopdy-codec` crate as a path dependency.

### Requirement 2: Context-mixing text codec

**User Story:** As a developer, I want a lossless context-mixing compressor for text, so that later Iterations can compare it with gzip on real book text.

#### Acceptance Criteria

1. THE Codec SHALL provide an encode function that maps a byte slice to a compressed byte vector.
2. THE Codec SHALL provide a decode function that maps a compressed byte vector to a byte vector.
3. FOR ALL byte slices `b` of up to 1 MiB, THE Codec SHALL satisfy `decode(encode(b)) == b` (round-trip property).
4. THE Codec SHALL encode the empty input and decode the result back to the empty input.
5. WHEN the same input is encoded twice, THE Codec SHALL produce byte-identical output.
6. IF the input to decode is truncated or not produced by encode, THEN THE Codec SHALL return an error value and not panic.
7. WHEN `cargo run --example cm -- <file>` runs, THE Codec example `cm` SHALL encode the file, decode the result, print the original size, the compressed size and the ratio, and exit with status 0 only if the decoded bytes equal the original.
8. WHEN `cargo run --example enc -- <file>` runs, THE Codec example `enc` SHALL print the compressed size of the file in bytes.
9. THE Codec SHALL use only Rust code that compiles for the `wasm32-unknown-unknown` target, so that the same decode logic can run in Reader_Wasm.

### Requirement 3: FAT12 floppy image writer

**User Story:** As a developer, I want to write a real FAT12 1.44 MB floppy image, so that the measurement reflects what fits on a physical Disk and the image mounts on any computer.

#### Acceptance Criteria

1. THE Fat_Writer SHALL write Disk_Images of exactly 1,474,560 bytes.
2. THE Fat_Writer SHALL write the geometry of a 1.44 MB 3.5" floppy: 512 bytes per sector, 1 sector per cluster, 2 FATs, 224 root directory entries, 2,880 total sectors and media descriptor `0xF0`, giving 2,847 data Clusters.
3. THE Fat_Writer SHALL format the Disk_Image as FAT12 with the volume label `FLOPDY`.
4. WHEN a set of root files and Picture_Dir files is given whose Used_Clusters total at most 2,847, THE Fat_Writer SHALL write a Disk_Image that holds every file with identical name and bytes.
5. THE Fat_Writer SHALL accept root file names in uppercase 8.3 form, SHALL accept Picture_Dir file names that are decimal numbers without extension, and SHALL place the Picture_Dir files in the single subdirectory `I/` of the root.
6. THE Fat_Writer SHALL report the Used_Clusters of a Disk_Image as allocated by `fatfs`.
7. WHEN a fresh Disk_Image holds no files, THE Fat_Writer SHALL report 2,847 data Clusters in total and 0 Used_Clusters.
8. WHEN the Fat_Writer writes a file `A.TXT` of 513 bytes and a file `I/0` of 1 byte, THE Fat_Writer SHALL report 4 Used_Clusters (2 for `A.TXT`, 1 for the Picture_Dir and 1 for `I/0`).
9. IF the given files need more than 2,847 Clusters (for example a single file that needs 2,848 Clusters), THEN THE Fat_Writer SHALL return an error that states the number of Clusters needed and the limit of 2,847, and SHALL write no Disk_Image.
10. WHEN the same files are given in the same order, THE Fat_Writer SHALL write byte-identical Disk_Images (no timestamps from the system clock).
11. WHEN a Disk_Image written by the Fat_Writer is checked with a FAT checker on Linux (`fsck.fat -n`), THE checker SHALL report no errors.
12. WHEN a Disk_Image written by the Fat_Writer is mounted on macOS, Windows or Linux, THE operating system SHALL list every file with its original size and bytes.
13. FOR ALL valid sets of files, reading the files back from the Disk_Image written by the Fat_Writer SHALL return the original names, directories and bytes (round-trip property).

### Requirement 4: Ingest books into Sections, Figures and Formulas

**User Story:** As a developer, I want each extracted book read into Sections, Figures and Formulas in book order, so that the Packer can fill a Disk with whole Sections.

#### Acceptance Criteria

1. WHEN the Ingester reads a book from the Extracted_Dir, THE Ingester SHALL return the Sections of that book in book order.
2. WHEN the Ingester reads several books for one Benchmark disk, THE Ingester SHALL return the Sections of the books concatenated in the order the books are listed for that Benchmark disk, with the Sections of each book in book order.
3. THE Ingester SHALL associate each Figure and each Formula with the Section in which the Figure or Formula appears, and SHALL return the source path of each picture.
4. THE Ingester SHALL return, for each Section, its text, its ordered list of Figures and its ordered list of Formulas.
5. THE Ingester SHALL classify each picture as a Formula or a Figure by a single documented rule, so that no picture is counted as both.
6. THE Ingester SHALL return, for each Section, the Word count of its text.
7. WHEN the same Extracted_Dir is read twice, THE Ingester SHALL return identical Sections in identical order.
8. IF a book directory needed by a Benchmark disk is missing from the Extracted_Dir, THEN THE Ingester SHALL return an error that names the missing directory.
9. IF a picture referenced by a Section does not exist on disk, THEN THE Ingester SHALL return an error that names the Section and the missing picture.

### Requirement 5: Image encoding

**User Story:** As a developer, I want Figures resized and encoded as AVIF and Formula pictures encoded as greyscale PNG with caching, so that pictures take little space while Figures stay understandable.

#### Acceptance Criteria

1. WHEN the Image_Encoder receives a Figure whose longest side is more than 320 pixels, THE Image_Encoder SHALL resize the Figure so that the longest side is 320 pixels, keeping the aspect ratio.
2. WHEN the Image_Encoder receives a Figure whose longest side is at most 320 pixels, THE Image_Encoder SHALL encode the Figure at its original size and SHALL NOT enlarge the Figure.
3. THE Image_Encoder SHALL encode each Figure as one AVIF file at quality 35.
4. WHEN the Image_Encoder receives a Formula picture, THE Image_Encoder SHALL convert the picture to greyscale and encode the result as PNG.
5. WHEN a Formula picture has an encoded result already stored in the Formula_PNG_Cache, THE Image_Encoder SHALL return the stored result and SHALL NOT encode the picture again.
6. WHEN the same picture and the same settings are encoded twice, THE Image_Encoder SHALL return byte-identical output.
7. IF a picture cannot be decoded, THEN THE Image_Encoder SHALL return an error that names the picture file.

### Requirement 6: Formula cache file

**User Story:** As a developer, I want a committed Formula cache file for the Grade 10 Mathematics book with a tested parser and printer, so that Iteration 2 can carry Formulas as text.

#### Acceptance Criteria

1. THE Formula_Cache_File SHALL be a UTF-8 text file in which each line holds a picture name, one TAB character, and the LaTeX for that picture.
2. THE Formula_Cache_File SHALL hold at most one line for each picture name.
3. THE Formula_Cache_File SHALL be accompanied by `formulas/README.md`, which states the line format, the source book, how each LaTeX string was produced, how to add entries, and that the baseline pipeline does not yet use the file.
4. THE Flopdy_CLI SHALL include a parser and a printer for the Formula_Cache_File.
5. FOR ALL valid Formula cache contents, parsing then printing then parsing SHALL produce an equivalent set of entries (round-trip property).
6. IF a line of the Formula_Cache_File has no TAB or has an empty picture name, THEN THE parser SHALL return an error that gives the line number.
7. IF two lines of the Formula_Cache_File have the same picture name, THEN THE parser SHALL return an error that gives both line numbers.

### Requirement 7: Baseline pipeline and Pack

**User Story:** As a researcher, I want the baseline pipeline to fill one Disk in book order under each Reserve_Setting, so that Content per disk is a fair, repeatable baseline.

#### Acceptance Criteria

1. THE Packer SHALL use a Cluster_Budget of 2,562 Clusters (1,311,744 bytes) for the Reserve_Setting "10% Reserve held back" and 2,847 Clusters (1,457,664 bytes) for the Reserve_Setting "0% (whole disk)".
2. THE Packer SHALL count the budget in Used_Clusters as allocated by `fatfs` through the Fat_Writer, including cluster slack of every file and the Clusters of the Picture_Dir.
3. THE Packer SHALL compress the text of each Section with gzip at the maximum compression level using zopfli, encode the result as base64, and place the result in the Embedded_Text.
4. THE Packer SHALL produce the Reader_File `OPEN.HTM` from the Builtin_Reader_Template and the Embedded_Text, and SHALL include the Reader_File in every Pack.
5. THE Packer SHALL carry each Figure as one AVIF file from the Image_Encoder, and each Formula as one greyscale PNG file from the Image_Encoder, with every such file stored in the Picture_Dir under its Picture_Number as file name.
6. THE Packer SHALL place exactly two entries in the root of the Disk: the Reader_File `OPEN.HTM` and the Picture_Dir `I/`.
7. THE Packer SHALL assign Picture_Numbers as decimal numbers from 0, in the order of first use in book order, without gaps.
8. WHEN a picture is used more than once, THE Packer SHALL store the picture once, under one Picture_Number, and SHALL identify the picture by its source path.
9. THE Packer SHALL write the Picture_Index into the Reader_File, giving for each stored picture its Picture_Number, its kind (Figure or Formula) and its format (AVIF or PNG).
10. THE Packer SHALL count the Used_Clusters of the Reader_File, of the Picture_Dir and of every picture file against the Cluster_Budget.
11. WHEN the Packer adds a Section, THE Packer SHALL add the Embedded_Text, all picture files of that Section that are not yet stored, and the matching Picture_Index entries together, or none of them.
12. WHEN the next Section in book order does not fit in the remaining Cluster_Budget, THE Packer SHALL stop and SHALL NOT add that Section or any later Section.
13. THE Packer SHALL add Sections in book order starting from the first Section of the book list of the Benchmark disk.
14. WHILE the Reserve_Setting is "10% Reserve held back", THE Packer SHALL leave at least 285 Clusters (2,847 − 2,562) of the Disk unused.
15. WHEN the Packer finishes a pack run, THE Packer SHALL pass the Pack files to the Fat_Writer, and the resulting Disk_Image SHALL hold the whole Pack.
16. WHEN the same Extracted_Dir is used twice, THE Packer SHALL produce byte-identical Packs.
17. THE Packer SHALL record, for each Section added, the Word count, the number of Figures, the number of Formulas, and the bytes of Embedded_Text, Figure files and Formula files (a picture stored once is counted in the Section that first uses it).
18. WHERE the pipeline name `baseline` is given, THE Packer SHALL use the pipeline defined in this requirement.
19. THE Packer SHALL NOT read the Formula_Cache_File.

### Requirement 8: Readable floor in the baseline

**User Story:** As a researcher, I want the baseline to respect the Readable floor, so that the measured Content per disk counts only readable content.

#### Acceptance Criteria

1. WHEN the Embedded_Text of a Section is decoded from base64 and decompressed, THE Reader SHALL return text byte-identical to the Section text produced by the Ingester (wording exact).
2. THE Packer SHALL carry every Figure of an added Section in the Pack and SHALL NOT omit a Figure to save space.
3. THE Packer SHALL apply the Figure settings of Requirement 5 (longest side 320 pixels, never enlarged, quality 35) to every Figure it carries. These settings are fixed for this Iteration.
4. WHEN a Section is added to a Pack, THE Packer SHALL carry every Formula of that Section as a greyscale PNG file, with none omitted.

### Requirement 9: Benchmark command

**User Story:** As a researcher, I want one command that builds both Benchmark disks under both Reserve settings and prints Content per disk, so that every Iteration is measured the same way.

#### Acceptance Criteria

1. WHEN `flopdy bench <extracted-dir> <out-dir> [pipeline]` runs, THE Flopdy_CLI SHALL build the Science_Disk and the Maths_Disk, SHALL run one pack run per Disk for each Reserve_Setting, and SHALL write one Disk_Image for each of the four pack runs into `<out-dir>`.
2. THE Flopdy_CLI SHALL name the four Disk_Images `science-r10.img`, `science-r00.img`, `maths-r10.img` and `maths-r00.img`, where `r10` is the Reserve_Setting "10% Reserve held back" and `r00` is "0% (whole disk)".
3. WHERE the optional `[pipeline]` argument is omitted, THE Flopdy_CLI SHALL use the pipeline `baseline`.
4. WHEN all pack runs finish, THE Flopdy_CLI SHALL print the Bench_Table with one row per Disk per Reserve_Setting (four rows), with exactly these columns in this order: Disk, Reserve, Sections (n/total), Words, Figures, Formulas, Reader KB, Text KB, Figures KB, Formulas KB, Used / budget KB.
5. THE Flopdy_CLI SHALL fill the Bench_Table columns as follows: Disk is `science` or `maths`; Reserve is "10% Reserve held back" or "0% (whole disk)"; Sections is the number of packed Sections over the total number of Sections of the Disk's books; Words, Figures and Formulas count the packed Sections; Reader KB is the size of the Reader_Code; Text KB is the size of the Embedded_Text; Figures KB and Formulas KB are the total sizes of the Figure files and Formula files; Used / budget KB is the Used_Clusters in bytes (Used_Clusters × 512) over the Cluster_Budget in bytes. All KB values use 1 KB = 1,024 bytes and are printed to one decimal place.
6. WHEN `<out-dir>` does not exist, THE Flopdy_CLI SHALL create `<out-dir>`.
7. IF the `[pipeline]` argument names a pipeline that does not exist, THEN THE Flopdy_CLI SHALL exit with a non-zero status and SHALL print the name given and the list of available pipeline names.
8. IF `<extracted-dir>` is missing or lacks a book for a Benchmark disk, THEN THE Flopdy_CLI SHALL exit with a non-zero status and SHALL print the path that is missing.
9. IF a required argument is missing, THEN THE Flopdy_CLI SHALL exit with a non-zero status and SHALL print the usage line.
10. WHEN `flopdy bench` completes without error, THE Flopdy_CLI SHALL exit with status 0.
11. WHEN `flopdy bench` runs twice with the same inputs, THE Flopdy_CLI SHALL write byte-identical Disk_Images and print an identical Bench_Table.

### Requirement 10: WASM decoder skeleton

**User Story:** As a developer, I want a WASM decoder skeleton for the Codec, so that a later Iteration can carry the decoder to the Reader.

#### Acceptance Criteria

1. THE Reader_Wasm crate SHALL depend on the Codec and SHALL expose a decode function that takes compressed bytes and returns the decoded bytes.
2. WHEN `cargo build -p reader-wasm --target wasm32-unknown-unknown --release` runs, THE Reader_Wasm crate SHALL build without errors.
3. THE Reader_Wasm crate SHALL report the size in bytes of the built `.wasm` file, through a documented command, so that decoder cost is known.
4. IF the input to the Reader_Wasm decode function is not valid Codec output, THEN THE Reader_Wasm crate SHALL return an error to the caller and SHALL NOT trap.
5. THE baseline Pack SHALL NOT include the Reader_Wasm output (the baseline uses the Built-in reader).

### Requirement 11: Built-in reader

**User Story:** As a teacher, I want to open the Disk and read its Sections in a browser with nothing installed, so that the Disk is self-opening.

#### Acceptance Criteria

1. THE Builtin_Reader_Template SHALL be a single HTML file that uses only browser built-in features and loads no script, style, font or image from the network.
2. THE Builtin_Reader_Template SHALL be at most 50 KB (51,200 bytes). This limit applies to the Reader_Code only and does not apply to the Embedded_Text.
3. THE Reader_File SHALL contain the Embedded_Text and the Picture_Index, and SHALL need no separate data file for text; picture files remain separate files in the Picture_Dir.
4. WHEN the Reader_File is opened from a mounted Disk in Chrome, Edge or Firefox, THE Reader_File SHALL list the Sections in the Pack in book order.
5. WHEN the teacher selects a Section, THE Reader_File SHALL decode the Embedded_Text of that Section from base64, decompress the text with `DecompressionStream`, and show the text, the Figures and the Formulas of that Section.
6. WHEN the Reader_File shows a picture, THE Reader_File SHALL load the file `I/<Picture_Number>` and SHALL take the format (AVIF or PNG) and the kind (Figure or Formula) from the Picture_Index, not from the file name.
7. WHEN the Reader_File shows a Formula, THE Reader_File SHALL show the Formula as its greyscale PNG picture.
8. IF a Section fails to decompress, THEN THE Reader_File SHALL show an error message that names the Section and continue to list the other Sections.

### Requirement 12: Benchmark results document

**User Story:** As a researcher, I want the measured results written to `docs/BENCHMARKS.md`, so that later Iterations have a baseline to compare against.

#### Acceptance Criteria

1. THE Benchmarks_Doc SHALL record, for Iteration 1, the Bench_Table with its four rows and the exact columns defined in the Glossary.
2. THE Benchmarks_Doc SHALL state the pipeline name `baseline`, the Cluster_Budget of each Reserve_Setting, and the Figure settings (AVIF, longest side 320 px, quality 35).
3. THE Benchmarks_Doc SHALL state the exact command that produced the numbers and the date of the run.
4. THE Benchmarks_Doc SHALL state, for each row, the first Section that did not fit.
5. THE Benchmarks_Doc SHALL state the size in bytes of the Reader_Code (the Reader KB column) and of the Reader_Wasm `.wasm` file.
6. THE Benchmarks_Doc SHALL be structured so that a later Iteration can append a column or section without changing the Iteration 1 record.
7. WHEN `flopdy bench` is re-run on the same inputs, THE numbers in the Benchmarks_Doc SHALL match the numbers printed by the Flopdy_CLI.

## Assumptions and open points for review

1. **Two rows per Disk.** Each Disk is built twice, once per Reserve_Setting, and each run is written as its own Disk_Image (four images). The 10% row is the baseline Pack. The 0% row uses the same pipeline with the larger budget. This is the minimal reading of the correction.
2. **Reserve content.** The glossary says the Reserve holds repair data and the signature. Iteration 1 has neither, so the 10% Reserve stays empty.
3. **Formula cache not used.** The Formula_Cache_File is created with a tested parser and printer, but all Formulas travel as greyscale PNG files in this Iteration. Carrying cached LaTeX as text is Iteration 2. The brief does not say who produces the LaTeX (for example AI vision); the README records the method, and the cache may be partial or empty.
4. **Stop at first miss.** Requirement 7.12 stops at the first Section that does not fit the cluster budget instead of skipping it and trying later Sections. This keeps the packed content contiguous in book order. The only stop condition is the cluster budget; the root holds two entries, so the 224-entry limit does not apply.
5. **Picture directory growth.** The Picture_Dir `I/` grows by one Cluster for every 16 directory entries (the first Cluster also holds `.` and `..`). This cost is part of Used_Clusters. The `fatfs` crate may limit how many entries a subdirectory holds; if it does, design.md records the limit.
6. **Text size column.** Text KB is the size of the base64 Embedded_Text (the base64 expansion of about 33% is counted). Reader KB is the Reader_File size minus Embedded_Text, so Reader KB plus Text KB equals the size of `OPEN.HTM`.
7. **Used / budget KB.** "Used" is the Used_Clusters as allocated by `fatfs` (slack and directory Clusters included), not the sum of raw file sizes, so it matches what the Disk_Image consumes.
8. **File names and layout.** The format of the Picture_Index and the layout of Embedded_Text inside `OPEN.HTM` are left to design.md. The Extracted_Dir layout and the directory names of Natural Sciences Grades 6, 5 and 4 and Mathematics Grade 10 are also left to design.md.
9. **Codec not in the baseline.** The CM codec is built and tested in this Iteration, but the baseline pipeline uses zopfli gzip. Comparing the two is left to a later Iteration.
10. **Fixed Figure settings.** The 320 px side and quality 35 are fixed for this Iteration, with no per-Figure adjustment. The Readable floor (every Figure understandable) is judged by looking at the output, not by a automated check.
