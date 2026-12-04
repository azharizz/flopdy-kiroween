# Flopdy: Research & Requirements

**Date:** 12 Nov 2026 · **Status:** Research done, decisions confirmed (section 9)
**Read with:** `PLAN.md`

---

## 0. Verdict (TL;DR)

| Question | Answer |
|---|---|
| Is the problem real? | ✅ Yes. ~2,121 Indonesian villages still have no internet (Komdigi, Dec 2025). |
| Does someone already do exactly this? | ⚠️ Close, but no. One 2025 research prototype does bus-carried requests, but with **no AI and no floppy**, and only tested on a campus. No product found. |
| Is the floppy workable? | ⚠️ Yes on **Windows 11 (x86/x64)**. **Unreliable on modern macOS.** Disks are only old stock (~$1–3 each). |
| Can it be built as a web app? | ✅ Yes, all needed browser features exist (Chrome/Edge best). |
| Biggest risk | Three Kiroween entries are already **BBS revivals** (Séance BBS, Haunted Terminal, Afterlight BBS) → don't pitch as "FidoNet/BBS"; pitch as **floppy courier (DakNet-style)**. |

---

## 1. The problem (story is global; Indonesia used as one real example)

- **~2,121 villages are blank spots** (no internet) in 3T regions, per Komdigi, 10 Dec 2025. [detik]
- Blank spots are concentrated in **Kalimantan, Papua, NTT**. Teachers there turn digital material into **printed** material and pre-download videos. [UNY journal]
- Teachers in disadvantaged areas struggle to get **textbooks** and basic services like **electricity**. [UNICEF Indonesia]
- **Government hook 🔥:** In 2025 the government shipped **124k–288k interactive flat panels (IFP)** to schools (sources disagree), targeting **1 million in 2026, 3T first**. For schools without internet, content is delivered via **"specially prepared external storage"**. [NU Online, Medcom, Bisnis]
  → **The government already does sneakernet, but one-way.** Teachers can't ask for what they need. Flopdy fills that gap.
- Experts already flag the panels' **internet, electricity, and maintenance** problems. [Bisnis, Mastel]

**Takeaway:** story is **global**, using Indonesia (and the Africa data in REALITY.md) as concrete examples. Interviewing a local teacher is still the easiest real validation.

## 2. Existing solutions (competitors)

| Solution | What it does | Two-way requests? | AI? | Gap we fill |
|---|---|---|---|---|
| **Kolibri** (Learning Equality) | Offline library; content via USB; syncs progress peer-to-peer | ❌ | ❌ | Teachers can't request new content |
| **UNICEF Learning Passport** | Hub + local Wi-Fi + USB updates | ❌ | ❌ | Same |
| **Kipin School / Kipin Classroom** (Indonesia) | Download-once offline app, local Wi-Fi server; claims 350k schools | ❌ | ❌ | Needs internet to download first |
| **Rumah Belajar / Awan Penggerak** (Kemendikbud) | Govt portal; Awan Penggerak runs on local host without internet | ❌ | ❌ | Fixed content |
| **IFP panel external storage** (govt 2025–26) | Pre-loaded content on storage for offline panels | ❌ | ❌ | One-way |
| **DTN learning platform** (KAUST, arXiv Nov 2025) | Raspberry Pi nodes; campus bus carries student topic requests (Wikipedia) | ✅ | ❌ | **Closest prior work.** Needs custom hardware, no AI, campus-only test |
| **Offline AI tutors** (Arapai, ShikshaEdge, Satya) | Small LLM running locally on school hardware | n/a | ✅ small | Weak models on old hardware; no internet-quality answers |

**Our unique combination:** physical media (floppy/USB) + teacher requests + strong AI at the connected end + teacher approval. Not found anywhere else.

**Be honest in the pitch:** cite the KAUST paper as academic precedent. "Researchers proved the idea with buses and Raspberry Pis; we made it work with a $15 floppy drive and AI."

## 3. History (what we resurrect)

| Precedent | Facts | Use in pitch |
|---|---|---|
| **Sneakernet + floppy** | 1980s–90s: data carried on disks between computers | The core "dead tech" |
| **DakNet** (MIT Media Lab, ~2004) | Name means "post" in Hindi. Buses with Wi-Fi carried data to village kiosks in India/Cambodia; ~$580 bus kit; used for land-record queries. Village **power** was a recurring problem. | "We resurrect DakNet, but with a floppy instead of a $580 bus kit" |
| **El Paquete Semanal** (Cuba, ~2008–) | ~1 TB weekly on hard drives, carried by runners. **One-way**, distributor-curated. | Proof that human courier networks work at scale |
| ~~FidoNet / BBS~~ | ⚠️ 2026 entries **Séance BBS** and **Haunted Terminal** already revive BBS | Mention briefly only; don't use a BBS look |

