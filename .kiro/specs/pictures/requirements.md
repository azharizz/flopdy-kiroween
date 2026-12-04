# Requirements Document

## Introduction

Iteration 3 of Flopdy spends fewer bytes on Figures, so more textbook fits on each Disk. Text and the Formula cache stay as they are. Only pictures change. Two new Pipelines are added beside the unchanged `baseline`, `2a`, `2b` and `2c`:

| Pipeline | Reader kind | Files on the Disk |
|---|---|---|
| `3b` | Carried reader (self-opening) | `OPEN.HTM` |
| `3c` | Installed reader (`flopdy read`) | `DATA.FLP` |

`3a` (Built-in reader) is skipped: a Drawing coder and a shared header stream both need code the browser does not have, so `3a` would only be `2a` again. `docs/BENCHMARKS.md` says so.

Terms from `GLOSSARY.md` keep their meanings. New terms in this spec: **Drawing** (a Figure of a few flat colours, stored as a palette picture by the Drawing coder), **Drawing coder** (the context-mixing coder in the codec crate, one shared model for all Drawings of a Disk), **Header stream** (the part of every AVIF file up to and including the header of its final `mdat` box, all together as one Codec stream), **Picture data** (the rest of an AVIF file).

Where the brief is not exact the spec follows `docs/RESEARCH.md`; each choice is in `design.md`.

## Requirements

### Requirement 1: Drawings

1. A Figure is a **Drawing** only if the detection of `design.md` ("Detection") says so, and only if its coded size alone (a fresh model) is smaller than the Figure's AVIF.
2. A Drawing is stored as a palette picture of up to 640 px on its longest side, up to 16 colours, colour 0 the paper colour.
3. Pixels are coded by the Drawing coder: the palette index bit by bit, with contexts from the West, North, North-West and North-East neighbours. One model is shared by all Drawings of a Disk and is never reset between them.
4. `decode(encode(drawings)) == drawings` for every list of Drawings; truncated or damaged input returns an error and never panics; sizes are checked before any allocation.
5. The detection is deterministic and integer only.

### Requirement 2: AVIF with shared headers

1. Figures that are not Drawings are encoded with `/opt/homebrew/bin/avifenc -s 2 -q 32 --yuv 420 -d 8 -a tune=iq`, longest side 320 px (never enlarged). If `avifenc` is missing, the Rust encoder (`ravif`) is used.
2. Results are cached by content and a new settings id; the old cache entries of the baseline and `2x` Pipelines are not touched. Figures are encoded in parallel.
3. Each AVIF file is split at its final top-level `mdat` box: up to and including the box header = header, the rest = Picture data. All headers together are one stream (varint length, bytes, for each AVIF in Figure order), compressed with the Codec. The reader joins header and Picture data again; the result is byte-identical to the file `avifenc` wrote.

### Requirement 3: Carried reader and `3c`

1. `3b` opens from `OPEN.HTM` with nothing installed. The text is decoded and shown first. Pictures (Formula bitmaps, Drawings, AVIF Figures) follow in book order in the background, in small chunks (`setTimeout`), so the page stays usable. Each stream (text, Header stream, Formula bitmaps, Drawings) is decoded by its own decoder instance, so its memory is returned.
2. `reader/reader.wasm` is rebuilt with `scripts/build-reader.sh` and committed. `reader/open.html` is not changed (the `2a`, `2b` pages stay byte-identical); the new page template is `reader/open3.html`.
3. `3c` writes `DATA.FLP`; `flopdy read` turns it into a page. `flopdy read` still reads the `2c` files.
4. A Pack of `3b` and `3c` is the longest prefix of Sections that fits the Cluster_Budget (Prefix_Search of Iteration 2).
5. The words are byte-identical to the ingested text (the Text_Stream and the Formula handling are those of `2b`, `2c`).

### Requirement 4: Nothing else changes

1. `baseline` images keep their SHA-1 of Iteration 1. `2a`, `2b`, `2c` outputs are unchanged.
2. Bench output of `3b` and `3c` adds the columns Drawings, Figures KB (all Figures: Drawings, AVIF Picture data and the Header stream) and Header stream KB. `docs/BENCHMARKS.md` gets an Iteration 3 section by appending; nothing earlier is rewritten.
3. Two runs give identical images.

### Targets (prototype, 10% Reserve; recorded honestly, not pass or fail)

3b science about 78,000 Words, 396 Figures (19 Drawings). 3b maths about 88,000 Words, 815 Figures (738 Drawings), 7,930 Formulas. 3c maths 83 of 96 Sections. Maths Drawings about 0.9 KB each.
