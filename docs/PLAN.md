# Flopdy: Ask the Internet by Floppy Disk

**Kiroween 2026, Resurrection track**
**Deadline:** 4 Dec 2026, 2:00 PM PT (5 Dec, 5:00 AM WIB)
**Status:** Plan approved · research done (`RESEARCH.md`) · Siyavula dataset downloaded (`data/siyavula/`) · nothing built yet

---

## 1. One-sentence pitch

Teachers in schools with no internet write questions onto a floppy disk. Someone travelling to town carries it, a connected computer answers with AI, and the answers come back on the same disk.

## 2. What we resurrect

| | |
|---|---|
| **Dead technology** | Sneakernet + DakNet (MIT, ~2004): data carried physically to places with no network, store-and-forward |
| **Dead medium** | 3.5" floppy disk (1.44 MB) |
| **Historical precedents** | DakNet (MIT, 2000s: buses carried data to villages); El Paquete Semanal (Cuba: hard drives carried by hand) |
| **What's new** | Two-way traffic: requests go out, answers come back. AI fills the requests at the connected end. |

## 3. Why this is different from Kolibri / UNICEF Learning Passport

- **Kolibri / Learning Passport = library.** Content is curated upstream and pushed down. Teachers can't ask for anything.
- **Flopdy = post office.** The teacher asks for exactly what their class needs, and the answer comes back.
- They work together: Flopdy can carry Kolibri content too. We don't compete with them.

## 4. How it works

```
 VILLAGE SCHOOL (offline)         CARRIER            TOWN (internet)
 ┌──────────────────┐                             ┌──────────────────┐
 │ Teacher writes   │   💾 floppy carried  ───▶   │ Gateway reads    │
 │ requests         │                             │ requests         │
 │                  │                             │ AI makes answers │
 │ Teacher reviews  │   ◀───  💾 floppy back      │ Signs + writes   │
 │ & approves       │                             │ to disk          │
 │ Opens offline    │                             │                  │
 └──────────────────┘                             └──────────────────┘
```

**Request lifecycle:** `draft → packed → in transit → answered | overflow → delivered → approved | rejected`

## 5. Hardware (nothing custom)

| Item | Cost | Notes |
|---|---|---|
| USB floppy drive | ~$15 | One per site |
| 3.5" floppy disks | ~$1–3 each | Old stock (no longer manufactured); test every disk |
| Any laptop | existing | One at school, one in town. **Demo laptop: Windows 11 x86** (floppy unreliable on macOS) |

**Same file works on USB or CD-R.** Floppy is the hero of the demo; real schools can use whatever they have.

## 6. Disk format

Two files on the disk (self-opening; details in RESEARCH.md 6.9):

- `OPEN.HTML`: tiny reader (≤ 50 KB) that verifies, decompresses, and shows content offline in any browser, nothing to install
- `DATA.SNK`: the bundle (layout below)

```
manifest.json     id, from_site, to_site, created_at, seq, chunk hashes (SHA-256)
signature         Ed25519 signature of the manifest (verified via WebCrypto)
requests/*.json   { id, teacher, subject, grade, language, text, created_at }      (school → town)
inventory.json    hashes of everything the school already has → town sends only what's missing
feedback.json     👍/👎 + reason on earlier answers                                  (school → town)
answers/*.html    clean HTML + MathML formulas, AI-translated to the school's language (town → school)
images/*          small AVIF photos, SVG diagrams
receipts.json     state of every request id (answered / overflow / failed)
parity            Reed-Solomon repair data (~10%) for bad floppy sectors
```

**1.44 MB budget rules**
- Answers are text/HTML (gzip), SVG diagrams, and small AVIF images. No audio or video in the MVP.
- A pack must never exceed 1,440 KB **including** `OPEN.HTML` and parity. If answers don't fit, the rest waits in an **overflow queue** for the next trip, and receipts show them as "overflow".

## 7. Inputs (what the app accepts)

**School side: what the teacher puts in**

| Input | MVP | Later |
|---|---|---|
| Typed request (subject, grade, language, question) | ✅ | |
| Request in any language (AI translates) | ✅ | |
| Feedback on an answer (👍 / 👎 + reason), rides back on the next floppy | ✅ | |
| Page number or photo of a textbook page ("fix this") | | ✅ |
| Voice request | | ⏸ audio not a priority |

**Gateway side: material the AI can use**

| Format | MVP | Notes |
|---|---|---|
| ePub | ✅ | Siyavula, StoryWeaver; already HTML + images |
| HTML / Markdown / plain text | ✅ | Wikipedia/Wikibooks exports |
| Images (JPG, PNG, SVG) | ✅ | Diagrams and photos |
| PDF | Later (first after hackathon) | Most common, but messy extraction |
| DOCX / PPTX | Later | Teacher-made files |
| Kolibri / Kiwix packages | Later | "We can carry Kolibri content too" |
| Audio / video | ⏸ | Not a priority |

**Rule: one internal format.** Every input is converted at the gateway before compression:

```
Any input → clean HTML + MathML (formulas) + AVIF/SVG (images) + index.json → compress → floppy
```

So the floppy reader (`OPEN.HTML`) only understands one format and stays ≤ 50 KB.

**Preprocessing (one time, per source book):** unzip → clean HTML → split into sections → images: photos → AVIF, diagrams → AVIF/SVG, formula PNGs → MathML via AI vision → build `index.json`. Output in `data/processed/`. (Siyavula Gr 10 Maths: 8,561 formula PNGs = 34 MB → ~1 MB of MathML text.)

## 8. MVP scope (must have)

Three parts (stack in `RESEARCH.md` §6.5):

