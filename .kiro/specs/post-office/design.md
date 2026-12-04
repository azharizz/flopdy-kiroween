# Design Document

## Flow

```
school disk (OPEN.HTM, Manifest) --Ask the town--> REQUEST.TXT --carried--> Gateway
Gateway: Library + Request -> picked Sections -> mode transform -> 3b pack -> OPEN.HTM / .img
```

## Library (`library.rs`)
Ingests the four books twice (Chapter and Fine granularity) and maps each Fine Section to its chapter by text length (Fine Sections joined with a blank line equal the chapter). Order: Gr4, Gr5, Gr6, Gr10. Section numbers are 1-based over all books. An untitled Section (file-stem title) is named by its first six words. Chapter titles likewise.

## Request (`library.rs`)
`Ranges` is a sorted, merged list of `(from, to)`; text form `189-197,201`. Items that do not parse (including overflow) are dropped; `a-b` with `a > b` is swapped. `Request { pick, mode, have }`. Keys are case-insensitive; repeated `pick` and `have` lines are joined; the last `mode` wins.

## Gateway (`post.rs`)
`picked = pick ∩ [1, N] \ have`, in order. The Request is refused when `pick` has no Section in the Library. Mode transform on the text (markers U+FFFC in order against the picture list): `text` replaces a Formula marker by `[formula]` and drops Figure markers; `formulas` drops Figure markers; `full` keeps all. The words around the markers are never touched.

The Pack is `[letter, @manifest] + picked[..k]` through `pack::run("3b")` with the 10% budget. The letter and the Manifest depend on `k`, so: pack with a letter and Manifest that list everything as pending (an upper bound), read `k`, rebuild both for `k`, pack again, and lower `k` while the final Pack loses a Section.

Manifest Section: title `@manifest`, body = JSON `{"have":"..","brought":"..","books":[{"name":..,"chapters":[{"title":..,"from":n,"to":m}]}]}`. The page hides it. The letter and titles are Section text rendered with `textContent`, never HTML. Titles in the server's JSON are escaped by `JSON`, and the website writes them with `textContent`.

## Reader (`open3.html`)
A button "Ask the town" at the top of the list opens a panel in the main area. Chapters come from the Manifest; a chapter whose Sections are all on the disk is marked "on this disk". `pick:` is the Sections of ticked chapters, `have:` is `have` plus `brought`. "Save REQUEST.TXT": `showSaveFilePicker` where present, else a download. Over http(s) "Send now" posts to `/answer` and goes to the reply.

## Server (`serve.rs`)
Plain `std::net` (no new dependency), one thread per connection, one answer at a time. Replies are kept in memory by id (the first 16 hex of the SHA-256 of the canonical Request, so the same Request gives the same id). Static paths: percent-decoded, any `..`, backslash or NUL segment gives 404, and the canonical path must stay under the site folder.

## Decisions

| Choice | Why |
|---|---|
| `3b` with the Manifest as a hidden Section | no new container part; the reader of every Pack stays the same |
| Wide Latex_Check only for `3b`, `3c` | `open.html` and the `2x` outputs stay as they were |
| Fixed point for the letter | the letter must say what fits, and the letter takes bytes |
| No new HTTP dependency | the server has 5 routes; the repository takes no dependency for a few lines |

## Latex_Check wide (Requirement 0), added to the notation
Commands without arguments: `circ times quad theta sin cos tan triangle le ge leq geq parallel cdot angle in div alpha beta lambda phi equiv pm infty cup cap perp sim cdots gamma delta mu sigma omega`. Characters `> : ? ! "`. Escapes `\;`, `\ ` and `\%`. `\hat{..}` and `\bar{..}` (one group, like `\overline`). `\left` and `\right` with `( [ |` and `\{`, and `) ] |` and `\}`. A script without a base (`^{\circ}`). Result: all 8,364 readings are accepted by the wide check and drawn by `open3.html` (Node check on every line).
