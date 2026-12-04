<p align="center">
  <img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/flopdy-banner.png" alt="Flopdy. 1.44 MB, fifteen schoolbooks, zero internet." width="100%">
</p>

# FLOPDY

## 1.44 megabytes. Fifteen schoolbooks. Zero internet.

**Flopdy** lets a school with no internet **order its books on a floppy disk**. The teacher ticks the chapters the class needs. Anyone going to town carries the disk. Any computer with internet fills the same disk with exactly those chapters, and it comes back. Double-click `OPEN.HTM` and the books open in any browser: no app, no install, no internet.

It is a post office for schoolbooks, running on the most forgotten thing in the drawer.

<p align="center">
  <a href="https://flopdy.yyaex8bhyrtby.us-east-1.cs.amazonlightsail.com/"><img src="https://img.shields.io/badge/TRY%20IT%20LIVE-E8772E?style=for-the-badge&logoColor=white" alt="Live demo"></a>
  <a href="https://github.com/azharizz/flopdy-kiroween"><img src="https://img.shields.io/badge/OPEN%20SOURCE-26244A?style=for-the-badge&logo=github&logoColor=white" alt="Source repository"></a>
  <img src="https://img.shields.io/badge/KIROWEEN%202026-RESURRECTION-3F6B56?style=for-the-badge" alt="Kiroween 2026, Resurrection">
</p>

## Inspiration

Across Indonesia, about **2,121 villages** still have no internet signal at all (Komdigi, December 2025). Many of their schools have a computer. What they don't have is the next chapter.

Offline libraries exist, but they send the **same box to every school**. A teacher can't say *"we need chapter 5, we already have chapter 4"*. They take what comes.

So we went looking in the junk drawer. In **1987** the 3.5-inch floppy held 1.44 MB. In **2004**, MIT's DakNet put data on buses to reach villages, one way. We asked: what if we brought both back, and made the trip **two-way**? The school writes its order on the disk. The disk comes back with the books.

## What it does

<p align="center">
  <img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/flopdy-round-trip.gif" alt="One floppy disk, one round trip: tick the chapters, carry the disk, town fills it, read it offline" width="100%">
</p>

| Flopdy | What it does | Why it matters |
| --- | --- | --- |
| **📝 Order by ticking** | The teacher opens the floppy and ticks chapters or single sections, then picks what comes with the words: text only, text with formulas, or everything with pictures. | The school gets what *its* class needs, not what someone guessed. |
| **🚌 Anyone can carry it** | The order lives on the disk. A bus driver, a parent or the teacher takes it to town. | No signal, no sign-in, no setup. |
| **🏙️ Any online computer fills it** | In town, Flopdy reads the order and fills the **same disk** with exactly those chapters, in book order, to the last byte. Chapters the school already has are skipped. What doesn't fit rides on the next floppy. | Nothing is sent twice. Every byte is a page. |
| **🖱️ Double-click to read** | Back at school: double-click `OPEN.HTM`. The books open in any browser, with formulas, diagrams and photos. | No app, no install, no internet. Works from a floppy, a USB stick or a CD. |
| **🔁 Ask for more, offline** | *Ask the town* on the disk knows what the school already has. The next order saves right back onto the floppy. | The loop keeps going, trip after trip. |
| **📚 Fifteen books on one disk** | Words only, one floppy holds about **fifteen textbooks**, over a million words, with 10% kept free for repair. With pictures, it holds one **whole illustrated maths textbook**. | Zip fits five. The best common tool fits seven. |

## Product walkthrough

<p align="center">
  <img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-hook.gif" alt="Flopdy film: a floppy fills with fifteen schoolbooks, zero internet" width="72%">
</p>

