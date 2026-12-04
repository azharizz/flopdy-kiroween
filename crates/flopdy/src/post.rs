//! The Gateway: answers a Request with a Reply disk (post-office requirement 2).
//!
//! The Reply disk is a `3b` Pack of `[reply letter, @manifest] + the picked Sections the school
//! does not have`, as many as fit the 10% Reserve budget, in book order. The rest is listed in the
//! letter as "coming on the next trip". The Manifest (a hidden Section the reader reads) records
//! `have`, what this disk brought and every chapter of the Library.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::Path;

use crate::fat;
use crate::img::PictureSource;
use crate::ingest::{PictureKind, Section, MARKER};
use crate::library::{LibChapter, Library, Mode, Ranges, Request};
use crate::pack::{self, Assets, Budget, Pack, PackError, BUDGET_R10};

/// Title of the hidden Section the reader reads (it never shows it in the list).
pub const MANIFEST_TITLE: &str = "@manifest";
pub const LETTER_TITLE: &str = "Reply letter";
/// Data clusters of a 1.44 MB disk, in KB (the website's "of 1,424").
pub const DISK_KB: f64 = fat::DATA_CLUSTERS as f64 / 2.0;

#[derive(Debug, thiserror::Error)]
pub enum AnswerError {
    #[error("the request picks nothing in the Library (pick: needs Section numbers from 1 to {max})")]
    NothingPicked { max: usize },
    #[error("the disk is too small for the reply letter")]
    TooSmall,
    #[error(transparent)]
    Pack(#[from] PackError),
    #[error("cannot write {path}: {reason}")]
    Write { path: String, reason: String },
}

#[derive(Debug)]
pub struct Reply {
    pub mode: Mode,
    /// Section numbers on the disk (ascending) and the picked ones that wait for the next trip.
    pub sent: Vec<usize>,
    pub next: Vec<usize>,
    /// What the school has after this disk: `have` plus `sent`.
    pub have: Ranges,
    pub pack: Pack,
    /// Words of the textbook Sections sent (not the letter or the Manifest).
    pub words: usize,
    pub figures: usize,
    pub drawings: usize,
    /// Distinct Formulas on the disk and how many of them travel as text.
    pub formulas: usize,
    pub formulas_text: usize,
}

impl Reply {
    pub fn used_kb(&self) -> f64 {
        self.pack.used_clusters as f64 / 2.0
    }

    pub fn open_htm(&self) -> &[u8] {
        &self.pack.files.root[0].1
    }

    /// The 1,474,560-byte FAT12 image of the disk.
    pub fn image(&self) -> Result<Vec<u8>, fat::FatError> {
        fat::write_image(&self.pack.files).map(|(img, _)| img)
    }

    /// `out` ending in `.img` is an image file; anything else is a folder (a mounted floppy):
    /// `OPEN.HTM` is written and `REQUEST.TXT` is removed.
    pub fn write_to(&self, out: &Path) -> Result<(), AnswerError> {
        let werr = |p: &Path, e: &dyn std::fmt::Display| AnswerError::Write { path: p.display().to_string(), reason: e.to_string() };
        if out.extension().is_some_and(|e| e.eq_ignore_ascii_case("img")) {
            let img = self.image().map_err(|e| werr(out, &e))?;
            return std::fs::write(out, img).map_err(|e| werr(out, &e));
        }
        std::fs::create_dir_all(out).map_err(|e| werr(out, &e))?;
        let page = out.join("OPEN.HTM");
        std::fs::write(&page, self.open_htm()).map_err(|e| werr(&page, &e))?;
        match std::fs::remove_file(out.join("REQUEST.TXT")) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(werr(&out.join("REQUEST.TXT"), &e)),
        }
    }
}