## 4. Kiroween 2026 competition scan

Resurrection entries found (Nov 2026): Revenant Reader (Google Reader/RSS), **Séance BBS**, **Haunted Terminal** (BBS), SATAN Reborn (1995 security tool), Puhelu (1950s phone + Arduino), Victorian Signal Box. Earlier brief: Raise Dead, ADVENT, Afterlight BBS.

- ✅ **No floppy-disk project found.**
- ⚠️ 3 BBS-style entries → avoid a BBS/terminal UI.
- Note: a **Best Student Project: Resurrection** prize exists (all members must be students).
- Judging period: **16 Dec 2026 – 29 Jan 2027**.
- ⚠️ The official rules page blocked our fetch (403). **Re-check rules manually** (working-URL and hardware requirements).

## 5. Hardware findings (floppy)

| Item | Finding |
|---|---|
| Disks | No longer manufactured; new old stock. ~$1–3 per disk (e.g., TDK 5-pack $9, 25-pack ~$27, Imation 50-pack ~$33). Some are untested/"as-is" → **test every disk**. |
| USB floppy drive | ~$15. **Windows 11 x86/x64: works** (appears as `A:`; may be hidden in Explorer, type `A:`; plug directly into the laptop, not a hub). **Not Windows on Arm.** |
| macOS | ⚠️ Recent macOS: FAT12/floppy support **unconfirmed, user reports of problems**. → **Demo on a Windows laptop.** |
| Capacity | 1.44 MB ≈ ~700 pages of plain text. Enough for worksheets/explanations; **no video**. |

**Requirement:** the app must also work with a normal file (USB, CD-R, upload/download) → judges without a floppy drive can test it.

## 6. Tech stack & compression (deep dive)

> **Scope decision (12 Nov 2026):** MVP = **documents + images only**. Audio and video are **not a priority** (kept below for reference only).
>
> **Build vs reuse:** we start with proven codecs, but we can always build our own (custom format, dictionary, or codec) later. Every choice is **benchmarked against the alternatives** on our real content; we keep whichever wins.

### 6.1 Reality check first: what fits on one floppy?

1 floppy = **1,440 KB**. Your example load, with the **best realistic codec** for each type:

| Content | Best codec | Size per item | Total | Fits? |
|---|---|---|---|---|
| 100,000 words (~600 KB raw) | Brotli-11 / xz / zstd-19 + trained dictionary | ~3.5–4× smaller | **~150–170 KB** | ✅ ~12% of disk |
| 200 images (photo, 480px) | AVIF | ~8–15 KB | **1.6–3 MB** | ❌ |
| 200 images (diagrams as SVG) | SVG + Brotli | ~1–4 KB | **0.2–0.8 MB** | ⚠️ tight |
| 100 audio × 1 min (speech) | Opus 6 kbps | ~45 KB | **4.5 MB** | ❌ |
| 100 audio × 1 min (speech) | **Codec2 1,200 bps** | ~9 KB | **~0.9 MB** | ⚠️ tight |
| 100 audio × 1 min (speech) | **Text + offline TTS** (synthesize on school laptop) | ~1 KB | **~0.1 MB** | ✅ |
| 100 video × 1 min | AV1 240p @ ~50 kbps | ~375 KB | **~37 MB** | ❌❌ (= 26 floppies) |
| 100 video × 1 min | **Slideshow** (SVG/AVIF slides + TTS script) | ~20–50 KB | **2–5 MB** | ❌ but 10× better |

**Conclusion:** No codec makes 100 videos fit on a floppy. The physics says no. So Flopdy uses **4 tricks**, in this order:

1. **Send the recipe, not the dish (biggest win).** Send text and let the school laptop rebuild the media: diagrams as SVG, tables/charts as data. (Later: speech via offline TTS, "videos" as slides + narration.) 10–100× smaller than any codec.
2. **Never send what they already have.** The outbound floppy carries an **inventory** (hashes of everything the school has). The gateway only sends what's missing (rsync-style delta).
3. **Best codec per media type** (table 6.2).
4. **Doesn't fit? It waits or spans.** Overflow queue for the next trip, or **"Disk 1 of N"** multi-disk spanning (very nostalgic: Windows 95 shipped on 13 floppies).

**One-time heavy stuff** (the app itself, compression dictionary, a starter library; later a TTS voice ~63–75 MB) is installed **once**, from a CD-R or USB. Floppies carry only the weekly traffic.

### 6.2 Best codec per media type