<table>
  <tr>
    <td width="50%"><img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-pick.gif" alt="Ticking a chapter on the website"><br><sub><strong>I · Tick what the class needs.</strong> One chapter, a whole book, or single sections.</sub></td>
    <td width="50%"><img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-trip.gif" alt="The disk goes to town and comes back full"><br><sub><strong>II · The trip to town.</strong> Someone carries it; a connected computer packs exactly those pages.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-open.gif" alt="Double-clicking OPEN.HTM opens the books in the browser"><br><sub><strong>III · Double-click to read.</strong> <code>OPEN.HTM</code> opens in any browser. No app, no install.</sub></td>
    <td width="50%"><img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-read.gif" alt="Reading textbook pages with formulas and diagrams"><br><sub><strong>IV · Real textbook pages.</strong> Formulas drawn as text, diagrams crisp and tiny.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-fill.gif" alt="A big order fills the floppy to the last byte"><br><sub><strong>V · Fill the floppy.</strong> Over a million words, to the last byte. The rest rides on the next floppy.</sub></td>
    <td width="50%"><img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-science.gif" alt="Science pages with real photos and diagrams"><br><sub><strong>VI · Science works too.</strong> Real photos and diagrams on the same floppy.</sub></td>
  </tr>
</table>

| Pick | Carry | It's back | Open it | Ask for more |
| --- | --- | --- | --- | --- |
| ![Which chapters does your class need?](https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/screenshots/pick.jpg) | ![Someone carries the disk to town](https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/screenshots/trip.jpg) | ![The floppy is back](https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/screenshots/back.jpg) | ![OPEN.HTM opened in the browser](https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/screenshots/open-htm.jpg) | ![Ask the town: chapter four is already here](https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/screenshots/ask-town.jpg) |

## How do fifteen books fit on a floppy?

A floppy holds 1.44 MB, **less than one photo from a phone**. Zipping is not nearly enough, so we stacked up tricks, and measured every one on real disks.

<table>
  <tr>
    <td width="50%"><img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-race.gif" alt="Zip fits five textbooks, the best common tool seven, Flopdy fifteen"><br><sub><strong>The race.</strong> Zip: 5 textbooks. Best common tool: 7. Flopdy: <b>15</b>.</sub></td>
    <td width="50%"><img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-ai.gif" alt="Our compressor predicts the next letter; AI reads each formula into checked text"><br><sub><strong>The two big tricks.</strong> A compressor that guesses the next letter, and AI that turns formula pictures into checked text, about 6× smaller.</sub></td>
  </tr>
</table>

- **A compressor that guesses the next letter.** If you can guess what comes next, you only write down your surprises. We built our own, tuned for textbooks.
- **Formulas as text.** A formula picture costs about 67 bytes even with our own coder; as text the browser draws, far less. AI read each formula once, and every reading must pass a check or it stays a picture. 8,364 maths formulas travel as text.
- **Our own drawing coder.** Line diagrams as palette pictures with one shared model: smaller than photos, with sharp labels.
- **Better photos, shared headers.** libaom AVIF, with the near-identical first bytes of every photo stored once.
- **One file that opens itself.** No wasted file corners, and a tiny decoder rides along on the disk.
- **Four iterations.** Maths on one disk went from **5,584 words to 102,587**, and from 7 of 96 sections to **all 96**: eighteen times more on the same floppy.

## How we built it

| Technology | Role in Flopdy |
| --- | --- |
| **Rust** | The packer, the town computer, our own text compressor and picture coders, and real FAT12 floppy images. |
| **WebAssembly** | The decoder that travels on every disk, so `OPEN.HTM` opens with nothing installed. |
| **Plain HTML + MathML** | The reader page on the disk and the formulas, drawn by the browser itself. |
| **AI formula reading** | Each formula picture read once into text with Claude; every reading checked before it travels as text. |
| **Kiro** | A spec for every iteration, steering rules, hooks that guard the disk budget and the tests, and a builder and a reviewer agent. |
| **AWS Lightsail** | Hosts the live website and the town computer. |
| **Siyavula open textbooks (CC BY)** | The books: Natural Sciences Grades 4–6 and Mathematics Grade 10. |

## How Kiro helped

<p align="center">
  <img src="https://raw.githubusercontent.com/azharizz/flopdy-kiroween/main/submission/assets/film-kiro.gif" alt="Kiro Crew running the Flopdy builder and reviewer sessions" width="80%">