/// `text`: no Figures or Formulas (a Formula shows as `[formula]`); `formulas`: Formulas, no
/// Figures; `full`: everything. Only the markers change, the words around them never do.
pub fn apply_mode(s: &Section, mode: Mode) -> Section {
    if mode == Mode::Full {
        return s.clone();
    }
    let (mut text, mut pictures) = (String::with_capacity(s.text.len()), Vec::new());
    let mut it = s.pictures.iter();
    for ch in s.text.chars() {
        if ch != MARKER {
            text.push(ch);
            continue;
        }
        match it.next() {
            Some(p) if p.kind == PictureKind::Formula && mode == Mode::Formulas => {
                text.push(MARKER);
                pictures.push(p.clone());
            }
            Some(p) if p.kind == PictureKind::Formula => text.push_str("[formula]"),
            _ => {}
        }
    }
    Section { text, pictures, ..s.clone() }
}

pub(crate) fn json_string(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            // `</` would end a script in a page that ever embeds this text
            '/' => o.push_str("\\/"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// The Manifest body: `have`, `brought` and every chapter of the Library, as JSON.
pub fn manifest_json(lib: &Library, have: &Ranges, brought: &Ranges) -> String {
    let books: Vec<String> = lib
        .books
        .iter()
        .map(|b| {
            let chapters: Vec<String> = b
                .chapters
                .iter()
                .map(|c: &LibChapter| format!("{{\"title\":{},\"from\":{},\"to\":{}}}", json_string(&c.title), c.from, c.to))
                .collect();
            format!("{{\"name\":{},\"chapters\":[{}]}}", json_string(b.name), chapters.join(","))
        })
        .collect();
    format!("{{\"have\":\"{}\",\"brought\":\"{}\",\"books\":[{}]}}", have.to_text(), brought.to_text(), books.join(","))
}

/// `Chapter title (Sections 189-197)` lines for a set of Section numbers.
fn chapter_lines(lib: &Library, nums: &[usize]) -> String {
    let mut lines = Vec::new();
    for b in &lib.books {
        for c in &b.chapters {
            let here: Vec<usize> = nums.iter().copied().filter(|n| (c.from..=c.to).contains(n)).collect();
            if !here.is_empty() {
                lines.push(format!("{} ({}: Sections {})", c.title, b.name, Ranges::from_numbers(here).to_text()));
            }
        }
    }
    lines.join("\n")
}

fn letter_text(lib: &Library, mode: Mode, sent: &[usize], next: &[usize]) -> String {
    let what = match mode {
        Mode::Text => "text only: no Figures, and a Formula shows as [formula]",
        Mode::Formulas => "text and Formulas, no Figures",
        Mode::Full => "everything: text, Figures and Formulas",
    };
    let mut t = format!("Reply from the town\n\nMode: {} ({what}).\n\n", mode.as_str());
    if sent.is_empty() {
        t.push_str("On this disk: nothing new. The school already has every Section it picked.\n");
    } else {
        t.push_str(&format!("On this disk: {} Sections.\n\n{}\n", sent.len(), chapter_lines(lib, sent)));
    }
    if next.is_empty() {
        t.push_str("\nComing on the next trip: nothing. Everything picked is here.\n");
    } else {
        t.push_str(&format!(
            "\nComing on the next trip: {} Sections did not fit this disk.\n\n{}\n\nAsk again with \"Ask the town\" and the same chapters: the school's list of what it has goes with the request.\n",
            next.len(),
            chapter_lines(lib, next)
        ));
    }
    t
}

fn synthetic(id: usize, title: &str, text: String) -> Section {
    Section { id, book: "Flopdy".into(), title: title.into(), stem_title: false, words: text.split_whitespace().count(), text, pictures: vec![] }
}

/// The Reply disk for a Request, with the 10% Reserve budget.
pub fn answer(lib: &Library, req: &Request, enc: &dyn PictureSource, assets: &Assets) -> Result<Reply, AnswerError> {
    answer_with(lib, req, enc, assets, Budget { clusters: BUDGET_R10 })
}

pub fn answer_with(lib: &Library, req: &Request, enc: &dyn PictureSource, assets: &Assets, budget: Budget) -> Result<Reply, AnswerError> {
    let wanted = req.pick.within(lib.len());
    if wanted.is_empty() {
        return Err(AnswerError::NothingPicked { max: lib.len() });
    }
    let picked: Vec<usize> = wanted.into_iter().filter(|&n| !req.have.contains(n)).collect();
    let body: HashMap<usize, Section> = picked.iter().map(|&n| (n, apply_mode(lib.section(n).expect("within the Library"), req.mode))).collect();

    // The letter and the Manifest depend on how many Sections fit, and they take room themselves:
    // pack with the letter of "everything fits", read k, and lower k until the final Pack keeps k.
    let make = |k: usize| -> Vec<Section> {
        let (sent, next) = picked.split_at(k);
        let brought = Ranges::from_numbers(sent.iter().copied());
        let mut v = vec![
            synthetic(0, LETTER_TITLE, letter_text(lib, req.mode, sent, next)),
            synthetic(1, MANIFEST_TITLE, manifest_json(lib, &req.have.union(&brought), &brought)),
        ];
        v.extend(sent.iter().enumerate().map(|(i, n)| Section { id: i + 2, ..body[n].clone() }));
        v
    };
    let run = |k: usize| pack::run("3b", &make(k), enc, assets, budget);
    let mut k = picked.len();
    let mut p = run(k)?;
    while p.sections.len() < k + 2 {
        k = p.sections.len().saturating_sub(2).min(k.saturating_sub(1));
        p = run(k)?;
        if k == 0 {
            break;
        }
    }
    if p.sections.len() < 2 {
        return Err(AnswerError::TooSmall);
    }
    let (sent, next) = picked.split_at(k);
    let stats = &p.sections[2.min(p.sections.len())..];
    Ok(Reply {
        mode: req.mode,
        sent: sent.to_vec(),
        next: next.to_vec(),
        have: req.have.union(&Ranges::from_numbers(sent.iter().copied())),
        words: stats.iter().map(|s| s.words).sum(),
        figures: stats.iter().map(|s| s.figures).sum(),
        formulas: stats.iter().map(|s| s.formulas_new).sum(),
        formulas_text: p.formulas_text,
        drawings: p.drawings,
        pack: p,
    })
}

/// `flopdy answer <books> <REQUEST.TXT> <out>`. Returns the exit code.
pub fn cli(args: &[String], out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> i32 {
    use crate::img::{Cache, FileEncoder};
    if args.len() != 3 {
        let _ = writeln!(err, "usage: flopdy answer <books> <REQUEST.TXT> <out>");
        return 2;
    }
    let (books, request, dest) = (Path::new(&args[0]), Path::new(&args[1]), Path::new(&args[2]));
    let text = match std::fs::read(request) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            let _ = writeln!(err, "{}: {e}", request.display());
            return 1;
        }
    };
    let req = Request::parse(&text);
    let lib = match Library::load(books) {
        Ok(l) => l,
        Err(e) => {
            let _ = writeln!(err, "{}: {e}", books.display());
            return 1;
        }
    };
    let formulas = match crate::bench::load_formulas("3b") {
        Ok(f) => f,
        Err(e) => {
            let _ = writeln!(err, "error: formulas/gr10-maths.tsv: {e}");
            return 1;
        }
    };
    let assets = crate::bench::assets(&formulas);
    let cache = books.parent().map(|p| p.join("cache")).unwrap_or_else(|| "cache".into());
    let enc = FileEncoder { cache: Cache::new(cache) };
    let reply = match answer(&lib, &req, &enc, &assets) {
        Ok(r) => r,
        Err(e) => {
            let _ = writeln!(err, "{e}");
            return 1;
        }
    };
    if let Err(e) = reply.write_to(dest) {
        let _ = writeln!(err, "{e}");
        return 1;
    }
    let _ = writeln!(
        out,
        "{}: mode {}, {} Sections sent, {} on the next trip, {} words, {:.1} of {:.1} KB",
        dest.display(),
        reply.mode.as_str(),
        reply.sent.len(),
        reply.next.len(),
        reply.words,
        reply.used_kb(),
        DISK_KB
    );
    0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::container;
    use crate::img::{ImgError, PictureSource};
    use crate::ingest::PictureRef;
    use crate::library::LibBook;
    use flopdy_codec::bitmap::Bitmap;
    use proptest::prelude::*;
    use std::path::PathBuf;

    pub(crate) struct NoPictures;
    impl PictureSource for NoPictures {
        fn figure(&self, p: &Path) -> Result<Vec<u8>, ImgError> {
            Err(ImgError::Read { path: p.to_path_buf(), reason: "no pictures in this test".into() })
        }
        fn formula(&self, p: &Path) -> Result<Vec<u8>, ImgError> {
            self.figure(p)
        }
        fn bitmap(&self, p: &Path) -> Result<Bitmap, ImgError> {
            self.figure(p).map(|_| unreachable!())
        }
    }

    pub(crate) const OPEN: &str = include_str!("../../../reader/open.html");
    pub(crate) const OPEN3: &str = include_str!("../../../reader/open3.html");

    pub(crate) fn assets(f: &HashMap<String, String>) -> Assets<'_> {
        static WASM: [u8; 64] = [7; 64];
        Assets { builtin_template: "", open_template: OPEN, open3_template: OPEN3, reader_wasm: &WASM, reader3_wasm: &WASM, formulas: f }
    }

    /// 12 Sections in 3 chapters; Section n has a few hundred varied words.
    pub(crate) fn library(n: usize) -> Library {
        let sections: Vec<Section> = (1..=n)
            .map(|i| {
                let text: String = (0..250).map(|k| format!("w{} ", (k * 7919 + i * 31) % 9973)).collect();
                Section { id: i - 1, book: "T".into(), title: format!("Title {i} <b>&"), stem_title: false, words: 250, text, pictures: vec![] }
            })
            .collect();
        let per = n.div_ceil(3);
        let chapters = (0..3)
            .filter(|c| c * per < n)
            .map(|c| LibChapter { title: format!("Chapter {}", c + 1), from: c * per + 1, to: ((c + 1) * per).min(n) })
            .collect();
        Library { books: vec![LibBook { name: "Test book", dir: "t", chapters }], sections }
    }

    /// Clusters of a disk that holds only the letter and the Manifest.
    fn floor(lib: &Library, f: &HashMap<String, String>) -> usize {
        answer(lib, &Request::parse("pick: 1\nhave: 1-99"), &NoPictures, &assets(f)).unwrap().pack.used_clusters
    }

    fn titles(reply: &Reply) -> Vec<String> {
        let page = crate::page::read_payload(reply.open_htm());
        let parts = container::parse(&page).unwrap();
        let stream = flopdy_codec::decode(&parts.text).unwrap();
        container::split_text_stream(&stream).unwrap().into_iter().map(|(t, _)| t).collect()
    }

    fn arb_request() -> impl Strategy<Value = Request> {
        (
            prop::collection::vec((1usize..16, 0usize..5), 0..5),
            prop::collection::vec((1usize..16, 0usize..5), 0..5),
            0u8..3,
        )
            .prop_map(|(p, h, m)| Request {
                pick: Ranges::from_pairs(p.into_iter().map(|(a, d)| (a, a + d)).collect()),
                have: Ranges::from_pairs(h.into_iter().map(|(a, d)| (a, a + d)).collect()),
                mode: [Mode::Text, Mode::Formulas, Mode::Full][m as usize],
            })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(6))]

        // Feature: post-office, Property 3: the Gateway never sends a Section that is in `have` or not picked
        #[test]
        fn post_never_sends_what_the_school_has_or_did_not_pick(req in arb_request(), slack in prop::sample::select(vec![0usize, 3, 7, 40, 2000])) {
            let lib = library(12);
            let f = HashMap::new();
            let tight = floor(&lib, &f) + slack;
            match answer_with(&lib, &req, &NoPictures, &assets(&f), Budget { clusters: tight }) {
                Err(AnswerError::NothingPicked { .. }) => prop_assert!(req.pick.within(12).is_empty()),
                Err(e) => return Err(TestCaseError::fail(e.to_string())),
                Ok(r) => {
                    let want: Vec<usize> = req.pick.within(12).into_iter().filter(|&n| !req.have.contains(n)).collect();
                    for n in &r.sent {
                        prop_assert!(req.pick.contains(*n) && !req.have.contains(*n), "sent {}", n);
                    }
                    // sent is a prefix of what was wanted, in book order; the rest is listed as next
                    prop_assert_eq!([r.sent.clone(), r.next.clone()].concat(), want);
                    // the disk carries exactly the letter, the Manifest and the sent Sections
                    let mut expect = vec![LETTER_TITLE.to_string(), MANIFEST_TITLE.to_string()];
                    expect.extend(r.sent.iter().map(|&n| lib.section(n).unwrap().title.clone()));
                    prop_assert_eq!(titles(&r), expect);
                    prop_assert!(r.pack.used_clusters <= tight);
                    prop_assert_eq!(r.have.to_text(), req.have.union(&Ranges::from_numbers(r.sent.clone())).to_text());
                }
            }
        }
    }

    #[test]
    fn post_words_are_the_textbooks_and_the_letter_and_manifest_come_first() {
        let lib = library(12);
        let f = HashMap::new();
        let req = Request::parse("pick: 3-5\nmode: text\nhave: 4");
        let r = answer(&lib, &req, &NoPictures, &assets(&f)).unwrap();
        assert_eq!(r.sent, vec![3, 5]);
        assert!(r.next.is_empty());
        let parts = container::parse(&crate::page::read_payload(r.open_htm())).unwrap();
        let stream = flopdy_codec::decode(&parts.text).unwrap();
        let secs = container::split_text_stream(&stream).unwrap();
        for ((_, body), n) in secs[2..].iter().zip([3usize, 5]) {
            assert_eq!(container::strip_refs(body).unwrap(), lib.section(n).unwrap().text, "wording must be exact");
        }
        let letter = &secs[0].1;
        assert!(letter.contains("Mode: text") && letter.contains("Chapter 1 (Test book: Sections 3)") && letter.contains("Chapter 2 (Test book: Sections 5)"), "{letter}");
        let man = &secs[1].1;
        assert!(man.starts_with("{\"have\":\"3-5\",\"brought\":\"3,5\""), "{man}");
        assert!(man.contains("\"title\":\"Chapter 2\",\"from\":5,\"to\":8"), "{man}");
        assert_eq!(r.words, 500);
    }

    #[test]
    fn post_nothing_picked_is_refused_and_a_full_have_sends_nothing() {
        let lib = library(6);
        let f = HashMap::new();
        for q in ["mode: full", "pick: 99-120", "pick: x"] {
            assert!(matches!(answer(&lib, &Request::parse(q), &NoPictures, &assets(&f)), Err(AnswerError::NothingPicked { max: 6 })), "{q}");
        }
        let r = answer(&lib, &Request::parse("pick: 1-3\nhave: 1-6"), &NoPictures, &assets(&f)).unwrap();
        assert!(r.sent.is_empty() && r.next.is_empty());
    }

    #[test]
    fn post_rest_waits_for_the_next_trip_and_titles_are_plain_text() {
        let lib = library(12);
        let f = HashMap::new();
        let tight = floor(&lib, &f) + 6;
        let r = answer_with(&lib, &Request::parse("pick: 1-12"), &NoPictures, &assets(&f), Budget { clusters: tight }).unwrap();
        assert!(!r.sent.is_empty() && !r.next.is_empty(), "sent {:?} next {:?}", r.sent, r.next);
        assert_eq!(r.sent.len() + r.next.len(), 12);
        let page = String::from_utf8_lossy(r.open_htm()).into_owned();
        assert!(!page.contains("<b>"), "titles never reach the page as markup");
        let parts = container::parse(&crate::page::read_payload(r.open_htm())).unwrap();
        let stream = String::from_utf8(flopdy_codec::decode(&parts.text).unwrap()).unwrap();
        assert!(stream.contains("Coming on the next trip:"), "the letter lists what waits");
        assert!(stream.contains("Title 1 <b>&"), "the title is kept as text for the reader's textContent");
    }

    #[test]
    fn post_modes_change_only_the_markers() {
        let pic = |k, kind| PictureRef { key: k, path: PathBuf::from("x"), kind, block: true };
        let s = Section {
            id: 0,
            book: "b".into(),
            title: "t".into(),
            stem_title: false,
            text: "A \u{FFFC} caption.\n\nB \u{FFFC} C \u{FFFC} D.".into(),
            words: 7,
            pictures: vec![pic("f".into(), PictureKind::Figure), pic("m".into(), PictureKind::Formula), pic("n".into(), PictureKind::Formula)],
        };
        let t = apply_mode(&s, Mode::Text);
        assert_eq!(t.text, "A  caption.\n\nB [formula] C [formula] D.");
        assert!(t.pictures.is_empty());
        let m = apply_mode(&s, Mode::Formulas);
        assert_eq!(m.text, "A  caption.\n\nB \u{FFFC} C \u{FFFC} D.");
        assert_eq!(m.pictures.len(), 2);
        assert!(m.pictures.iter().all(|p| p.kind == PictureKind::Formula));
        assert_eq!(apply_mode(&s, Mode::Full), s);
        assert_eq!(t.words, 7);
    }

    #[test]
    fn post_writes_an_image_or_a_folder() {
        let lib = library(4);
        let f = HashMap::new();
        let r = answer(&lib, &Request::parse("pick: 1-2"), &NoPictures, &assets(&f)).unwrap();
        let d = tempfile::tempdir().unwrap();
        let img = d.path().join("reply.img");
        r.write_to(&img).unwrap();
        assert_eq!(std::fs::metadata(&img).unwrap().len(), 1_474_560);
        let back = fat::read_back(&std::fs::read(&img).unwrap()).unwrap();
        assert_eq!(back.root[0].0, "OPEN.HTM");
        assert_eq!(back.root[0].1, r.open_htm());
        let folder = d.path().join("floppy");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("REQUEST.TXT"), "pick: 1").unwrap();
        r.write_to(&folder).unwrap();
        assert!(folder.join("OPEN.HTM").is_file() && !folder.join("REQUEST.TXT").exists());
    }

    /// The page's own request builder (Node) and the Rust parser agree.
    fn page_request(man: &Path, ticked: &str, mode: &str) -> String {
        let out = std::process::Command::new("node")
            .args([concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ask_check.js"), man.to_str().unwrap(), ticked, mode])
            .output();
        match out {
            Ok(o) => {
                assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
                String::from_utf8(o.stdout).unwrap()
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && std::env::var("FLOPDY_SKIP_NODE").is_ok() => String::new(),
            Err(e) => panic!("node: {e}"),
        }
    }

    #[test]
    fn ask_page_builds_a_request_the_gateway_reads() {
        let lib = library(12); // chapters 1-4, 5-8, 9-12
        let d = tempfile::tempdir().unwrap();
        let man = d.path().join("manifest.json");
        std::fs::write(&man, manifest_json(&lib, &Ranges::parse("2,3"), &Ranges::parse("3"))).unwrap();
        let text = page_request(&man, "0,2", "formulas");
        if text.is_empty() && std::env::var("FLOPDY_SKIP_NODE").is_ok() {
            return;
        }
        let q = Request::parse(&text);
        assert_eq!(q.pick.to_text(), "1,4,9-12", "the Sections of the ticked chapters the school lacks");
        assert_eq!(q.have.to_text(), "2-3");
        assert_eq!(q.mode, Mode::Formulas);
        assert_eq!(page_request(&man, "-", "full"), "", "nothing ticked: no request is made");
        assert_eq!(Request::parse(&page_request(&man, "1", "text")).mode, Mode::Text);
    }
}