| Media | Pick | Why | Runner-up | Avoid |
|---|---|---|---|---|
| **Text / HTML / JSON** | **gzip/deflate at max level** (e.g. Zopfli-style encoder on the gateway), decoded by the **browser's built-in `DecompressionStream`**: zero decoder bytes on the disk (see 6.9) | Self-opening disk needs no extra decoder; works offline in every modern browser | **zstd -19 + trained dictionary** via a Rust WASM decoder (~150–300 KB est.): switch only if the benchmark shows it saves more than the decoder costs | xz (needs a decoder, slow) |
| **Photos** | **AVIF** | Smallest at matched quality in 2026 tests (≈40–60% of JPEG); native in Chrome, Firefox, Safari | JPEG XL (35–55% of JPEG; Chrome 155 ships it, Firefox still not) | JPEG, PNG |
| **Diagrams / charts / math** | **SVG** (minified + compressed) | Vector, often 1–4 KB, sharp at any size | AVIF grayscale | PNG screenshots |
| ⏸ **Speech audio** (later) | **Codec2 1,200 bps** (~9 KB/min) | Built for ultra-low bitrate speech (0.45–3.2 kbps); a **pure Rust crate exists** | Opus 6 kbps (~45 KB/min, browser-native; Opus 1.5 neural enhancement helps but is off by default) | MP3/AAC |
| ⏸ **Speech (generated)** (later) | **Text + Piper TTS (WASM, offline)** | ~1 KB/min carried; voice installed once (~63–75 MB) | Kitten TTS (~8 MB, smaller, lower quality) | — |
| ⏸ **Music** (later) | Opus 16–24 kbps | Only if really needed | — | — |
| ⏸ **Video** (later) | **Slides + narration** by default; **AV1** (SVT-AV1/rav1e) 240p only if motion is essential | Video is the enemy of 1.44 MB | — | H.264 |

⚠️ **Codec numbers are from vendor/blog tests and listening comments, not our content.** Day-1 task: benchmark with **our real worksheets**, then lock the choices.

### 6.3 Reliability: old floppies have bad sectors

- New-old-stock disks: forum reports ~**1–2% fail to format**; cheap brands 2–3× worse; 1.44 MB disks fail more than 720 KB ones; dirt causes errors.
- Fix: **Reed-Solomon parity** (~10% extra) so a few bad sectors don't kill the whole bundle, plus a **per-chunk hash** (the RS crate doesn't detect corruption by itself).
- Also: format-check every disk before first use.

### 6.4 Architecture (Rust core, used everywhere)

```
                 ┌──────────────────────────────────────┐
                 │  floppy-core  (Rust library)         │
                 │  pack/unpack · compress · sign ·     │
                 │  hash · Reed-Solomon · delta/dedup   │
                 └───────┬───────────────────┬──────────┘
   WASM only if needed   │                   │native
                 ┌────────▼────────┐  ┌───────▼─────────────────┐
                 │ SCHOOL app (PWA)│  │ GATEWAY server (Rust)   │
                 │ + OPEN.HTML     │  │ axum + AI (answer +     │
                 │ offline browser │  │ translate) + ENCODERS   │
                 │ verify + decode │  │ (gzip/zopfli, AVIF) +   │
                 │ + view (built-  │  │ preprocessing (ePub →   │
                 │ in browser APIs)│  │ HTML/MathML/AVIF/SVG)   │
                 └─────────────────┘  └─────────────────────────┘
```

**Key idea:** school laptops only **decode** (cheap, browser built-ins). The gateway does all the heavy work: AI, translation, encoding, preprocessing.

### 6.5 The stack

