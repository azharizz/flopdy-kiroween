# Glossary

**Disk** — one 3.5" floppy, or a file standing in for it. Holds 1,457,664 bytes of files once FAT-formatted.

**Disk budget** — the bytes available for content on one Disk after the Reserve is held back.

**Reserve** — the share of a Disk (10%) held back for repair data and the signature.

**Pack** — everything written to one Disk for one trip: the Reader (if carried) plus the content.

**Reader** — whatever turns a Pack back into pages a teacher can read. Three kinds:
- **Built-in reader** — a page on the Disk that uses only what the browser already has.
- **Carried reader** — a page on the Disk that brings its own decoder with it.
- **Installed reader** — a program installed once at the school; nothing of it travels on the Disk.

**Self-opening** — a Disk that opens on any computer with nothing installed. True for the built-in and carried readers, false for the installed reader.

**Section** — the smallest unit of a book that is packed whole or left out whole.

**Formula** — a piece of maths inside a Section. Arrives from the source books as a picture; travels as text once it has been read.

**Formula cache** — the record of every Formula picture already read, so none is read twice.

**Figure** — a picture that is not a Formula: a photo or a diagram.

**Readable floor** — the lowest quality allowed: wording exact, structure clean, every Figure still understandable.

**Content per disk** — the benchmark result: words, Figures, Formulas and Sections that fit in one Disk budget.

**Iteration** — one full pipeline design, built and measured end to end on both benchmark Disks.

**Benchmark disks** — the two fixed test loads: Grade 6 Natural Sciences (photo-heavy) and Grade 10 Mathematics (formula-heavy), each filled in book order until full.

**Container** — the one binary file part that holds a whole Pack of an Iteration 2 Disk: the text, the Formula pictures, the Figures and, for the Carried reader, the decoder. It is the whole of `DATA.FLP`, and the payload of `OPEN.HTM`.

**Fine Section** — a Section made from a sub-section of a chapter (or from the text between sub-sections), instead of from the whole chapter.

**Drawing** — a Figure of a few flat colours (at most 16), kept as a palette picture of up to 640 px and coded by the Drawing coder instead of AVIF. A Figure is a Drawing only if the detection says so and its coded size is smaller than its AVIF.

**Header stream** — the part of every AVIF Figure up to and including the header of its last `mdat` box, all together as one Codec stream. The rest of each file is its Picture data. The reader joins the two again.
