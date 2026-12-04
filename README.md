<p align="center">
  <img src="submission/assets/flopdy-banner.png" alt="Flopdy. 1.44 MB, fifteen schoolbooks, zero internet. A school with no internet orders its books on a floppy disk; anyone carries it to town; it comes back full of books." width="100%">
</p>

<div align="center">
  <h1>Flopdy 🎃💾</h1>
  <p><strong>1.44 MB · Fifteen schoolbooks · Zero internet.</strong></p>
  <p><em>A school with no internet writes its book order on a floppy disk.<br>Anyone going to town carries it. It comes back full of exactly the chapters the class asked for.</em></p>
  <p>
    <a href="https://flopdy.yyaex8bhyrtby.us-east-1.cs.amazonlightsail.com/"><img src="https://img.shields.io/badge/TRY%20IT%20LIVE-E8772E?style=for-the-badge&logoColor=white" alt="Try the live demo"></a>
    <a href="submission/submission-description.md"><img src="https://img.shields.io/badge/SUBMISSION%20DESCRIPTION-26244A?style=for-the-badge" alt="Read the submission description"></a>
    <img src="https://img.shields.io/badge/KIROWEEN%202026-RESURRECTION-3F6B56?style=for-the-badge" alt="Kiroween 2026, Resurrection category">
  </p>
  <p>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-3F6B56.svg" alt="MIT license"></a>
    <img src="https://img.shields.io/badge/one%20disk-1.44%20MB%20FAT12-26244A.svg" alt="Real 1.44 MB FAT12 disk">
    <img src="https://img.shields.io/badge/opens%20in-any%20browser-E8772E.svg" alt="Opens in any browser">
    <img src="https://img.shields.io/badge/install-nothing-E8772E.svg" alt="Nothing to install">
    <img src="https://img.shields.io/badge/internet-not%20needed-E8772E.svg" alt="No internet needed">
  </p>
  <p>
    <img src="https://img.shields.io/badge/built%20with-Kiro-5B4A8B.svg" alt="Built with Kiro">
    <img src="https://img.shields.io/badge/Rust-2021-B7410E.svg" alt="Rust 2021">
    <img src="https://img.shields.io/badge/WebAssembly-decoder%20on%20the%20disk-654FF0.svg" alt="WebAssembly decoder on the disk">
    <img src="https://img.shields.io/badge/AWS-Lightsail-ED7100.svg" alt="AWS Lightsail">
    <img src="https://img.shields.io/badge/books-Siyavula%20CC%20BY-3F6B56.svg" alt="Siyavula open textbooks, CC BY">
  </p>
  <p>
    <a href="#-the-film">The film</a> ·
    <a href="#-one-round-trip">How it works</a> ·
    <a href="#-see-it-work">See it work</a> ·
    <a href="#-how-do-fifteen-books-fit-on-a-floppy">How 15 books fit</a> ·
    <a href="#-built-with-kiro">Built with Kiro</a> ·
    <a href="#-try-it-in-two-minutes">Try it</a>
  </p>
  <p><sub>Tick the chapters → carry the disk → town fills it → read it offline</sub></p>
</div>

> [!IMPORTANT]
> **What is real and what is shown.** The floppy images are real 1.44 MB FAT12 disks: write one to a floppy or a USB stick and it opens. On the website, the trip to town is played for you in a few seconds. The words are the textbooks' own; the teacher picks every chapter and nothing is written by AI. Formulas were read from pictures into text by an AI, and every reading is checked or stays a picture. No school has tried it yet. No student data is stored anywhere. More in [Honest limits](#honest-limits).

<details>
<summary><kbd>Contents</kbd></summary>