| Layer | Choice | Notes |
|---|---|---|
| Core library | **Rust** (`floppy-core`) | One code path for pack/verify = PBT target |
| Rust → browser | **wasm-bindgen + wasm-pack** (only if needed) | MVP reader uses browser built-ins; WASM only for option B or Reed-Solomon decode |
| School UI | **React + TypeScript + Vite PWA** (write requests, library); the floppy itself carries `OPEN.HTML` (6.9) | Fastest way to a polished UI. (Full-Rust UI via Leptos is possible but slower to build; skip) |
| Gateway | **Rust + axum** server | Hosts AI calls + encoders; API key server-side |
| Desktop wrapper (optional) | **Tauri 2** | Only if the browser floppy access is painful; capability-based fs plugin |
| Disk access (web) | File System Access API (Chrome/Edge) + upload/download fallback | |
| Container format | Own simple format: **JSON manifest** (gzip) + blobs → split into **Reed-Solomon shards** | JSON parses natively in the browser = zero reader bytes; own format = better spec story |
| Text compression | **MVP:** `flate2` / `zopfli` crates (max gzip/deflate on gateway) → browser `DecompressionStream` decodes · **Option B:** `zstd` + `ruzstd` (WASM) | Benchmark A vs B on day 1 |
| Images | `ravif` (AVIF encode, gateway) → browser decodes natively | |
| ⏸ Speech (later) | `codec2` crate (pure Rust, v0.3.1, Jul 2026): encode on gateway, decode in WASM → Web Audio | |
| ⏸ TTS (later) | Piper via WASM (voice installed once) | Not in MVP |
| ⏸ Video (later) | `rav1e` / SVT-AV1 via ffmpeg on gateway; browser plays AV1 natively | Not in MVP |
| Error correction | `reed-solomon-simd` (v3.1, maintained) | Avoid `reed-solomon-erasure` (seeking maintainers, last update 2023) |
| Dedup / delta | `fastcdc` (v4, FastCDC 2020) + **SHA-256** (`sha2`) hashes | Powers the "inventory" trick; SHA-256 because the reader verifies with built-in WebCrypto (BLAKE3 isn't built in) |
| Signatures | `ed25519-dalek` (or `ed25519-compact`, wasm-friendly) | WebCrypto Ed25519 also available in browsers |
| Serialization | `serde_json` | Matches the JSON manifest |
| Tests | `proptest` (Rust PBT) + Vitest for UI | Kiro property-based testing story |
| AI | Provider-agnostic gateway (Claude / OpenAI / DeepSeek) | Answers + translation (section 6.8) |

### 6.6 MVP vs later (to stay inside 22 days)

| MVP (must) | Stretch | Later |
|---|---|---|
| **Self-opening disk** (`OPEN.HTML` reader), **documents** (text/HTML, built-in gzip), **images** (SVG + small AVIF), signing, Reed-Solomon, inventory/delta, overflow queue | "Disk 1 of N" spanning, JPEG XL, zstd+dictionary (option B), own custom compression/dictionary experiments | Audio (Codec2, TTS), video (AV1, slideshow builder), DMF 1.68 MB format |

### 6.7 Day-1 benchmark tasks (before locking choices)

1. Take 10 real worksheets → compare max gzip (built-in decode) vs zstd-19+dict (+ decoder size). Option B wins only if `zstd savings > decoder size` on a typical disk.
2. 20 sample images → AVIF vs JPEG XL vs WebP at the same visual quality (SSIM), at 320/480 px.
3. Write a bundle to a real floppy → corrupt 3 sectors → does Reed-Solomon recover it?
4. Open `OPEN.HTML` straight from the floppy (`file://`) in Chrome, Edge, Firefox on Windows 11: does decompress + verify + display work fully offline? Measure the reader's size.
5. Keep a small benchmark script in the repo so any future custom codec/format is compared against these baselines automatically (good Kiro hook).

### 6.8 AI translation layer (added 12 Nov 2026)

**Idea:** we only have English material, but every school gets it in its own language. Translation happens at the gateway (online), **before** compression.

**Pipeline (gateway):**
```
Teacher request (any language)
  → AI translates request → English
  → AI answers / picks English material
  → AI translates answer → teacher's language   (glossary keeps key terms consistent)
  → cache translation (translate once, reuse for every school with that language)
  → compress (gzip; per-language zstd dictionary only if option B wins) → sign → floppy
```

**Rules**
- **Always compress last.** Translate first, then compress. Compressed data can't be translated.
- **Provider-agnostic AI:** one small `Translator` interface in the Rust gateway with switchable providers (**Claude, OpenAI, DeepSeek**). Choose by config, so we can compare quality and cost per language.
- **Trust:** every translated page is labelled "AI-translated" and goes through teacher approval (already F6). Quality drops for low-resource languages (see LoraxBench, section 9 D4 sources). Later: back-translation check to flag risky passages.
- **Size:** non-Latin scripts (Thai, Amharic, Hindi…) take 2–3 bytes per character in UTF-8, so the same page can be bigger before compression. A per-language trained dictionary closes part of the gap. **Benchmark per language.**
- **Optional:** include the English original side by side (doubles text size; teacher toggles it).

**MVP:** English + **2 demo languages** (pick one high-resource and one lower-resource language to show both quality levels). Judges see the same worksheet arrive in 3 languages.

**New requirements**
- **F9** Teacher can write a request in their language; gateway translates it to English.
- **F10** Gateway translates answers into the school's language before packing; translations cached and reused.
- **F11** AI provider is configurable (Claude / OpenAI / DeepSeek) without code changes.
- **F12** Every translated item is marked "AI-translated" and shows the source language.

### 6.9 Self-opening disk (decided 12 Nov 2026)

Like 1990s self-extracting archives (PKZIP SFX): the reader travels **on the floppy**, so any computer can open it with nothing installed and no internet.

```
FLOPPY (1.44 MB)
├── OPEN.HTML   reader: verify + decompress + display   (target ≤ 50 KB)
└── DATA.SNK    compressed documents + images            (everything else)
```

**Reader uses only browser built-ins (work offline, no download):**
| Job | Built-in |
|---|---|
| Decompress text | `DecompressionStream('gzip' / 'deflate-raw')` |
| Show images | native AVIF + SVG |
| Verify tampering | WebCrypto SHA-256 + Ed25519 |
| Pick the data file | `<input type="file">` (fallback if `file://` blocks loading `DATA.SNK` directly) |

**Rules**
- **HTML, not `.exe`:** an executable on a floppy looks like a virus; HTML is safe and works on Windows, Mac, and Linux.
- The reader **only reads**. Writing requests + the long-term library stay in the full Flopdy app.
- Requires a modern browser (Chrome/Edge/Firefox from roughly the last 2 years).
- **Open question:** Reed-Solomon repair inside the reader. Either a small JS/WASM RS decoder (measure the size) or, if a chunk is damaged, the reader says so and the full app repairs it. Decide after day-1 test 4.

## 7. Expected workflow (end to end)

**Actors:** 👩‍🏫 Teacher (village, offline) · 🚌 Carrier (anyone travelling to town) · 🖥️ Gateway operator (town, internet; e.g., district office, internet café, or the teacher themself)

```
1. 👩‍🏫 Opens Flopdy (School mode) on the school laptop. No internet.
2. 👩‍🏫 Writes requests: subject, grade, language, question.
        e.g., "Grade 5 fractions worksheet, 10 questions + answer key"
3. 👩‍🏫 Inserts floppy → "Pack" → app writes DATA.SNK + OPEN.HTML (signed, ≤1.44 MB, with inventory + feedback).
4. 🚌 Carrier takes the floppy to town (market day, district meeting, etc.).
5. 🖥️ Gateway (Gateway mode, online) → inserts floppy → app verifies signature.
6. 🖥️ AI translates requests → answers from the library → translates back → only missing content is sent → fitted into 1.44 MB.
        Anything that doesn't fit → overflow queue (next trip).
7. 🖥️ App signs the return bundle + receipts → writes to the same floppy.
8. 🚌 Carrier brings the floppy back.
9. 👩‍🏫 Inserts floppy → app (or `OPEN.HTML`, on any computer) verifies ✅ (tampered → rejected ❌).
10. 👩‍🏫 Reviews each answer → Approve / Reject.
        (Nothing reaches students without teacher approval.)
11. 👩‍🏫 Approved answers saved in the laptop library (offline, permanent).
        Teacher shows them on screen / IFP panel / projector, or prints.
12. Floppy is reused for the next round of requests.
```

**Request lifecycle (same as PLAN.md):** `draft → packed → in transit → answered | overflow → delivered → approved | rejected`

## 8. Requirements (for developers)

### Functional (must)
- **F1** Teacher creates, edits, and deletes requests offline.
- **F2** Pack requests to `DATA.SNK` (+ `OPEN.HTML`); refuse if > 1,440 KB.
- **F3** Gateway imports a bundle, verifies it, and rejects it on any hash/signature mismatch with a clear message.
- **F4** Gateway generates answers with AI (text/HTML + optional small images).
- **F5** Gateway packs answers ≤ 1,440 KB; the rest goes to the overflow queue with receipts.
- **F6** School imports the return bundle, verifies it, and shows each answer for approve/reject.
- **F7** Approved answers are browsable offline and printable.
- **F8** Works with the floppy drive (Chrome/Edge) **and** with plain file upload/download (any browser).
- **F13** Every floppy is **self-opening**: it carries `OPEN.HTML`, which verifies, decompresses, and shows the content offline in any modern browser, with nothing installed. Reader target ≤ 50 KB.
- **F14** Gateway ingests ePub, HTML/Markdown/text, and images (JPG/PNG/SVG), converting all of them into one internal format (clean HTML + MathML + AVIF/SVG + `index.json`). PDF/DOCX later.
- **F15** Teacher feedback (👍/👎 + reason) rides back on the next floppy and is stored at the gateway.
- **F16** The outbound floppy carries an inventory; the gateway never re-sends content the school already has.

### Non-functional
- **N1** School mode works with **zero internet** after first load (PWA).
- **N2** Importing the same bundle twice = no change (idempotent).
- **N3** An older bundle never overwrites newer data (sequence numbers).
- **N4** The AI key is never in the browser.
- **N5** No student personal data stored or carried.
- **N6** UI readable for low-tech users: big buttons. App UI in English (MVP); content arrives translated (F10).

### Property tests (Kiro PBT)
- Any packed bundle ≤ 1,440 KB.
- Any single flipped byte → verification fails.
- Import(A); Import(A) == Import(A).
- Any shuffled order of bundle imports → same final state.
- Every request ends up in exactly one receipt state.

## 9. ✅ Decisions (confirmed 12 Nov 2026)

| # | Decision | Status |
|---|---|---|
| D1 | Target | ✅ **General / global** (Indonesia + Africa data as examples) |
| D2 | Pitch framing | ✅ **Floppy courier / DakNet revival** (not FidoNet/BBS) |
| D3 | Demo laptop OS | ⏳ Open. Recommended: **Windows 11 x86** (floppy unreliable on Mac) |
| D4 | Answer language | ✅ **English source material + AI translation** to the teacher's language (section 6.8). Demo languages: ⏳ TBD |
| D5 | Who runs the gateway | ⏳ Open. Teacher themself on a town trip, or district office (ask in interviews) |
| D6 | Show answers on govt IFP panels? | Story point only, an Indonesia example ("feeds the 1M panels"); no integration |
| D7 | Name | ✅ **Flopdy** (floppy + study) |
| D8 | Hosting | ⏳ Open. Vercel (fastest) or AWS Amplify (sponsor-friendly) |
| D9 | MVP media | ✅ Documents + images only; audio/video later |
| D10 | Self-opening disk | ✅ `OPEN.HTML` on every floppy, browser built-ins only (section 6.9) |
| D11 | Inputs | ✅ ePub, HTML/MD/text, images (PDF/DOCX later); see PLAN.md §7 |

## 10. Still to validate (needs humans, not Google)

1. **Teacher interviews (1–3):** use the script below. Target: a teacher in a 3T/blank-spot area, or one who used to work there.
2. **Hardware test:** buy a drive + disks → does it work on the demo laptop? Real read/write speed?
3. **Size test:** generate 5 real worksheets → how many fit in 1.44 MB?
4. **Re-check the official Kiroween rules** (our fetch was blocked).
5. **Formula conversion:** test AI vision on ~50 Siyavula formula PNGs → MathML. Accuracy? Cost per book?

### Interview script (15 min, Bahasa Indonesia OK)
1. Where do you teach? How often is there signal/internet? Electricity?
2. When you need new teaching material, what do you do today?
3. How often does someone from school travel to town? Who? How often?
4. If you could ask for **anything** and get it in a week, what would you ask for? (Get 3 real examples.)
5. Would you trust an AI-made worksheet if you could check it before using it?
6. Does your school have a laptop? A government interactive panel? A printer?
7. Would a 1-week wait be okay? Too slow?

## 11. Datasets

| Dataset | Status | Size | License | Use |
|---|---|---|---|---|
| **Siyavula** (6 ePubs: Gr 4/5/6 Natural Sciences Eng, Gr 10 Maths Eng, Gr 6 NS + Gr 10 Maths Afrikaans) | ✅ Downloaded → `data/siyavula/` | 244 MB | CC BY (unbranded) | Main source library; Afrikaans = human translation to check AI translation |
| **StoryWeaver** (illustrated stories, 261 languages) | ⏳ Full stories need a login; public story list + covers available | cap 300 MB | CC BY 4.0 | Images + human translations |
| Wikimedia Commons SVG diagrams | Not downloaded | — | Per file | Later |
| AI2 ARC / TQA (test questions) | Not downloaded | — | Research / non-commercial | Internal testing only |
| FLORES-200 / FLORES+ | Not downloaded | — | Conflicting | Later (translation eval) |

**What's inside the books (checked):**
- Gr 6 Natural Sciences: 31 MB images (329 JPG/PNG) vs **0.7 MB text**.
- Gr 10 Maths: **8,561 formula PNGs (34 MB)** with no formula source text, plus 960 diagram PNGs (7.4 MB), 2.6 MB HTML, 5.5 MB MathJax scripts/fonts (dropped).
- → Preprocessing is required (PLAN.md §7). Formulas → MathML is the biggest saving.

**Rules**
- Only use `www.siyavula.com`. `siyavulaeducation.com` showed gambling spam on 12 Nov 2026 and looks compromised.
- Datasets stay out of the public repo (`.gitignore`); commit only download scripts + `ATTRIBUTION.md`.

---

## Sources

**Problem / Indonesia**
- [detik: Komdigi, 2,121 blank-spot villages (Dec 2025)](https://finance.detik.com/berita-ekonomi-bisnis/d-8252690/duh-komdigi-ungkap-2-121-desa-blankspot-belum-teraliri-internet/amp)
- [Antara: Menkomdigi on 3T internet (31,394 public service points)](https://www.antaranews.com/berita/4895997/menkomdigi-sebut-internet-di-wilayah-3t-bentuk-keadilan-sosial)
- [Bisnis: 1M interactive panels in 3T, internet readiness](https://teknologi.bisnis.com/read/20251117/101/1929510/prabowo-tebar-1-juta-panel-interaktif-di-3t-kesiapan-internet-jadi-sorotan)
- [Bisnis: panel program challenges (internet, electricity, maintenance)](https://teknologi.bisnis.com/read/20251119/101/1929946/pr-program-1-juta-panel-interaktif-prabowo-di-3t-internet-listrik-dan-perawatan)
- [Bisnis: Mastel says panels need connectivity](https://teknologi.bisnis.com/read/20251118/101/1929679/mastel-sebut-program-1-juta-panel-interaktif-di-3t-butuh-konektivitas-satria-1)
- [NU Online: panels offline via external storage](https://www.nu.or.id/nasional/digitalisasi-pembelajaran-upaya-kemendikdasmen-wujudkan-kelas-interaktif-7KIaT)
- [Medcom: 124k IFP distributed in 2025](https://www.medcom.id/pendidikan/news-pendidikan/aNr1DwzK-gara-gara-ifp-mendikdasmen-sebut-siswa-jadi-candu-belajar)
- [RRI: 288k IFP distributed](https://rri.co.id/bandung/info-kementerian/2301111/alumni-lpdp-diterjunkan-ke-sekolah-3t-dorong-optimalisasi-pembelajaran-digital)
- [UNY journal: blank spots in Kalimantan, Papua, NTT](https://journal.uny.ac.id/index.php/jpip/article/download/19441/11916)
- [UNICEF Indonesia: digital learning landscape](https://www.unicef.org/indonesia/media/13421/file/Analisis%20Situasi%20untuk%20Lanskap%20Pembelajaran%20Digital%20di%20Indonesia.pdf)
- [Guru Inovatif: teacher story, SDN Fatubai NTT](https://guruinovatif.id/artikel/menjadi-terang-di-daerah-terpencil)

**Competitors**
- [Kolibri FAQ](https://kolibri.readthedocs.io/en/latest/faq.html) · [Learning Equality](https://learningequality.org/)
- [Kipin School offline](https://guruinovatif.id/artikel/kipin-school-aplikasi-belajar-tanpa-koneksi-internet) · [e27 on Kipin](https://e27.co/how-kipin-is-making-education-more-accessible-in-remote-areas-in-indonesia-20240602/)
- [detik: Awan Penggerak offline teacher app](https://www.detik.com/edu/sekolah/d-7241867/kemdikbud-luncurkan-awan-penggerak-aplikasi-pelatihan-guru-tanpa-akses-internet)
- [Antara: offline student space for 3T](https://en.antaranews.com/news/348177/homepage-v2.html)
- [arXiv 2511.20334: DTN learning platform (KAUST)](https://arxiv.org/html/2511.20334v1)
- [Arapai offline LLM](https://arxiv.org/html/2603.03339v7) · [ShikshaEdge](https://www.kaggle.com/competitions/gemma-4-good-hackathon/writeups/shikshaedge) · [Satya (HN)](https://news.ycombinator.com/item?id=46627618)

**History**
- [DakNet / infoDev excerpt](https://amirhasson.com/wp-content/uploads/2025/05/DakNet~infoDev_w2i_UNICT_Book_Excerpt.pdf) · [KioskNet (MIT CSAIL)](https://people.csail.mit.edu/matei/papers/2007/ccr_kiosknet.pdf) · [NextBillion: FirstMile Solutions](https://nextbillion.net/well-do-the-dirty-work-how-firstmile-solutions-will-serve-220-00)
- [El Paquete Semanal (Wikipedia)](https://en.wikipedia.org/wiki/El_Paquete_Semanal)

**Kiroween 2026**
- [Kiroween Devpost](https://kiroween.devpost.com/) · [Resources](https://kiroween.devpost.com/resources) · [Internshala listing (judging dates)](https://internshala.com/competitions/?p=13309)
- [Séance BBS](https://github.com/xbaystore/seance-bbs) · [Haunted Terminal](https://github.com/ArnavSingh76533/haunted-terminal) · [Revenant Reader](https://github.com/edwinibnu97/revenant-reader) · [SATAN Reborn](https://github.com/duneon97/satan-reborn) · [Puhelu](https://github.com/apn201/puhelu) · [Signal Box](https://dev.to/gggodlin/resurrecting-the-1856-victorian-signal-box-with-kiro-spec-driven-development-property-based-oae)

**Hardware / tech**
- [Windows 11 supports USB floppy (x86/x64)](https://www.newsminimalist.com/articles/windows-11-supports-35-inch-floppy-disks-with-usb-drives-for-data-access-4628d077) · [MS Q&A: type A: to find drive](https://learn.microsoft.com/en-us/answers/a/7870117)
- [Apple Community: FAT on Sequoia issues](https://discussions.apple.com/thread/255764711) · [Apple: FAT12 on Big Sur](https://discussions.apple.com/thread/254627050)
- [Floppy prices: TDK 5-pack](https://ubbthreads.com/store/item/TDK-1-44MB-High-Density-Formatted-3-5-Floppy-Disks-5-Pack-New-Sealed_365016260400.html) · [Floppy buying guide](https://gadgetsfeed.com/best-3-5-floppy-disk/)
- [MDN showDirectoryPicker](https://developer.mozilla.org/en-US/docs/Web/API/Window/showdirectorypicker) · [web.dev open a directory](https://web.dev/patterns/files/open-a-directory)
- [Ed25519 in Chrome 137 / Firefox 129 / Safari 17](https://blog.ipfs.tech/2025-08-ed25519/)
- [LoraxBench: LLMs on 20 Indonesian languages](https://arxiv.org/html/2508.12459v1)

**Datasets**
- [Siyavula open textbooks](https://www.siyavula.com/read)
- [StoryWeaver](https://storyweaver.org.in/) · [StoryWeaver open licensing](https://storyweaver.org.in/v0/blog_posts/392-the-power-of-open-licensing) · [World Bank: StoryWeaver 25k titles, 261 languages](https://blogs.worldbank.org/education/five-steps-get-open-source-books-right-0)
- [OpenStax licensing](https://help.openstax.org/s/article/Licensing-information-of-OpenStax-textbooks) · [AI2 ARC](https://allenai.org/data/arc) · [TQA](https://prior.allenai.org/projects/tqa) · [Commons SVG diagrams](https://c.enwp.org/wiki/Category:SVG_diagrams)

**Compression / codecs / Rust**
- [zstd benchmarks & dictionary training](https://www.mintlify.com/facebook/zstd/resources/benchmarks) · [zstd vs Brotli vs gzip (vendor)](https://blog.blazingcdn.com/en-us/zstandard-compression-for-the-web-zstd-vs-brotli-vs-gzip) · [Benchmarking compression programs (MaskRay, 2025)](https://maskray.me/blog/2025-08-31-benchmarking-compression-programs) · [LZ-family archivers](https://github.com/akaliutau/lz-family-archivers/blob/master/README.md) · [Rust compression libraries](https://blog.logrocket.com/rust-compression-libraries)
- [WebP vs AVIF (ctrl.blog, 2026 update)](https://www.ctrl.blog/entry/webp-avif-comparison.md) · [JPEG XL vs AVIF vs WebP 2026](https://dev.to/pixotter/jpeg-xl-vs-avif-vs-webp-which-format-wins-in-2026-3g6c) · [Cloudinary on AVIF/JXL](https://cloudinary.com/blog/?p=26071) · [AVIF vs WebP vs JPEG 2026](https://slightfuture.com/webdev/avif-vs-webp-vs-jpeg-2026/)
- [Chrome ships JPEG XL (Chrome 155, jxl-rs)](https://developer.chrome.com/blog/jpeg-xl-in-chrome)
- [Opus (Hydrogenaud wiki)](https://wiki.hydrogenaud.io/?title=Opus) · [libopus 1.5 release](https://opus-codec.org/release/stable/2024/03/04/libopus-1_5.html) · [Opus 1.5 demo](https://opus-codec.org/demo/opus-1.5) · [Google Lyra](https://research.google/blog/lyra-a-new-very-low-bitrate-codec-for-speech-compression/) · [CNX on Lyra (listener comments)](https://www.cnx-software.com/2021/02/28/lyra-audio-codec-enables-3-kbps-bitrate-for-high-quality-voice-calls)
- [codec2 crate (pure Rust)](https://crates.io/crates/codec2)
- [FFmpeg AV1 encoding wiki](https://trac.ffmpeg.org/wiki/Encode/AV1?version=43) · [SVT-AV1 benchmark (2019)](https://medium.com/ewoutterhoeven/av1-is-ready-for-prime-time-svt-av1-beats-x265-and-libvpx-in-quality-bitrate-and-speed-31c1960703db)
- [Piper TTS in browser via WASM](https://romkakn.github.io/voice-reader/offline-neural-tts-browser-piper-webassembly.html) · [Browser TTS showdown 2026](https://offlinetts.com/blog/browser-tts-showdown-kokoro-piper-kitten/)
- [reed-solomon-simd](https://docs.rs/crate/reed-solomon-simd/latest) · [reed-solomon-erasure (seeking maintainers)](https://relatedrepos.com/gh/rust-rse/reed-solomon-erasure) · [fastcdc](https://docs.rs/crate/fastcdc/4.0.1) · [ed25519-compact (wasm)](https://packages.ecosyste.ms/registries/crates.io/packages/ed25519-compact/dependent_packages)
- [Tauri 2.0](https://v2.tauri.app/blog/tauri-20/) · [Tauri 2 in 2026](https://blog.codercops.com/blog/tauri-2-desktop-mobile-apps-rust-web-2026)
- Floppy reliability: [AtariAge: backing up 30-year-old floppies](https://forums.atariage.com/topic/264169-things-you-learn-when-backing-up-30-year-old-floppies/) · [AtariAge: old floppy failure rates](https://forums.atariage.com/topic/98953-old-floppy-disks) · [VOGONS](https://www.vogons.org/viewtopic.php?p=1213862)
