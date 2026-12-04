# Requirements Document

## Introduction

Iteration 4 turns the disk into a post office. A teacher with no internet ticks the chapters the class needs in the page on the floppy and saves `REQUEST.TXT`. Someone carries the disk to town. A connected computer (the **Gateway**) writes the requested Sections back onto the same 1.44 MB disk as a **Reply disk**, built with the `3b` pipeline. Nothing is guessed, there are no free-text questions, and the textbook's words are never changed. The same Gateway runs as a demo server behind a website, so judges can make a floppy in a browser.

Terms of `GLOSSARY.md` keep their meanings. New terms: **Library** (every Section of the four books, numbered in a fixed order), **Request** (`REQUEST.TXT`), **Reply disk**, **Manifest** (the hidden Section that tells the reader what the disk has and what the Library holds), **Gateway** (`flopdy answer`, `flopdy serve`).

## Requirements

### Requirement 0: the full Formula cache
1. `formulas/gr10-maths.tsv` holds the 8,364 readings of 4 Dec 2026. `Latex_Check` has a wide form that accepts the notation the cache uses; the page that draws it (`reader/open3.html`) draws all of it. Pipelines `2a`, `2b`, `2c` keep the narrow form and `reader/open.html`.
2. A reading the wide check refuses travels as a Formula picture; the disk never breaks.

### Requirement 1: Request and Library
1. `REQUEST.TXT` is plain text: `pick: <ranges>`, `mode: text|formulas|full`, `have: <ranges>`. Ranges look like `189-197,201`. Unknown lines are ignored, an unknown mode means `full`, a Request that picks nothing is refused.
2. The Library numbers every Section of the four books (Gr4, Gr5, Gr6 Natural Sciences, Gr10 Mathematics) from 1, in a fixed order, grouped by book and chapter. An untitled Section is named by its first words.
3. Parsing never panics; ranges and Requests round-trip.

### Requirement 2: Reply disk and `flopdy answer <books> <REQUEST.TXT> <out>`
1. The Reply disk holds the picked Sections the school does not have, in book order, as many as fit in the 10% Reserve budget; the rest are listed as "coming on the next trip".
2. Modes: `text` has no Figures or Formulas (a Formula shows as `[formula]`, a Figure keeps its caption); `formulas` has Formulas but no Figures; `full` has everything.
3. The first page is a reply letter (Mode, what is on the disk, what comes next trip). The Manifest records `have` plus what this disk brought, and every chapter of the Library; the reader hides it.
4. `out` is an `.img` file, or a folder such as a mounted floppy (writes `OPEN.HTM`, removes `REQUEST.TXT`).
5. The Gateway never sends a Section that is in `have` or not picked.

### Requirement 3: Ask the town
1. The reader page lists the chapters of the Manifest with checkboxes, a Mode menu and "Save REQUEST.TXT" (save dialog where the browser has one, else a download). Nothing ticked: the page says so and saves nothing.
2. Opened over http(s), the page also shows "Send now (online demo)", which posts the Request and opens the reply.
3. The page code stays small; its size is a report line.

### Requirement 4: Demo server (`flopdy serve <books> <site> <port>`)
`GET /books`; `POST /answer` (at most 16 KB); `GET /reply/<id>/OPEN.HTM`; `GET /reply/<id>/flopdy.img`; static files from the site folder only (any path with `..` gets 404). A Dockerfile runs it.

### Requirement 5: Website (`site/index.html`)
One sentence on what Flopdy does, two buttons (make a floppy, see a whole textbook on one disk), the three steps, "Make a floppy" (tick books, chapters and Sections, Mode, a travelling floppy, then KB used of 1,424, Sections, words, pictures, Formulas, what waits for the next trip, links to open `OPEN.HTM` and download the `.img`; errors as text), an iterations table from `docs/BENCHMARKS.md`, an honesty box (the trip is simulated, the words are the textbook's own, Formulas were read from pictures by an AI, no school pilot yet), a credit to Siyavula (CC BY). Light Halloween look, motion off under `prefers-reduced-motion`, readable contrast, works on a phone.

### Rules that stay
Words exact; every byte earns its place; the disk opens with nothing installed (`OPEN.HTM` needs no network; only "Send now" uses it). `baseline`, `2a`, `2b`, `2c`, `3b`, `3c` stay re-runnable.
