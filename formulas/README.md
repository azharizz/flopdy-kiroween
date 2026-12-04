# Formula cache

`gr10-maths.tsv` holds the LaTeX for Formula pictures of the Mathematics Grade 10 book
(`Gr10_Mathematics_Learner_Eng`), so no Formula picture is read twice.

## Format

UTF-8 text. One line per Formula picture: the picture name, one TAB, the LaTeX.
Lines end with LF. A name appears at most once. The LaTeX may be empty. A line with no TAB,
an empty name, or a repeated name is an error (the parser reports the line numbers).
The picture name is the picture path inside the book directory, for example
`OPS/xhtml/Grade-10/images/equation/e0001.png`.

## How each LaTeX string was produced

Iteration 1 has no entries: the file is empty. Record here, for every batch of entries added,
the method (for example AI vision on the picture), the date and who checked it.

## How to add entries

Append lines in the format above, then run `cargo test -p flopdy formula_cache`. The test parses the
committed file and fails on a bad line.

## Not used yet

The baseline pipeline does not read this file. Every Formula travels as a greyscale PNG.
Carrying cached LaTeX as text is Iteration 2.