</p>

We built Flopdy in four iterations, and Kiro ran every one the same careful way:

1. **Spec first.** Each iteration begins as a Kiro spec: requirements in EARS form, a design that writes down the choices and the alternatives, and tasks that each end with a *Verify* line (`baseline-pipeline`, `self-opening-disk`, `pictures`, `post-office`). Changes after approval are recorded as amendments.
2. **Steering that never forgets.** The product rules ride along on every request: the textbook's words never change, every byte earns its place, the disk opens with nothing installed. `disk-budget.md` applies whenever the packer, reader or codec is open.
3. **Hooks as guard rails.** Change the packer, FAT writer or reader and the tests run and the real disk budget is printed. A pre-commit gate runs the whole suite and blocks a commit that fails.
4. **A builder and a reviewer.** In Kiro Crew, the `flopdy-builder` agent works through the tasks, tests first, one commit each. Then the `flopdy-reviewer` agent, which can run tests and benches but cannot write or commit, checks the iteration: every requirement against its code and test, every number against a fresh run. Findings go back to the builder.
5. **Property tests that found real bugs.** `proptest` caught a resize bug on very tall pictures; the review loop caught sections split at every heading, chapter titles hidden by self-closing tags, and a decoder limit too small for the real maths disk.

On a 1.44 MB disk, one careless byte costs a page of a textbook. Kiro's specs, hooks and reviewer made sure no iteration paid that price silently. Every step is in the git history and in `docs/KIRO_LOG.md`.

## Challenges we ran into

- **Every byte is a page.** A file's leftover space, a heavy page header, a slow decoder: on a floppy each one costs real reading. We count every byte on a real disk image, and a budget gate fails the build when anything grows.
- **Formulas were the elephant.** In Iteration 1, maths formulas took almost the whole disk as pictures. Turning them into text needed an AI to read each one, and a checker strict enough that a bad reading never reaches a student.
- **Small but still readable.** Shrinking photos and drawings too far makes them useless. We set a "readable floor" and never go below it.
- **Opening with nothing installed.** Browsers treat local files carefully. The disk had to open by double-click, offline, in more than one browser.

## Accomplishments we're proud of

- A real, working round trip: order on the disk, fill in town, read offline, ask again.
- **Fifteen textbooks of words on one floppy**, where zip fits five.
- **A whole illustrated maths textbook**, all 96 sections, on one floppy.
- **Eighteen times more maths** per disk over four measured iterations.
- A 3-minute film made from the real site and disk, with a fully original score.

## What we learned

The most useful technology for a school without internet might not be new at all. It might be the cheapest, slowest thing in the drawer, used with care. The hard part was never the floppy. It was respecting it: every byte measured, every formula checked, and the teacher in charge of every page.

## What's next

- A pilot with a real school and a real trip to town.
- More open textbooks and more languages, starting with Bahasa Indonesia.
- The same file on USB sticks and SD cards, for schools with no floppy drive.
- A town computer that runs on a cheap laptop at a library or a post office.

## Honest limits

- The trip to town is **simulated on the website**; the floppy images are real FAT12 disks.
- Checked in headless Chrome and Firefox; Safari was not tested.
- **No student data** is stored anywhere.

## Try it

- **Live demo:** [flopdy on AWS Lightsail](https://flopdy.yyaex8bhyrtby.us-east-1.cs.amazonlightsail.com/)
- **Source:** [github.com/azharizz/flopdy-kiroween](https://github.com/azharizz/flopdy-kiroween)
- **Every number:** [docs/BENCHMARKS.md](https://github.com/azharizz/flopdy-kiroween/blob/main/docs/BENCHMARKS.md)
- **Kiro specs, steering, hooks and agents:** [.kiro/](https://github.com/azharizz/flopdy-kiroween/tree/main/.kiro)

- **Kiro log:** [docs/KIRO_LOG.md](https://github.com/azharizz/flopdy-kiroween/blob/main/docs/KIRO_LOG.md)