- **School app:** offline web app (React PWA)
- **Gateway:** Rust server (axum) in town, with AI + encoders
- **`OPEN.HTML`:** tiny reader written onto every floppy

**School app**
1. Write a request in the teacher's language (subject, grade, language, question)
2. Pack it to the floppy (with inventory + feedback)
3. Import the return disk and verify the signature + hashes
4. Review each answer and approve or reject it (AI answers never reach students without teacher approval)
5. Browse approved answers offline, print them

**Gateway**
1. Import the disk and verify it
2. Translate the request to English → AI answers from the preprocessed library
3. Translate the answer to the school's language (cached; provider = Claude / OpenAI / DeepSeek, by config)
4. Compress (gzip text, AVIF/SVG images), send only what's missing, fit into 1.44 MB, overflow → queue
5. Sign, add parity + receipts + `OPEN.HTML`, write back to the disk

**`OPEN.HTML` reader (on every floppy)**
- Any computer, any modern browser, offline, nothing installed: verify → decompress → show

**Preprocessing (one time):** Siyavula ePubs → `data/processed/` (section 7)

**Safety**
- A tampered disk is rejected with a clear message
- The same disk imported twice changes nothing (idempotent)
- Old/out-of-order disks don't overwrite newer data

## 9. Out of scope (do NOT build)

- Student records / grades (privacy, too much scope)
- Audio and video (later; documents + images only)
- PDF / DOCX input (later; see section 7)
- A full learning management system
- Multi-hop routing across many carriers (mention as future work)
- Real school pilot claims (unless one actually happens)

## 10. Three-minute demo script

| Time | Scene |
|---|---|
| 0:00–0:25 | Problem: rural school, no internet. Teacher needs a worksheet. Show the Kolibri/library gap. |
| 0:25–0:45 | History: floppy sneakernet + MIT DakNet (buses carried village data). "We brought it back." |
| 0:45–1:15 | School laptop, **Wi-Fi off**. Teacher writes 2 requests → saves to a real floppy (drive noise 🔊). |
| 1:15–1:30 | Floppy carried across the room. Label on screen: *"Simulated trip to town."* |
| 1:30–2:00 | Gateway: reads disk, AI writes a grade 5 fractions worksheet **and translates it** to the school's language, fits into 1.44 MB, writes back. |
| 2:00–2:25 | Back at school (still offline): double-click `OPEN.HTML` on the floppy → verify ✅ → worksheet opens in the teacher's language; teacher approves. |
| 2:25–2:40 | Tamper test: edit a file on disk → rejected ❌. |
| 2:40–3:00 | How Kiro built it + "works on USB/CD-R too" + closing line. |

## 11. How we use Kiro (for the write-up)

- **Specs:** disk format, request lifecycle, 1.44 MB packing, signature verification
- **Steering:** offline-first, teacher-in-the-loop, never exceed 1.44 MB, no student data
- **Property-based tests:**
  - duplicate import = no change
  - out-of-order disks = newest wins, nothing lost
  - any tampered byte = rejected
  - packed size is always ≤ 1,440 KB
- **Hooks:** on change to the disk format/schema → run validation + property tests; on change to compression code → run the benchmark script against the baselines (`RESEARCH.md` §6.7)
- **MCP tool (stretch):** lets Kiro create, pack, and corrupt test disks to check behavior

## 12. Timeline

| Dates | Goal |
|---|---|
| 12–18 Nov | Kiro specs + steering. Buy floppy drive + disks. **Interview 1 real teacher.** Day-1 benchmarks (`RESEARCH.md` §6.7). Preprocess Siyavula demo chapters. Disk format + packing works. |
| 19–25 Nov | School app + Gateway + `OPEN.HTML` end-to-end (without AI first). Signatures, parity, inventory, receipts, property tests. |
| 26 Nov–1 Dec | AI answering + translation, overflow queue, teacher approval, floppy-style UI polish. Deploy public URL. |
| 2–3 Dec | Record + edit video (< 3 min). README, license, Kiro write-up. |
| **4 Dec AM** | Submit (don't wait until 2 PM PT). |

## 13. Submission checklist

- [ ] Public GitHub repo + open-source license (MIT)
- [ ] `/.kiro` folder at repo root, NOT in `.gitignore`
- [ ] Working URL judges can test (gateway with server-side API key; sample disk file downloadable for judges without a floppy drive)
- [ ] YouTube video under 3 minutes
- [ ] English project description + Kiro usage write-up

## 14. Risks

| Risk | Plan |
|---|---|
| "Isn't this Kolibri?" | Library vs post office (section 3) |
| AI gives wrong answer to kids | Teacher must approve every answer |
| Floppy drives/disks fail | Keep spares; app also works with a normal file/USB; **demo on Windows 11 x86** (floppy unreliable on macOS) |
| Judges have no floppy drive | Web demo accepts `DATA.SNK` file upload; provide downloadable sample disk files |
| Bad AI translation (rare languages) | Label "AI-translated", teacher approval, compare against human translations (Siyavula Afrikaans, StoryWeaver) |
| Scope creep | Stick to section 8, cut stretch items first |
| Not validated with users | Get at least 1 teacher interview, quote it in the video |

## 15. Open questions

- [ ] Team roles (max 3 people): who builds School mode, Gateway, video?
- [ ] Which teacher can we interview this week?
- [ ] 2 demo languages besides English (one common, one less common)
- [ ] Formula PNGs → MathML: convert demo chapters only, or ask Siyavula for source files?
- [ ] StoryWeaver stories: someone logs in and downloads them (or email help@storyweaver.org.in)
- [ ] Still open from `RESEARCH.md` §9: D3 demo laptop, D5 who runs the gateway, D8 hosting
- [x] Name: Flopdy (floppy + study)