- [At a glance](#-at-a-glance)
- [The film](#-the-film)
- [The problem](#the-problem)
- [One round trip](#-one-round-trip)
- [See it work](#-see-it-work)
- [How do fifteen books fit on a floppy?](#-how-do-fifteen-books-fit-on-a-floppy)
- [Back from the dead](#-back-from-the-dead)
- [Built with Kiro](#-built-with-kiro)
- [Try it in two minutes](#-try-it-in-two-minutes)
- [Run it yourself](#run-it-yourself)
- [Honest limits](#honest-limits)
- [What is in this repo](#what-is-in-this-repo)
- [Credits and license](#credits-and-license)

</details>

## 💾 At a glance

<table>
  <tr>
    <td width="25%" align="center"><strong>01 / TICK</strong><br><br>At school, with no internet, the teacher opens the floppy and ticks the chapters the class needs.</td>
    <td width="25%" align="center"><strong>02 / CARRY</strong><br><br>Anyone going to town takes the disk along. A bus driver, a parent, the teacher.</td>
    <td width="25%" align="center"><strong>03 / FILL</strong><br><br>Any computer in town with internet fills the same disk with exactly those chapters, to the last few KB.</td>
    <td width="25%" align="center"><strong>04 / READ</strong><br><br>Back at school: double-click <code>OPEN.HTM</code>. The books open in any browser. No app, no install.</td>
  </tr>
</table>

<p align="center"><sub>Not a library that sends the same box to every school. A <b>post office</b>: the school asks, and only what it asked for comes back.</sub></p>

## 🎬 The film

<p align="center">
  <img src="submission/assets/film-hook.gif" alt="Flopdy launch film opening: a 1.44 MB floppy fills with fifteen schoolbooks, then zero internet" width="80%">
</p>

<p align="center"><sub>Opening of the 3-minute Flopdy film, made from screen recordings of the website and the disk. Original score and narration.</sub></p>

## The problem

Across Indonesia, about **2,121 villages** still have no internet signal at all ([Komdigi, December 2025](https://finance.detik.com/berita-ekonomi-bisnis/d-8252690/duh-komdigi-ungkap-2-121-desa-blankspot-belum-teraliri-internet/amp)). Many of their schools have a computer. What they don't have is a way to get the next chapter.

Today's offline libraries help, but they send **the same box to every school**. A teacher can't say "we need chapter 5 on fractions, we already have chapter 4". They take what comes.

Flopdy asks a smaller, friendlier question:

> What if a school could **order** exactly the chapters it needs, and the order travelled on the cheapest, slowest, most forgotten thing in the drawer: a floppy disk?

## 🔁 One round trip

<p align="center">
  <img src="submission/assets/flopdy-round-trip.gif" alt="Animated round trip: the floppy starts at the school with the order, is carried to town, is filled by an online computer, and comes back to be read offline" width="100%">
</p>

| Step | What happens | Who does it |
| --- | --- | --- |
| **1 · Tick the chapters** | The teacher opens the disk, ticks chapters, and chooses what comes with the words: just text, text with formulas, or everything with pictures. The order is saved as `REQUEST.TXT`. | A teacher, offline |
| **2 · Carry the disk** | Someone going to town takes it along. Nothing to set up, nothing to sign in to. | Anyone |
| **3 · Town fills it** | Any computer with internet reads the order and fills the **same disk** with exactly those chapters, in book order, until it is full. Chapters the school already has are skipped. What doesn't fit is listed as coming on the next trip. | Any online computer |
| **4 · Read it offline** | Double-click `OPEN.HTM`. The books open in the browser, with formulas, diagrams and photos. Need more? *Ask the town* on the same disk starts the next trip. | Students and teachers |

## 👀 See it work

<table>
  <tr>
    <td width="50%"><img src="submission/assets/film-pick.gif" alt="Picking a chapter and what comes with the words"><br><sub><strong>Tick what the class needs.</strong> One chapter or a whole book. Then pick: words, formulas, pictures.</sub></td>
    <td width="50%"><img src="submission/assets/film-trip.gif" alt="The floppy goes to town and comes back"><br><sub><strong>The trip to town.</strong> Someone carries the disk. In town, a connected computer packs exactly those pages onto the same floppy.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="submission/assets/film-open.gif" alt="A teacher double-clicks OPEN.HTM and it opens in the browser"><br><sub><strong>Double-click to read.</strong> One file, <code>OPEN.HTM</code>. It opens in any browser. No app, no install, no internet.</sub></td>
    <td width="50%"><img src="submission/assets/film-read.gif" alt="Reading the textbook pages with formulas and diagrams"><br><sub><strong>Real textbook pages.</strong> Formulas drawn as text, diagrams crisp and tiny.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="submission/assets/film-fill.gif" alt="A whole library order fills the floppy to the last byte"><br><sub><strong>Fill the floppy.</strong> Order a lot, and Flopdy fills the disk to the last few KB. The rest comes on the next trip.</sub></td>
    <td width="50%"><img src="submission/assets/film-science.gif" alt="Science pages with real photos and diagrams"><br><sub><strong>Science works too.</strong> Real photos and diagrams, on the same floppy.</sub></td>
  </tr>
</table>

### On the disk

| Open it | Read it | Ask for more | Works offline |
| --- | --- | --- | --- |
| ![The floppy window with OPEN.HTM, opened in the browser](submission/screenshots/open-htm.jpg) | ![Textbook page with formulas drawn as text](submission/screenshots/read.jpg) | ![Ask the town: tick chapter five, chapter four is already here](submission/screenshots/ask-town.jpg) | ![No server, no internet: the next request saves onto the floppy](submission/screenshots/offline.jpg) |
| Double-click `OPEN.HTM`. | The textbook's own words. | The disk knows what the school has. | The next order saves right back onto the floppy. |

## 🧮 How do fifteen books fit on a floppy?

A floppy holds 1.44 MB. That is **less than one photo from a phone**. Zipping the books is not nearly enough:

<table>
  <tr>
    <td width="50%"><img src="submission/assets/film-race.gif" alt="Race: zip fits five textbooks, the best common tool seven, Flopdy fifteen"><br><sub><strong>Words only, one floppy.</strong> Zip fits 5 textbooks. The best common tool fits 7. Flopdy fits <b>15</b>, with the last 10% kept free for repair.</sub></td>
    <td width="50%"><img src="submission/assets/film-ai.gif" alt="Our own compressor and AI reading each formula picture into checked text"><br><sub><strong>Two big tricks.</strong> Our own compressor predicts every next letter, and each formula picture is read once into checked text.</sub></td>
  </tr>
</table>

Words only, all four books of the library (265 sections, 306,105 words) take 343 KB of one disk, reader page included: under 86 KB per textbook. The 1,281 KB budget therefore holds about fifteen textbooks of words, over a million words. The tricks, in plain words (measured on real disk images in [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md)):

| | Trick | In plain words | What it buys |
| --- | --- | --- | --- |
| 🔮 | **A compressor that guesses the next letter** | If you can guess the next letter well, you only have to write down your surprises. Flopdy's own context-mixing compressor was built for textbook English. | Text 29–35% smaller than the best gzip: fifteen textbooks of words on one disk. |
| ➗ | **Formulas as text, not pictures** | A formula picture costs about 67 bytes even with our own coder. Written as text and drawn by the browser, it costs far less. Each one was read once, and every reading must pass a check or it stays a picture. | 8,364 maths formulas travel as text. |
| ✏️ | **Our own drawing coder** | A line diagram is a few flat colours. Stored as a palette picture with a shared model, it is smaller than a photo format and the labels stay sharp. | Hundreds of diagrams per disk. |
| 🖼️ | **Better photos, shared headers** | Photos are AVIF from libaom; the first bytes of every AVIF are nearly the same, so they are stored once. | More photos in the same space. |
| 📦 | **One file, no wasted corners** | A disk wastes the tail of every small file. Flopdy puts everything in one file that opens itself, with a tiny decoder riding along. | Nothing lost to slack; nothing to install. |
| 📏 | **Every byte counted on a real disk** | The packer builds a real FAT12 floppy image and keeps filling until the next section would not fit. | The disk is full to the last few KB. |

**Four iterations, measured on the Grade 10 maths book** (10% of the disk kept free for repair):

| Iteration | What changed | Maths words on one disk | Formulas on one disk | Sections |
| --- | --- | --- | --- | --- |
| 1 | The plan as written: gzip, standard pictures | 5,584 | 822 | 7 / 96 |
| 2 | One self-opening file, our own compressor, formulas as text | 47,900 | 5,446 | 51 / 96 |
| 3 | Our own drawing coder, better photos, a wider formula model | 86,767 | 7,895 | 81 / 96 |
| 4 | Every formula read once into text | **102,587** | **8,561** | **96 / 96** |

<p align="center"><sub><b>Eighteen times more maths on the same floppy.</b> With pictures and formulas, one disk now holds the whole illustrated Grade 10 maths textbook: all 96 sections.</sub></p>

## 🎃 Back from the dead

<p align="center">
  <img src="submission/assets/film-history.gif" alt="1987, the 3.5-inch floppy. 2004, MIT DakNet buses carrying data to villages. Today, Flopdy brings both back, two-way." width="80%">
</p>

| Year | What it was | What Flopdy brings back |
| --- | --- | --- |
| **1987** | The 3.5-inch floppy: 1.44 MB. Last made in 2011, still sitting in drawers. A USB floppy drive costs about $15. | The disk itself, as the order form and the delivery box. The same file also works from a USB stick or a CD. |
| **2004** | DakNet at MIT: buses carried data to villages in India and Cambodia, one way, store and forward. | The carrier idea, now **two-way**: orders go out, chapters come back. |

## 🤖 Built with Kiro

<p align="center">
  <img src="submission/assets/film-kiro.gif" alt="Kiro Crew running the Flopdy builder and reviewer sessions, with specs, hooks and the reviewer agent" width="80%">
</p>

Flopdy was built in four iterations, and Kiro ran each one the same way: **write the spec, build it task by task with one commit per task, then have a separate reviewer agent check it**. Every step is in the git history and in [`docs/KIRO_LOG.md`](docs/KIRO_LOG.md).

| Kiro feature | How Flopdy uses it |
| --- | --- |
| **Specs** | Each iteration starts as a spec: requirements in EARS form, a design with the choices and the alternatives, and tasks with a *Verify* line each. [`baseline-pipeline`](.kiro/specs/baseline-pipeline) (Iteration 1), [`self-opening-disk`](.kiro/specs/self-opening-disk) (2), [`pictures`](.kiro/specs/pictures) (3), [`post-office`](.kiro/specs/post-office) (4). Changes after approval are listed as amendments. |
| **Steering** | [`product.md`](.kiro/steering/product.md) holds the rules that never bend: the textbook's words never change, every byte must earn its place, the disk opens with nothing installed. [`disk-budget.md`](.kiro/steering/disk-budget.md) applies whenever the packer, reader or codec is open: the budget is counted in real clusters. Plus [`tech.md`](.kiro/steering/tech.md) and [`structure.md`](.kiro/steering/structure.md). |
| **Agents** | [`flopdy-builder`](.kiro/agents/flopdy-builder.json) works through the tasks, tests first, one commit each. [`flopdy-reviewer`](.kiro/agents/flopdy-reviewer.json) can read and run tests and benches but cannot write or commit; it checks every requirement against its code and test and every number against a fresh run. Its Iteration 2 report is in [`docs/REVIEW_it2.md`](docs/REVIEW_it2.md). |
| **Hooks** | [`disk-budget-check`](.kiro/hooks/disk-budget-check.json) runs the tests and prints the real disk budget when the packer, FAT writer or reader changes. [`pre-commit-gate`](.kiro/hooks/pre-commit-gate.json) runs the whole test suite before a commit and blocks it on failure. |
| **Property tests** | `proptest` found a real bug: very tall pictures (94 × 4,605 px) resized wrongly. The regression case is kept in the repo. Others check that requests and ranges round-trip, that the parser never panics, and that the town never sends a section the school already has. |

What the review loop caught, in order: sections split at every heading instead of per chapter (595 sections instead of 55), two chapter titles hidden by self-closing `<a/>` tags, formulas counted by use instead of once, and a decoder pixel limit too small for the real maths disk.

## 🚀 Try it in two minutes

1. Open the **[live demo](https://flopdy.yyaex8bhyrtby.us-east-1.cs.amazonlightsail.com/)** and scroll to **Make a floppy**.
2. Pick a book (try *Grade 10 Mathematics*), tick a chapter, choose what comes with the words, and press **Make the floppy**.
3. Watch the trip, then open the Reply disk. That page is exactly what sits on the floppy.
4. In the Reply disk, open **Ask the town**. Tick one chapter it already brought and one it didn't, then press **Send now (online demo)**. The next disk brings only the new chapter.
5. Under *A whole textbook on one disk*, open it: the whole illustrated maths book, all 96 sections, on one disk.

**No website at all?** Download any `.img`, write it to a floppy (`dd`, or Rufus on Windows) or just mount it, and double-click `OPEN.HTM`.

## Run it yourself

Needs Rust, and `avifenc` on the PATH for the best photos (the Rust encoder is used without it). The textbooks are not in this repo: download the CC BY ePubs from [Siyavula](https://www.siyavula.com/) (Natural Sciences Grades 4–6 and Mathematics Grade 10, English) and unzip each into `../data/extracted/<name>/`.

```sh
cargo test --workspace                                              # unit + property tests
cargo run -p flopdy --release -- bench ../data/extracted ../data/out 3b   # benchmark disks (pipelines: baseline, 2a, 2b, 2c, 3b, 3c)
printf 'pick: 189-197\nmode: full\n' > REQUEST.TXT                  # an order
cargo run -p flopdy --release -- answer ../data/extracted REQUEST.TXT reply.img   # one trip to town
cargo run -p flopdy --release -- serve ../data/extracted site 8787  # the website + town computer
```

`flopdy read DATA.FLP` opens an installed-reader disk. The `Dockerfile` builds the website and town computer for any container host.

<details>
<summary><b>For engineers: what is under the hood</b></summary>

- **Self-opening disk:** the disk holds one file, `OPEN.HTM`. Its payload is a JavaScript string in a windows-1252 page (about 1.5% overhead instead of base64's 33%), decoded by a WebAssembly decoder that travels with it.
- **Text codec:** a context-mixing compressor (`crates/codec`) after the lpaq1 design.
- **Formulas:** LaTeX drawn by the browser as MathML. The cache is plain `picture<TAB>LaTeX`; every reading must pass the LaTeX check (only commands the reader can draw, balanced braces) or it stays a picture.
- **Pictures:** our own coders for black-and-white formula pictures and for palette drawings, libaom AVIF for photos with shared headers, decoded in the background after the text is on screen.
- **Packer:** fills sections in book order into a real FAT12 image, so cluster slack and directory entries are exact; 10% held back for repair data.

</details>

## Honest limits

- **The trip is simulated on the website.** The floppy images are real FAT12 disks; the website plays the trip to town in seconds.
- **No school pilot yet.** Flopdy has not been tried in a real school.
- **The words are the textbook's own.** Flopdy shrinks and repacks open textbooks; it never rewrites them. The teacher picks every chapter.
- **AI reads formulas, nothing else.** Each formula picture was read once into text by an AI; a reading that fails the check stays a picture.
- **Fifteen textbooks means words only.** With pictures and formulas, one disk holds one whole illustrated maths textbook.
- **Browsers:** checked in headless Chrome and Firefox. Safari was not tested.
- **No student data** is stored anywhere.

## What is in this repo

| Path | What it is |
| --- | --- |
| [`.kiro/`](.kiro) | Specs for all four iterations, steering, hooks and the builder and reviewer agents. |
| [`crates/codec`](crates/codec) | The text compressor and the picture and drawing coders. |
| [`crates/reader-wasm`](crates/reader-wasm) | The decoder that travels on the disk. |
| [`crates/flopdy`](crates/flopdy) | Book import, packer, FAT12 images, the town computer and the web server. |
| [`reader/`](reader) | The pages that go on every disk. |
| [`site/`](site) | The public website (not on the disk). |
| [`formulas/`](formulas) | The formula cache: picture name and its text. |
| [`docs/`](docs) | Plan, research, [benchmarks](docs/BENCHMARKS.md), [Kiro log](docs/KIRO_LOG.md). |
| [`submission/`](submission) | The [submission description](submission/submission-description.md), README art and film GIFs. |

## Credits and license

- **Textbooks:** [Siyavula](https://www.siyavula.com/) Natural Sciences Grades 4, 5, 6 and Mathematics Grade 10 (English), CC BY. Flopdy shrinks and repacks them for the floppy; the wording is kept exactly.
- **Text codec design:** after lpaq1 by Matt Mahoney.
- **Formula readings:** the 8,364 readings in `formulas/` were made from the formula pictures with Claude (Anthropic) and each is checked before it travels as text. An earlier prototype of Flopdy (github.com/azharizz/Flopdy) was used as a reference for ideas and target numbers.
- **Art and film:** the banner, round-trip diagram and film GIFs are original, made from [`submission/assets/src/readme-art.html`](submission/assets/src/readme-art.html) via [`submission/assets/generate-readme-assets.mjs`](submission/assets/generate-readme-assets.mjs). The film's score is original and synthesized; narration is synthetic speech.
- **License:** MIT (see [`LICENSE`](LICENSE)).
