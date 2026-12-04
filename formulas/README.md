# Formula cache

`gr10-maths.tsv` holds the LaTeX for Formula pictures of the Mathematics Grade 10 book
(`Gr10_Mathematics_Learner_Eng`), so no Formula picture is read twice.

## Format

UTF-8 text. One line per Formula picture: the picture name, one TAB, the LaTeX.
Lines end with LF. A name appears at most once. The LaTeX may be empty. A line with no TAB,
an empty name, or a repeated name is an error (the parser reports the line numbers).
The picture name is the **file stem** of the picture: the name before the extension, for example
`9b3ecd4f5f0cc174717f19cec0743fcd` for `OPS/xhtml/maths10/equation/9b3ecd4f5f0cc174717f19cec0743fcd.png`.

## Who reads it

Pipelines `2a`, `2b` and `2c` embed this file and carry a Formula as text when its stem is here,
its LaTeX is not empty and the Latex_Check accepts it. Otherwise the Formula stays a picture.
The `baseline` Pipeline does not read this file: every Formula travels as a greyscale PNG.

## The Latex_Subset

The page draws exactly these (anything else is a picture until the subset and the page grow together):
letters, digits and the characters `space , . ; + - = < ( ) [ ] | '`; `\frac{}{}`, `\sqrt{}`,
`\sqrt[]{}`, `\overline{}`, `\dot{}`, `\text{}` (no `{`, `}` or `\` inside), `\mathbb{N}` `{Z}` `{Q}` `{R}`,
`\left(`, `\right)`, `\ldots`, `\pi`, `\approx`, `\ne`, `\therefore`, `\,`, `\{`, `\}`, the line
break `\\` and the alignment mark `&`; `^` and `_` with one character or one `{}` group; at most 8
levels of braces. `cargo test -p flopdy latex_` checks all lines of this file against the subset.

## How each LaTeX string was produced

The 250 lines were read by hand from the pictures (Iteration 1). Record here, for every batch of
entries added, the method (for example AI vision on the picture), the date and who checked it.
A new line is reviewed by a person before it is committed: a wrong reading changes the words of
the book. Look at the result with `cargo run -p flopdy --release --example mathcheck -- formulas/gr10-maths.tsv target/tmp/math.html`.

## How to add entries

Append lines in the format above (name = file stem), then run `cargo test -p flopdy formula_cache latex_`.
The tests parse the committed file and fail on a bad line or on LaTeX outside the subset.
